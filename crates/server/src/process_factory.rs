//! The process-mode factory (upstream's `src/server/process.cc`): a reactor thread's
//! dispatch to a worker, and a worker's sends and closes back through the reactor
//! threads. The pipe writes are the hybrid's [`Pipe`] sends; forking, setup and
//! teardown are in `native`.
use core::ffi::{c_int, c_long};
use core::sync::atomic::Ordering::{Relaxed, SeqCst};
use swoole_rs_corebase::ServerEvent;
use swoole_rs_corebase::process::methods::{swoole_get_worker_id, worker_type};
use swoole_rs_corebase::process::worker_record::WorkerType;
use swoole_rs_corebase::{DataHead, log};

use crate::base_factory::{SendData, low16};
use crate::callbacks::{CallbackKind, EventSlot};
use crate::dispatch::schedule_worker;
use crate::factory::{CLOSE_ACTIVELY, CLOSE_RESET};
use crate::hybrid::hybrid;
use crate::records::Lookup;
use crate::view;
use swoole_rs_corebase::log::LogLevel::{
    SW_LOG_NOTICE as NOTICE, SW_LOG_TRACE as TRACE, SW_LOG_WARNING as WARNING,
};

pub(crate) mod native;

/// Where process mode writes a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pipe {
    /// Worker `id`'s pipe, through this reactor thread's bus.
    Worker(u16),
    /// The reactor thread pipe worker `id` serves, through this worker's bus.
    Reactor(u16),
    /// Worker `id`'s master pipe, for a close it must run.
    Close(u16),
}

/// `Server::DISPATCH_RESULT_*`.
const DISPATCH_DISCARD_PACKET: c_int = -1;
const DISPATCH_CLOSE_CONNECTION: c_int = -2;
/// `SW_ERROR_*`.
const SESSION_CLOSING: c_int = swoole_rs_error::ErrorCode::SW_ERROR_SESSION_CLOSING as c_int;
const SESSION_CLOSED: c_int = swoole_rs_error::ErrorCode::SW_ERROR_SESSION_CLOSED as c_int;
const SESSION_NOT_EXIST: c_int = swoole_rs_error::ErrorCode::SW_ERROR_SESSION_NOT_EXIST as c_int;
const OUTPUT_BUFFER_OVERFLOW: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_OUTPUT_BUFFER_OVERFLOW as c_int;
const OUTPUT_SEND_YIELD: c_int = swoole_rs_error::ErrorCode::SW_ERROR_OUTPUT_SEND_YIELD as c_int;
const DATA_LENGTH_TOO_LARGE: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_DATA_LENGTH_TOO_LARGE as c_int;

/// A worker id, as `Server::get_worker(uint16_t)` narrows it.
fn worker_id(id: i64) -> u16 {
    u16::try_from(id & 0xffff).unwrap_or_default()
}

/// `schedule_worker(fd, nullptr)`'s `int`: the worker's id or a negative result.
fn scheduled(serv: view::Server<'_>, fd: c_int) -> i64 {
    schedule_worker(serv, fd, None).map_or_else(i64::from, i64::from)
}

/// This process's worker id, as `swoole_get_worker_id()`'s `int`.
fn current_worker() -> i64 {
    i64::from(swoole_get_worker_id().cast_signed())
}

