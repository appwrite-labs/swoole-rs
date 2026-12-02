//! Pending CLOSE recovery uses the original worker and the actual callback owner.
use super::*;
use crate::conn_io::tests::{accepted, session};
use crate::fixture::LiveServer;
use crate::hybrid::tests::calls;

thread_local! {
    static ACTIVE_CLOSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Pending {
    live: LiveServer,
    _clients: [std::net::TcpStream; 2],
}

impl Pending {
    fn new(pid: c_int) -> Self {
        let pending = Self::untracked(pid);
        let conn = session(&pending.live, 1);
        conn.set_close_worker(Some((0, pid)));
        assert!(track_worker_close(
            pending.live.server(),
            pending.live.reactor(),
            conn
        ));
        pending
    }

    fn untracked(pid: c_int) -> Self {
        let (mut live, clients) = accepted();
        live.config_mut().worker_num.set(1);
        live.tables_mut().workers = crate::table::Table::calloc(1);
        let worker = live.server().worker_record(0).unwrap();
        worker.set_pid(pid);
        assert!(live.state().push_worker_pipe(worker));
        let master = crate::objects::worker_pipe(worker, true).unwrap();
        let reader = crate::objects::worker_pipe(worker, false).unwrap();
        assert!(reader.edit(|socket| socket.set_fd_option_or_warn(1, -1)));
        live.state()
            .tables_ref()
            .reactor_thread(0)
            .unwrap()
            .message_bus()
            .init_pipe_sockets([master.fd()]);
        assert!(
            live.state()
                .tables_ref()
                .reactor_thread(0)
                .unwrap()
                .message_bus()
                .alloc_buffer(8192)
        );
        Self {
            live,
            _clients: clients,
        }
    }

    fn receive(&self) -> Option<DataHead> {
        let worker = self.live.server().worker_record(0)?;
        let pipe = crate::objects::worker_pipe(worker, false)?;
        let bus = self.thread().message_bus();
        if bus.read(*pipe)? == 0 {
            return None;
        }
        let info = bus.head();
        bus.pop();
        Some(info)
    }

    fn check(&self) {
        check_worker_closes(self.live.server(), self.live.reactor(), 0);
    }

    fn thread(&self) -> &crate::reactor_ops::ThreadRecord {
        self.live.state().tables_ref().reactor_thread(0).unwrap()
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(timer) = self.thread().close_timer.take() {
            del_id(timer);
        }
    }
}

fn dead_worker() -> c_int {
    let mut child = std::process::Command::new("true").spawn().unwrap();
    let pid = child.id().cast_signed();
    assert!(child.wait().unwrap().success());
    pid
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn active_close_consumed_before_claim_is_recovered_by_the_owner() {
    let dead = dead_worker();
    let pending = Pending::untracked(dead);
    let serv = pending.live.server();
    ACTIVE_CLOSES.set(0);
    serv.state()
        .callbacks
        .set(crate::callbacks::Callback::Close(|_, info| {
            assert_ne!(
                info.ext_flags & crate::callbacks::CLOSE_CALLBACK_ACTIVELY,
                0
            );
            ACTIVE_CLOSES.set(ACTIVE_CLOSES.get() + 1);
        }));
    let head = DataHead {
        fd: 1,
        kind: ServerEvent::CloseForward.code(),
        ext_flags: crate::base_factory::low16(
            crate::factory::CLOSE_ACTIVELY | crate::factory::CLOSE_RESET,
        ),
        reserved: 0,
        ..DataHead::default()
    };
    assert!(forward_close(serv, pending.live.reactor(), &head));
    let conn = session(&pending.live, 1);
    assert_eq!(conn.close_worker(), Some((0, dead)));
    assert!(conn.close_actively() && conn.close_reset());
    pending
        .thread()
        .waiting_close
        .with_taken(|waiting| assert_eq!(waiting, &[1]));
    assert!(pending.thread().close_timer.get().is_some());
    let consumed = pending.receive().unwrap();
    assert_eq!(consumed.kind, ServerEvent::Close.code());
    assert_eq!(
        consumed.ext_flags, 0,
        "owner applied flags before worker delivery"
    );
    pending.check();
    assert!(serv.verified(1).is_some());
    let replacement = std::process::id().cast_signed();
    serv.worker_record(0).unwrap().set_pid(replacement);
    pending.check();
    let retry = pending.receive().unwrap();
    assert_eq!(retry.fd, 1);
    assert_eq!(retry.kind, ServerEvent::Close.code());
    assert_eq!(conn.close_worker(), Some((0, replacement)));
    assert!(
        conn.close_actively() && conn.close_reset(),
        "retry retains close policy"
    );
    assert!(crate::base_factory::end(
        serv,
        retry.fd,
        retry.ext_flags.into()
    ));
    assert_eq!(ACTIVE_CLOSES.get(), 1);
    assert!(!crate::base_factory::end(
        serv,
        retry.fd,
        retry.ext_flags.into()
    ));
    assert_eq!(ACTIVE_CLOSES.get(), 1);
    assert!(crate::send::send_event_to_connection(serv, &retry, &[]));
    assert!(serv.verified(1).is_none());
    assert_eq!(pending.thread().waiting_close.take(), []);
    drop(calls());
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn active_close_after_an_exit_scan_checks_the_unpublished_replacement() {
    let pending = Pending::new(std::process::id().cast_signed());
    let serv = pending.live.server();
    session(&pending.live, 1)
        .close_callback_pid()
        .store(std::process::id().cast_signed(), Release);
    pending.check();
    assert_eq!(pending.thread().last_worker_exit.get(), Some(0));
    serv.worker_record(0).unwrap().set_pid(dead_worker());
    assert!(forward_close(
        serv,
        pending.live.reactor(),
        &DataHead {
            fd: 2,
            kind: ServerEvent::CloseForward.code(),
            ..DataHead::default()
        }
    ));
    assert_eq!(pending.receive().unwrap().fd, 2);
    assert_eq!(pending.thread().last_worker_exit.get(), None);
    pending.check();
    assert_eq!(pending.thread().last_worker_exit.get(), None);
    serv.worker_record(0)
        .unwrap()
        .set_pid(std::process::id().cast_signed());
    pending.check();
    assert_eq!(pending.receive().unwrap().fd, 2);
    drop(calls());
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn invalid_active_close_worker_releases_the_transport() {
    for worker in [1, u32::from(u16::MAX) + 1, u32::MAX] {
        let pending = Pending::untracked(std::process::id().cast_signed());
        let serv = pending.live.server();
        assert!(!forward_close(
            serv,
            pending.live.reactor(),
            &DataHead {
                fd: 1,
                kind: ServerEvent::CloseForward.code(),
                reserved: worker,
                ..DataHead::default()
            }
        ));
        assert!(serv.verified(1).is_none());
        assert!(serv.verified(2).is_some());
        assert_eq!(pending.thread().waiting_close.take(), []);
        assert!(pending.thread().close_timer.get().is_none());
        assert!(pending.receive().is_none());
        drop(calls());
    }
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn failed_active_close_handoff_releases_the_registered_transport() {
    let pending = Pending::untracked(std::process::id().cast_signed());
    let serv = pending.live.server();
    let reader = crate::objects::worker_pipe(serv.worker_record(0).unwrap(), false).unwrap();
    swoole_rs_corebase::sys::shutdown(reader.fd(), libc::SHUT_RD).unwrap();
    assert!(!forward_close(
        serv,
        pending.live.reactor(),
        &DataHead {
            fd: 1,
            kind: ServerEvent::CloseForward.code(),
            ..DataHead::default()
        }
    ));
    assert!(serv.verified(1).is_none());
    assert_eq!(pending.thread().waiting_close.take(), []);
    pending.check();
    assert!(pending.thread().close_timer.get().is_none());
    drop(calls());
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn consumed_unclaimed_close_is_resent_after_replacement_publication() {
    let dead = dead_worker();
    let pending = Pending::new(dead);
    let serv = pending.live.server();
    pending.check();
    assert!(serv.verified(1).is_some());
    assert_eq!(pending.thread().last_worker_exit.get(), None);
    assert_eq!(calls(), []);
    let own = std::process::id().cast_signed();
    serv.worker_record(0).unwrap().set_pid(own);
    pending.check();
    assert_eq!(session(&pending.live, 1).close_worker(), Some((0, own)));
    let info = pending.receive().unwrap();
    assert_eq!(info.fd, 1);
    assert_eq!(info.kind, ServerEvent::Close.code());
    pending.check();
    assert!(
        pending.receive().is_none(),
        "the same live replacement receives only one retry"
    );
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn unclaimed_close_is_resent_even_while_the_old_reload_worker_is_alive() {
    let own = std::process::id().cast_signed();
    let pending = Pending::new(own);
    let serv = pending.live.server();
    pending.check();
    assert_eq!(calls(), []);
    // Another live PID represents the new pipe consumer; the old one remains alive.
    let parent = unsafe { libc::getppid() };
    serv.worker_record(0).unwrap().set_pid(parent);
    serv.counters().worker_exits.fetch_add(1, Release);
    pending.check();
    assert_eq!(session(&pending.live, 1).close_worker(), Some((0, parent)));
    let info = pending.receive().unwrap();
    assert_eq!(info.fd, 1);
    assert_eq!(info.kind, ServerEvent::Close.code());
    assert!(serv.verified(1).is_some());
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn unpublished_worker_pid_preserves_close_and_retries_after_publication() {
    let pending = Pending::new(0);
    pending.check();
    assert!(pending.live.server().verified(1).is_some());
    assert_eq!(pending.thread().last_worker_exit.get(), None);
    pending
        .live
        .server()
        .worker_record(0)
        .unwrap()
        .set_pid(std::process::id().cast_signed());
    pending.check();
    let info = pending.receive().unwrap();
    assert_eq!(info.fd, 1);
    assert_eq!(info.kind, ServerEvent::Close.code());
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn old_callback_owner_exit_is_detected_even_when_the_dispatch_target_is_alive() {
    let pending = Pending::new(std::process::id().cast_signed());
    let conn = session(&pending.live, 1);
    conn.close_callback_pid().store(dead_worker(), Release);
    pending.check();
    assert!(pending.live.server().verified(1).is_none());
    assert_eq!(calls(), [], "a claimed callback is never retried");
    assert_eq!(pending.thread().waiting_close.take(), []);
    assert!(pending.thread().close_timer.get().is_some());
    pending.check();
    assert!(
        pending.thread().close_timer.get().is_none(),
        "the next idle tick retires the timer"
    );
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn replacement_claim_preserves_a_live_callback_when_the_original_target_exits() {
    let pending = Pending::new(dead_worker());
    session(&pending.live, 1)
        .close_callback_pid()
        .store(std::process::id().cast_signed(), Release);
    pending.check();
    assert!(pending.live.server().verified(1).is_some());
    assert_eq!(calls(), []);
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn ordinary_additions_to_a_nonempty_waiting_map_do_not_restart_scanning() {
    let pending = Pending::new(std::process::id().cast_signed());
    pending.check();
    let serv = pending.live.server();
    let second = session(&pending.live, 2);
    second.set_close_worker(Some((0, std::process::id().cast_signed())));
    assert!(track_worker_close(serv, pending.live.reactor(), second));
    assert_eq!(pending.thread().last_worker_exit.get(), Some(0));
    second.close_callback_pid().store(dead_worker(), Release);
    pending.check();
    assert!(serv.verified(2).is_some());
    pending
        .thread()
        .waiting_close
        .with_taken(|waiting| assert_eq!(waiting.len(), 2));
    serv.counters().worker_exits.fetch_add(1, Release);
    pending.check();
    assert!(serv.verified(2).is_none());
    pending
        .thread()
        .waiting_close
        .with_taken(|waiting| assert_eq!(waiting.len(), 1));
    assert!(serv.verified(1).is_some());
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn late_claimed_registration_is_checked_even_when_the_map_is_nonempty() {
    let pending = Pending::new(std::process::id().cast_signed());
    pending.check();
    let serv = pending.live.server();
    let second = session(&pending.live, 2);
    second.close_callback_pid().store(dead_worker(), Release);
    serv.counters().worker_exits.fetch_add(1, Release);
    pending.check();
    assert_eq!(pending.thread().last_worker_exit.get(), Some(1));
    assert!(track_worker_close(serv, pending.live.reactor(), second));
    assert_eq!(pending.thread().last_worker_exit.get(), None);
    pending.check();
    assert!(serv.verified(2).is_none());
    assert!(serv.verified(1).is_some());
    pending
        .thread()
        .waiting_close
        .with_taken(|waiting| assert_eq!(waiting.len(), 1));
}

#[test]
#[cfg_attr(miri, ignore = "the worker pipe requires a datagram socketpair")]
fn retired_waiting_entries_cannot_close_a_different_generation() {
    let pending = Pending::new(dead_worker());
    let conn = session(&pending.live, 1);
    let old = conn.session_id();
    conn.set_session_id(99);
    conn.close_callback_pid().store(dead_worker(), Release);
    pending.check();
    assert!(conn.is_active());
    assert_eq!(pending.thread().waiting_close.take(), []);
    // Restore fixture ownership for ordinary teardown.
    conn.set_session_id(old);
    conn.set_close_wait_index(0);
}
