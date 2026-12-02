//! Pinned v6.3.0 heartbeat scanner and owner-pipe regressions.
use super::*;
use crate::callbacks::Callback;
use crate::conn_io::tests::{accepted, session};
use crate::hybrid::tests::{Call, calls};
use core::cell::Cell;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use swoole_rs_corebase::reactor::reactor_upstream::reactor_get_handler;

thread_local! {
    static CALLBACKS: Cell<usize> = const { Cell::new(0) };
}

#[test]
#[cfg_attr(miri, ignore = "requires Unix datagram sockets")]
fn heartbeat_pipe_yields_after_a_bounded_batch_and_keeps_the_remaining_request() {
    static IDS: AtomicU64 = AtomicU64::new(0);
    let (mut live, _clients) = accepted();
    live.tables_mut().workers = crate::table::Table::calloc(1);
    let serv = live.server();
    let state = serv.state();
    state.msg_ids.set(&IDS).unwrap();
    serv.config().worker_num.set(1);
    assert!(state.push_worker_pipe(serv.worker_record(0).unwrap()));
    serv.config().init_ipc_max_size();
    serv.config().heartbeat_check_interval.set(1);
    serv.config().max_wait_time.set(6);
    live.port().heartbeat_idle_time.set(1);
    let conn = session(&live, 1);
    let id = conn.session_id();
    conn.set_last_recv_time(swoole_rs_corebase::microtime() - 2.0);
    live.counters().start.store(true, Relaxed);
    CALLBACKS.set(0);
    state
        .callbacks
        .set(Callback::Close(|_, _| CALLBACKS.set(CALLBACKS.get() + 1)));

    let reactor = live.reactor();
    let thread = state.tables_ref().reactor_thread(0).unwrap();
    let mut ctx = ReactorContext::new(serv, Some(reactor));
    ctx.thread = Some(thread);
    assert_eq!(init_thread(&mut ctx, state, 0), Some(0));
    let pipe = thread.heartbeat_pipe.get().unwrap();
    let reader = pipe.worker_end().unwrap();
    assert!(reader.read(|s| s.registered_for(Events::READ)));
    for _ in 0..65 {
        assert!(send_close_force(serv, 0, id));
    }
    let handler = reactor_get_handler(reactor.handle(), FD_PIPE, Events::READ).unwrap();
    let mut event = Event::of(reader.fd(), 0, FD_PIPE, Some(reader));
    let peek = |buffer: &mut [u8]| {
        swoole_rs_corebase::sys::recv(reader.fd(), buffer, libc::MSG_PEEK | libc::MSG_DONTWAIT)
    };
    let notifications = || {
        calls()
            .iter()
            .filter(
                |c| matches!(c, Call::Notify(_, _, kind, _) if *kind == ServerEvent::Close.code()),
            )
            .count()
    };
    let mut pending = [0; size_of::<DataHead>()];
    assert!(handler(reactor.handle(), &mut event));
    assert_eq!(peek(&mut pending), Some(pending.len()));
    assert_eq!(DataHead::from_bytes(&pending).fd, id);
    let first = notifications();
    assert_eq!(first, 1);
    assert!(handler(reactor.handle(), &mut event));
    assert_eq!(peek(&mut pending), None);
    assert_eq!(
        std::io::Error::last_os_error().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(first + notifications(), 1);
    assert!(crate::base_factory::end(serv, id, 0));
    assert_eq!(CALLBACKS.get(), 1);

    // A full batch fits in one pass. Together with the retained 65th request
    // above this distinguishes a limit of exactly 64 from any smaller bound.
    for _ in 0..64 {
        assert!(send_close_force(serv, 0, id));
    }
    assert!(handler(reactor.handle(), &mut event));
    assert_eq!(peek(&mut pending), None);
    assert_eq!(
        std::io::Error::last_os_error().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(notifications(), 0);
    assert_eq!(shutdown(&ctx), Some(()));
    assert!(reader.read(SocketFields::has_left_reactor));
}

#[test]
fn background_heartbeat_recent_activity_filter_does_not_acquire_the_slot_lock() {
    let (live, _clients) = accepted();
    live.state().set_running(true);
    let now = swoole_rs_corebase::microtime();
    let conn = session(&live, 1);
    conn.set_last_recv_time(now);
    session(&live, 2).set_last_recv_time(now);
    let _guard = conn.hold_slot();
    assert_eq!(idle_sessions(live.server(), now, 1).count(), 0);
}

#[test]
fn background_heartbeat_can_stop_between_close_requests() {
    let (live, _clients) = accepted();
    live.state().set_running(true);
    live.port().heartbeat_idle_time.set(1);
    let now = swoole_rs_corebase::microtime();
    for id in [1, 2] {
        session(&live, id).set_last_recv_time(now - 2.0);
    }
    let mut scanner = idle_sessions(live.server(), now, 1);
    assert!(scanner.next().is_some());
    live.state().set_running(false);
    assert_eq!(scanner.next(), None);
    assert_eq!(calls(), []);
}

#[test]
fn scanner_releases_the_expired_slot_before_delivering_its_generation() {
    use core::sync::atomic::Ordering::Acquire;
    let (live, _clients) = accepted();
    let _third_client = live.connect();
    crate::connection::accept(live.server(), live.reactor(), &live.accept_event());
    let _ = calls();
    live.state().set_running(true);
    live.port().heartbeat_idle_time.set(1);
    let now = swoole_rs_corebase::microtime();
    let expired = session(&live, 1);
    expired.set_last_recv_time(now - 2.0);
    session(&live, 2).set_last_recv_time(now);
    let protected = session(&live, 3);
    protected.set_last_recv_time(now - 2.0);
    protected.set_protect(true);
    let mut scanner = idle_sessions(live.server(), now, 1);
    assert_eq!(
        scanner.next(),
        Some((expired.session_id(), expired.reactor_id()))
    );
    assert_eq!(
        expired.lock().compare_exchange(0, 1, Acquire, Relaxed),
        Ok(0)
    );
    expired
        .lock()
        .store(0, core::sync::atomic::Ordering::Release);
    assert_eq!(scanner.next(), None);
    assert!(!expired.close_requested());
    assert_eq!(calls(), []);
}