/// `ProcessFactory::dispatch`: a reactor thread hands `send` to its worker. A stream
/// event's fd becomes its session. A session its worker has already closed still gets
/// the event: the worker drops it, and the sends and the close that worker queued
/// reach the reactor in order.
pub(crate) fn dispatch(serv: view::Server<'_>, send: &mut SendData) -> bool {
    // The task's fd is the connection's, not its session's: native's `int` of it.
    let fd = u32::try_from(send.info().fd & 0xffff_ffff)
        .unwrap_or_default()
        .cast_signed();
    let target = match schedule_worker(serv, fd, Some(send)) {
        Ok(target) => target,
        Err(DISPATCH_DISCARD_PACKET) => return true,
        Err(target) => {
            if target != DISPATCH_CLOSE_CONNECTION {
                let m = format_args!("invalid target worker id[{target}]");
                log::warning(c"ProcessFactory::dispatch", m);
            }
            return false;
        }
    };
    let (kind, event) = (send.info().kind, send.info().event());
    let conn = if event.is_some_and(ServerEvent::is_stream) {
        let conn = serv.state().connection(fd.into(), Lookup::ByFd);
        let Some(conn) = conn.filter(|conn| conn.is_active()) else {
            let m = format_args!("dispatch[type={kind}] failed, connection#{fd} is not active");
            log::warning(c"ProcessFactory::dispatch", m);
            return false;
        };
        send.set_session(conn.session_id(), low16(conn.server_fd()));
        Some(conn)
    } else {
        None
    };
    let target = worker_id(target.into());
    if event == Some(ServerEvent::RecvData)
        && let Some(worker) = serv.worker_record(target)
    {
        // The worker counts receive attempts, including failed pipe writes, as
        // in the final tag. Reactor/server/port delivery counts require success.
        worker.count_dispatch();
    }
    let close_owner = if event == Some(ServerEvent::Close) {
        serv.worker_record(target)
            .map(swoole_rs_corebase::process::worker_record::Worker::pid)
            .filter(|pid| *pid > 0)
    } else {
        None
    };
    let session = send.info().fd;
    let receive = conn.filter(|_| event == Some(ServerEvent::RecvData));
    let len = send.info().len;
    if let Some(conn) = receive
        && len > 0
    {
        conn.recv_queued_bytes().fetch_add(len, SeqCst);
    }
    let sent = hybrid().process_send(serv, Pipe::Worker(target), send);
    if let Some(conn) = receive {
        if sent {
            if let Some(thread) = serv
                .state()
                .tables_ref()
                .reactor_thread(usize::from(conn.reactor_id()))
            {
                thread.dispatch_count.set(thread.dispatch_count.get() + 1);
            }
            serv.counters().dispatch_count.fetch_add(1, SeqCst);
            if let Some(gs) = serv
                .port_of_server_fd(conn.server_fd())
                .and_then(crate::port_config::PortConfig::counters)
            {
                gs.dispatch_count.fetch_add(1, SeqCst);
            }
        } else if len > 0 {
            conn.recv_queued_bytes().fetch_sub(len, SeqCst);
        }
    }
    if sent
        && let Some(pid) = close_owner
        && let Some(conn) = serv.state().connection(session, Lookup::Verified)
    {
        conn.set_close_worker(Some((target, pid)));
    }
    sent
}

/// `ProcessFactory::finish`: a worker sends `send` to its session through the reactor
/// thread that owns the connection.
pub(crate) fn finish(serv: view::Server<'_>, send: &SendData) -> bool {
    let (state, config) = (serv.state(), serv.config());
    let (session, len, event) = (send.info().fd, send.info().len, send.info().event());
    let size = config.output_buffer_size.get();
    if len > size {
        log::error_log(
            WARNING,
            DATA_LENGTH_TOO_LARGE,
            c"ProcessFactory::finish",
            format_args!(
                "The length of data [{len}] exceeds the output buffer size[{size}], please use \
                 the sendfile, chunked transfer mode or adjust the output_buffer_size"
            ),
        );
        return false;
    }
    let close = event == Some(ServerEvent::Close);
    let lookup = if close {
        Lookup::Verified
    } else {
        Lookup::VerifiedTls
    };
    let Some(conn) = state.connection(session, lookup) else {
        if !close {
            let m = format_args!("session#{session} does not exists");
            log::error_log(TRACE, SESSION_NOT_EXIST, c"ProcessFactory::finish", m);
        }
        return false;
    };
    if (conn.closed().load(Relaxed) != 0 || conn.peer_closed()) && !close {
        let len = len.cast_signed();
        let m = format_args!("send {len} bytes failed, because session#{session} is closed");
        log::error_log(TRACE, SESSION_CLOSED, c"ProcessFactory::finish", m);
        return false;
    }
    if conn.overflow() && matches!(event, Some(ServerEvent::SendData | ServerEvent::SendFile)) {
        // `process_is_supported_send_yield`: the worker that owns the connection waits.
        let owner = || scheduled(serv, conn.fd()) == current_worker();
        if config.send_yield.get() && config.dispatch_mode.get().is_hash() && owner() {
            log::set_last_error(OUTPUT_SEND_YIELD);
        } else {
            let m = format_args!("send failed, session={session} output buffer overflow");
            log::error_log(
                WARNING,
                OUTPUT_BUFFER_OVERFLOW,
                c"ProcessFactory::finish",
                m,
            );
        }
        return false;
    }
    let mut out = *send;
    let reactor_id = i16::from(conn.reactor_id());
    out.set_route(reactor_id, low16(swoole_get_worker_id().cast_signed()));
    // `serv->get_reactor_pipe_socket(fd, reactor_id)`.
    let pipes = i64::from(state.tables_ref().reactor_pipe_num.get());
    let pipe = i64::from(reactor_id)
        + session.checked_rem(pipes).unwrap_or(0) * i64::from(config.reactor_num.get());
    hybrid().process_send(serv, Pipe::Reactor(worker_id(pipe)), &mut out)
}

/// `ProcessFactory::end`: closes `session`, forwarding an active close to the worker
/// the connection is bound to.
pub(crate) fn end(serv: view::Server<'_>, session: c_long, flags: c_int) -> bool {
    let (state, config) = (serv.state(), serv.config());
    let Some(conn) = state.connection(session, Lookup::Verified) else {
        let m = format_args!("session#{session} does not exists");
        log::error_log(TRACE, SESSION_NOT_EXIST, c"ProcessFactory::end", m);
        return false;
    };
    // Reset the send buffer: close immediately.
    if flags & CLOSE_RESET != 0 {
        conn.set_close_reset(true);
    }
    // The server closes the connection itself.
    if flags & CLOSE_ACTIVELY != 0 {
        conn.set_close_actively(true);
    }
    // Only an active close may be in another worker's binding: forward it there.
    if conn.close_actively() {
        let hash = config.dispatch_mode.get().is_hash();
        let worker = if hash {
            scheduled(serv, conn.fd())
        } else {
            i64::from(conn.fd())
                .checked_rem(config.worker_num.get().into())
                .unwrap_or(0)
        };
        let is_worker = worker_type() == Some(WorkerType::Event);
        if !(is_worker && (!hash || worker == current_worker())) {
            let mut close = SendData::empty(DataHead {
                kind: ServerEvent::Close.code(),
                fd: session,
                reactor_id: i16::from(conn.reactor_id()),
                ..DataHead::default()
            });
            return hybrid().process_send(serv, Pipe::Close(worker_id(worker)), &mut close);
        }
    }
    if conn.closing() {
        let m = format_args!("session#{session} is closing");
        log::error_log(NOTICE, SESSION_CLOSING, c"ProcessFactory::end", m);
        return false;
    }
    if !(conn.close_force() || conn.close_reset()) && conn.closed().load(Relaxed) != 0 {
        let m = format_args!("session#{session} is closed");
        log::error_log(TRACE, SESSION_CLOSED, c"ProcessFactory::end", m);
        return false;
    }
    conn.prevent_connect(session);
    // `Server::if_do_close_callback`: once, by whoever sets `closed`.
    let callback = state.callbacks.slot(CallbackKind::Close).is_set();
    if callback
        && conn
            .closed()
            .compare_exchange(0, 1, Relaxed, Relaxed)
            .is_ok()
    {
        conn.close_callback_pid().store(
            std::process::id().cast_signed(),
            core::sync::atomic::Ordering::Release,
        );
        let call = |info: &mut DataHead| state.callbacks.event(EventSlot::Close, serv, info);
        if crate::base_factory::on_close(|| serv.verified(session), session, call).is_none() {
            return false;
        }
    }
    conn.set_close_errno(0);
    let close = SendData::empty(DataHead {
        fd: session,
        kind: ServerEvent::Close.code(),
        ..DataHead::default()
    });
    finish(serv, &close)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conn_io::tests::{accepted, session};
    use crate::hybrid::tests::{Call, calls};

    fn send(fd: c_long, kind: ServerEvent, len: u32) -> SendData<'static> {
        SendData::empty(DataHead {
            fd,
            kind: kind.code(),
            len,
            ..DataHead::default()
        })
    }

    #[test]
    fn dispatch_reaches_the_worker_of_a_session_it_closed() {
        let (live, _clients) = accepted();
        let conn = session(&live, 1);
        let fd = c_long::from(conn.fd());
        let mut data = send(fd, ServerEvent::RecvData, 4);
        assert!(dispatch(live.server(), &mut data));
        // The fd became the session, and the worker its target.
        assert_eq!(data.info().fd, 1);
        let [Call::Process(Pipe::Worker(_), 1, kind)] = calls()[..] else {
            panic!("one send to a worker");
        };
        assert_eq!(kind, ServerEvent::RecvData.code());
        // The worker closed the session while the reactor still had packages of the
        // same read to dispatch: they and the peer's close go to the worker, which
        // drops them, and the read goes on.
        conn.closed().store(1, Relaxed);
        for kind in [ServerEvent::RecvData, ServerEvent::Close] {
            assert!(dispatch(live.server(), &mut send(fd, kind, 0)));
            assert_eq!(calls(), [Call::Process(Pipe::Worker(0), 1, kind.code())]);
        }
        // A connection that isn't there.
        assert!(!dispatch(
            live.server(),
            &mut send(9999, ServerEvent::RecvData, 0)
        ));
        assert_eq!(calls(), []);
    }

    #[test]
    fn finish_checks_size_session_and_overflow() {
        let (live, _clients) = accepted();
        let serv = live.server();
        serv.config().output_buffer_size.set(8);
        assert!(!finish(serv, &send(1, ServerEvent::SendData, 9)));
        assert!(!finish(serv, &send(99, ServerEvent::SendData, 1)));
        assert_eq!(calls(), []);
        assert!(finish(serv, &send(1, ServerEvent::SendData, 1)));
        assert_eq!(
            calls(),
            [Call::Process(
                Pipe::Reactor(0),
                1,
                ServerEvent::SendData.code()
            )]
        );
        let conn = session(&live, 1);
        conn.set_overflow(true);
        assert!(!finish(serv, &send(1, ServerEvent::SendData, 1)));
        // A close still goes through an overflowing buffer.
        assert!(finish(serv, &send(1, ServerEvent::Close, 0)));
        conn.set_peer_closed(true);
        assert!(!finish(serv, &send(1, ServerEvent::SendData, 1)));
    }

    #[test]
    fn rejected_process_handoff_releases_the_file() {
        let (live, _clients) = accepted();
        let serv = live.server();
        let path =
            std::env::temp_dir().join(format!("swoole-factory-sendfile-{}", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        let mut task = vec![0; 16];
        task.extend(path.as_os_str().as_encoded_bytes());
        task.push(0);
        let head = DataHead {
            fd: 99,
            kind: ServerEvent::SendFile.code(),
            ext_flags: crate::send::SENDFILE_DELETE,
            ..DataHead::default()
        };
        assert!(!crate::factory::finish(serv, &SendData::new(head, &task)));
        assert!(!path.exists());
    }

    #[test]
    fn end_forwards_active_closes_owned_elsewhere() {
        let (live, _clients) = accepted();
        let serv = live.server();
        // The master is no event worker: an active close goes to the bound worker.
        assert!(end(serv, 1, CLOSE_ACTIVELY));
        let [Call::Process(Pipe::Close(_), 1, kind)] = calls()[..] else {
            panic!("one forwarded close");
        };
        assert_eq!(kind, ServerEvent::Close.code());
        // Otherwise the close goes to the reactor thread, once.
        assert!(end(serv, 2, 0));
        assert_eq!(
            calls(),
            [Call::Process(
                Pipe::Reactor(0),
                2,
                ServerEvent::Close.code()
            )]
        );
        let conn = session(&live, 2);
        conn.closed().store(1, Relaxed);
        assert!(!end(serv, 2, 0));
        conn.set_closing(true);
        assert!(!end(serv, 2, 0));
        assert!(!end(serv, 99, 0));
        assert_eq!(calls(), []);
    }
}
