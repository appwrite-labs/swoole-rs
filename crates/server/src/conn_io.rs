//! A connection's read, write and close paths (`src/server/reactor_thread.cc`):
//! `ReactorThread_onRead`, `ReactorThread_onWrite`, `ReactorThread_onClose` and
//! `Server::close_connection`.
//!
//! `--fix-halfclose` (M15) builds have the `halfclose` feature (upstream's
//! `SW_HALFCLOSE_PREQUEUE`): a synchronous process worker keeps its ordered response
//! after a clean FIN, `close_notified` is the terminal read state, and a TLS close notify
//! still owed is queued behind the output (`native/halfclose/prequeue.md`).
use crate::Mode;
use core::ffi::{c_int, c_long};
use core::sync::atomic::Ordering::{Relaxed, Release, SeqCst};
use swoole_rs_corebase::ServerEvent;
use swoole_rs_corebase::reactor::Events;

use swoole_rs_corebase::buffer::EntryKind;
use swoole_rs_corebase::buffer::string::with_thread_buffer;
use swoole_rs_corebase::constants::SW_SEND_BUFFER_SIZE;
use swoole_rs_corebase::reactor::{Event, Heap, SendStall, Socket, SocketFields, what_event_want};
use swoole_rs_corebase::timer::{Held, del_id, delay_held};
use swoole_rs_corebase::tls::upstream as tls;
use swoole_rs_corebase::tls::{Accept, DtlsRead};
use swoole_rs_corebase::{CCast, CellExt, DataHead, microtime};

use crate::base_factory::SendData;
use crate::callbacks::CallbackKind;
use crate::hybrid::hybrid;
use crate::port_config::{PortConfig, ReadEvent};
use crate::reactor_handle::Reactor;
use crate::records::{Connection, Lookup};
use crate::view;

/// `swReturnCode`'s handshake states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handshake {
    Continue,
    Wait,
    Error,
    Ready,
}

/// The longest resume back-off, in milliseconds.
const MAX_WAITING_TIME: u16 = 1024;

/// `ReactorThread_onRead`: finish a pending TLS (or DTLS) handshake, then let the
/// port read, and pause reading while the workers hold too many of its bytes; false
/// where upstream returns `SW_ERR`.
pub(crate) fn read(serv: view::Server<'_>, reactor: Reactor, event: &mut Event) -> bool {
    read_as(BUILT_PREQUEUE, serv, reactor, event)
}

/// [`read`], as a build with `prequeue` (the `halfclose` feature) or without.
fn read_as(prequeue: bool, serv: view::Server<'_>, reactor: Reactor, event: &mut Event) -> bool {
    let state = serv.state();
    let fd = event.fd();
    let Some(sock) = event.socket() else {
        return true;
    };
    let Some(conn) = state
        .connection(c_long::from(fd), Lookup::ByFd)
        .filter(|conn| {
            conn.is_active()
                && conn
                    .socket()
                    .is_some_and(|own| own.as_ptr() == sock.as_ptr())
        })
    else {
        return true;
    };
    let session = conn.session_id();
    if conn.close_queued() {
        // The optional TLS drain may still need a readable event to finish its write.
        return !prequeue
            || !sock.read(|s| !s.ssl().is_null() && s.tls_wants().contains(Events::READ))
            || write(serv, reactor, event);
    }
    if conn.closed().load(SeqCst) != 0
        || conn.peer_closed()
        || conn.recv_paused()
        || conn.recv_shutdown()
        || conn.timer().is_some()
        || (prequeue && sock.read(SocketFields::close_reported))
    {
        return true;
    }
    // The slot found above is `fd`'s, so its listener names the port.
    let port = serv.port_by_server_fd(conn.server_fd());
    // A plain stream goes straight to its port reader. Only a datagram handler
    // or a TLS handshake can run before it and change the receive count.
    let datagram = port.is_some_and(|port| port.config().ssl && port.config().is_dtls());
    let (secure, mark) = sock.read(|s| (!s.ssl().is_null(), s.receive_mark()));
    let before = if datagram || secure {
        if let Some(config) = port.map(view::Port::config)
            && datagram
        {
            match hybrid().dtls_read(config, *sock, fd) {
                DtlsRead::Continue => {}
                DtlsRead::Wait => return true,
                DtlsRead::Abort => {
                    crate::connection::abort(serv, reactor, sock);
                    return true;
                }
                DtlsRead::Error(error) => {
                    if sock.edit(|socket| socket.catch_error(error))
                        == swoole_rs_corebase::reactor::Caught::Close
                    {
                        conn.set_close_errno(error.c_cast::<u16>());
                        return reactor.trigger_close(event);
                    }
                    return true;
                }
            }
        }
        match verify_ssl(serv, reactor, port, *sock) {
            Handshake::Error => {
                crate::connection::abort(serv, reactor, sock);
                return true;
            }
            Handshake::Ready if sock.read(SocketFields::is_dtls) => return true,
            Handshake::Wait => return true,
            Handshake::Ready | Handshake::Continue => {}
        }
        sock.read(SocketFields::receive_mark)
    } else {
        mark
    };
    let Some(port) = port else {
        return false;
    };
    conn.set_last_recv_time(microtime());
    let Some(on_read) = port.config().on_read.get() else {
        return false;
    };
    // A readable event on the live connection of `fd`, of this server's port `port`.
    let retval = on_read(reactor.handle(), port, ReadEvent::new(serv, event, conn));
    if !same_transport(conn, session, *sock) {
        return retval;
    }
    // The same transport is still live after the callback.
    let (received, notified) = sock.read(|s| (s.received_since(before), s.close_reported()));
    if received.cast_signed() > 0 {
        let received = received as u64;
        if let Some(gs) = port.config().counters() {
            gs.total_recv_bytes.fetch_add(received, SeqCst);
        }
        if let Some(gs) = crate::shared::server_counters(state) {
            gs.total_recv_bytes.fetch_add(received, SeqCst);
        }
    }
    if prequeue && notified {
        return retval;
    }
    let config = state.config_ref();
    let max = config.max_queued_bytes.get();
    let process = config.mode_ == Mode::Process;
    if process && max != 0 && conn.timer().is_none() && conn.recv_queued_bytes().load(SeqCst) > max
    {
        conn.set_waiting_time(1);
        if resume_timer(conn, sock) {
            reactor.interest(sock, swoole_rs_corebase::reactor::Interest::RemoveRead);
        }
    }
    retval
}

/// `ReactorThread_verify_ssl_state`: finish a pending TLS handshake, then announce
/// the connection (with the client certificate when the port asks for one).
fn verify_ssl(
    serv: view::Server<'_>,
    reactor: Reactor,
    port: Option<view::Port<'_>>,
    sock: Socket<'_>,
) -> Handshake {
    if !sock.read(SocketFields::tls_handshaking) {
        return Handshake::Continue;
    }
    match tls::socket_ssl_accept(sock) {
        Accept::Ready => {}
        Accept::Wait => return Handshake::Wait,
        Accept::Error => return Handshake::Error,
    }
    let state = serv.state();
    let Some(conn) = state.connection(c_long::from(sock.fd()), Lookup::ByFd) else {
        return Handshake::Error;
    };
    let config = port.map(view::Port::config);
    let (verify_peer, allow_self_signed) = config
        .and_then(|config| config.tls.settings.get())
        .map_or_default(|settings| (settings.verify_peer(), settings.allow_self_signed()));
    let peer =
        || with_thread_buffer(|buffer| tls::socket_ssl_peer_certificate_string(sock, buffer));
    let verified = || {
        tls::require_peer_certificate(sock, c"ReactorThread_verify_ssl_state")
            && tls::socket_ssl_verify(sock, allow_self_signed)
    };
    let wanted = config.is_some_and(client_cert_file);
    let fate = certificate(wanted, verify_peer, peer, verified);
    if fate == Certificate::Rejected {
        return Handshake::Error;
    }
    let Some(held) = conn.socket().filter(|held| held.as_ptr() == sock.as_ptr()) else {
        return Handshake::Wait;
    };
    complete_handshake(
        reactor,
        conn,
        held,
        state.config_ref().enable_delay_receive.get(),
        || {
            if fate == Certificate::Dispatched {
                // The peer's certificate filled this thread's buffer: a copy, which the
                // dispatch reads while the buffer is free to lend again.
                let cert = with_thread_buffer(|buffer| buffer.view().to_vec());
                let info = DataHead {
                    fd: sock.fd().into(),
                    kind: ServerEvent::Connect.code(),
                    reactor_id: reactor.handle().id().cast_signed(),
                    ..DataHead::default()
                };
                hybrid().factory_dispatch(serv, &mut SendData::new(info, &cert));
            } else if state.callbacks.slot(CallbackKind::Connect).is_set() {
                crate::server_methods::notify(serv, conn, ServerEvent::Connect);
            }
        },
    )
}

fn same_transport(conn: Connection<'_>, session: c_long, sock: Socket<'_>) -> bool {
    conn.is_active()
        && conn.session_id() == session
        && conn
            .socket()
            .is_some_and(|own| own.as_ptr() == sock.as_ptr())
}

/// Publish the transition before synchronous callbacks or send-yield waiters
/// can send again. They may also close the session and retire the socket.
pub(crate) fn watermark_transition(
    conn: Connection<'_>,
    sock: Socket<'_>,
    full: bool,
    notify: impl FnOnce(),
) -> bool {
    let session = conn.session_id();
    conn.set_high_watermark(full);
    notify();
    same_transport(conn, session, sock)
}

/// Publish receive policy before Connect, then honor any close, pause or resume it performed.
fn complete_handshake(
    reactor: Reactor,
    conn: Connection<'_>,
    sock: Heap<'_>,
    delayed: bool,
    notify: impl FnOnce(),
) -> Handshake {
    let session = conn.session_id();
    conn.set_ssl_ready(true);
    if delayed {
        conn.set_recv_paused(true);
    }
    notify();
    if !same_transport(conn, session, *sock) {
        return Handshake::Wait;
    }
    if conn.recv_paused()
        || conn.timer().is_some()
        || conn.close_queued()
        || conn.peer_closed()
        || conn.closed().load(SeqCst) != 0
        || sock.read(SocketFields::close_reported)
    {
        return if !sock.read(|s| s.registered_for(Events::READ))
            || reactor.interest(sock, swoole_rs_corebase::reactor::Interest::RemoveRead)
        {
            Handshake::Wait
        } else {
            Handshake::Error
        };
    }
    Handshake::Ready
}

/// What a finished handshake does with the client's certificate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Certificate {
    /// None wanted, or an optional one missing: `onConnect` announces the connection.
    None,
    /// The connect event carries it to the workers.
    Dispatched,
    Rejected,
}

/// The client certificate's fate when the port `wanted` one (it has a client
/// certificate file): the `peer` sent one, and it `verified` when `verify_peer`.
fn certificate(
    wanted: bool,
    verify_peer: bool,
    peer: impl FnOnce() -> bool,
    verified: impl FnOnce() -> bool,
) -> Certificate {
    if verify_peer && !verified() {
        Certificate::Rejected
    } else if !wanted {
        Certificate::None
    } else if peer() {
        Certificate::Dispatched
    } else if verify_peer {
        Certificate::Rejected
    } else {
        Certificate::None
    }
}

/// Whether the TLS port has a client certificate file.
fn client_cert_file(port: &PortConfig) -> bool {
    port.tls
        .settings
        .get()
        .is_some_and(|settings| settings.has_client_cert())
}

/// Arm the receive throttle for this session and transport.
fn resume_timer(conn: Connection<'_>, sock: Heap<'_>) -> bool {
    let session = conn.session_id();
    let transport = sock.as_ptr().addr();
    let timer = swoole_rs_corebase::timer::add_fn(conn.waiting_time().into(), false, move || {
        if let Some(serv) = Reactor::current().and_then(Reactor::server)
            && let Some(firing) = swoole_rs_corebase::timer::firing()
        {
            resume_data_receiving(serv, session, transport, firing);
        }
    });
    conn.set_timer(timer);
    timer.is_some()
}

/// Release only the throttle this timer installed, then reconsider receive interest.
fn resume_data_receiving(serv: view::Server<'_>, session: c_long, transport: usize, firing: Held) {
    let Some(conn) = serv.verified(session) else {
        return;
    };
    let Some(socket) = conn.socket().filter(|s| s.as_ptr().addr() == transport) else {
        return;
    };
    if conn.timer() != Some(firing) {
        return;
    }
    conn.set_timer(None);
    if !conn.close_requested()
        && conn.recv_queued_bytes().load(SeqCst) > serv.config().max_queued_bytes.get()
    {
        conn.set_waiting_time(conn.waiting_time().saturating_mul(2).min(MAX_WAITING_TIME));
        resume_timer(conn, socket);
    }
    crate::send::resume_read(Reactor::thread(), conn, socket);
}

/// Built with the `halfclose` feature.
const BUILT_PREQUEUE: bool = cfg!(feature = "halfclose");

/// `SW_OK` and `SW_ERR` as the reactor's handlers return them.
const OK: c_int = swoole_rs_corebase::constants::ResultCode::SW_OK as c_int;
const ERR: c_int = swoole_rs_corebase::constants::ResultCode::SW_ERR as c_int;

/// A handler's success as the reactor's `SW_OK`/`SW_ERR`.
pub(crate) const fn status(ok: bool) -> c_int {
    if ok { OK } else { ERR }
}

fn write_data(conn: Connection<'_>, sock: Socket<'_>) -> bool {
    let sent = tls::socket_handle_send(sock);
    // A short writev advances the queue but reports SendStall::Wait.
    // Publish that progress to getClientInfo before waiting again.
    conn.set_send_queued_bytes(sock.read(SocketFields::queued_bytes));
    sent
}

/// `ReactorThread_onWrite`: notify a pending close, or flush the output buffer, then
/// report the drained buffer and stop watching for writes once it is empty.
pub(crate) fn write(serv: view::Server<'_>, reactor: Reactor, event: &mut Event) -> bool {
    let state = serv.state();
    let config = state.config_ref();
    let fd = event.fd();
    let port = serv.port_by_fd(fd).map(view::Port::config);
    if config.mode_ == Mode::Process {
        debug_assert_eq!(
            fd % c_int::from(config.reactor_num.get()),
            c_int::from(reactor.handle().id()),
            "a reactor thread writes only its own fds"
        );
    }
    let conn = state.connection(c_long::from(fd), Lookup::ByFd);
    // A session's socket is the event's.
    let Some((conn, sock)) = conn
        .filter(|conn| conn.is_active())
        .and_then(|conn| Some((conn, conn.socket()?)))
    else {
        return false;
    };
    if conn.close_notify() {
        if sock.read(SocketFields::tls_handshaking) {
            return close_connection(serv, reactor, Some(sock));
        }
        crate::server_methods::notify(serv, conn, ServerEvent::Close);
        conn.set_close_notify(false);
        return true;
    } else if config.disable_notify.get() && conn.close_force() {
        return close_connection(serv, reactor, Some(sock));
    }
    while let Some(kind) = sock.read(SocketFields::next_output) {
        let sent = match kind {
            EntryKind::Close => return close_connection(serv, reactor, Some(sock)),
            EntryKind::Sendfile => tls::socket_handle_sendfile(*sock),
            EntryKind::Data => write_data(conn, *sock),
        };
        if !sent {
            match sock.read(SocketFields::send_stall) {
                Some(SendStall::Close) => {
                    let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                    conn.set_close_errno(errno.c_cast::<u16>());
                    return reactor.trigger_close(event);
                }
                Some(SendStall::Wait) => break,
                None => {}
            }
        }
    }
    let queued = sock.read(SocketFields::queued_bytes);
    if conn.overflow() && queued < sock.read(SocketFields::output_limit) {
        conn.set_overflow(false);
    }
    let buffer_empty = state.callbacks.slot(CallbackKind::BufferEmpty).is_set();
    let low_watermark = port.map_or(0, |port| port.buffer_low_watermark.get());
    if conn.high_watermark()
        && queued <= low_watermark
        && !watermark_transition(conn, *sock, false, || {
            if buffer_empty {
                crate::server_methods::notify(serv, conn, ServerEvent::BufferEmpty);
            }
        })
    {
        return true;
    }
    // Read after the notification, which may queue more.
    let (timer, removed, empty) =
        sock.read(|s| (s.send_timer(), s.has_left_reactor(), s.output_drained()));
    if let Some(timer) = timer {
        if empty {
            del_id(timer);
            sock.edit(SocketFields::take_send_timer);
        } else if let Some(port) = port {
            delay_held(
                Some(timer),
                (port.max_idle_time.get() * 1000.0).c_cast::<c_long>(),
            );
        }
    }
    if !conn.peer_closed() && !removed && empty {
        // Draining output preserves an application pause on reads.
        reactor.interest(sock, swoole_rs_corebase::reactor::Interest::RemoveWrite);
    }
    true
}

/// `ReactorThread_onClose`: the peer closed. Close now when nobody is told or a
/// close is already queued, else mark the connection and notify the worker once.
pub(crate) fn peer_close(
    serv: view::Server<'_>,
    reactor: Reactor,
    event: &Event,
    reset: bool,
) -> bool {
    let (Some(conn), Some(sock)) = (
        serv.state().connection(event.fd().into(), Lookup::ByFd),
        event.socket(),
    ) else {
        return false;
    };
    if !conn.is_active()
        || conn
            .socket()
            .is_none_or(|own| own.as_ptr() != sock.as_ptr())
    {
        return false;
    }
    let reason = if sock.read(SocketFields::received_eof) {
        crate::CloseReason::PeerEof
    } else if conn.close_errno() != 0 {
        crate::CloseReason::IoError
    } else {
        crate::CloseReason::SocketEvent
    };
    if !sock.read(SocketFields::has_left_reactor) && !reactor.del(*sock) {
        return false;
    }
    conn.begin_close(reason);
    if reset {
        conn.set_close_force(true);
        conn.set_close_reset(true);
    }
    if serv.config().disable_notify.get() {
        return close_connection(serv, reactor, Some(sock));
    }
    if conn.close_queued() {
        return close_connection(serv, reactor, Some(sock));
    }
    if !sock.edit(SocketFields::claim_close_report) {
        return true;
    }
    // The connection is no longer available.
    conn.set_peer_closed(fin_ends(BUILT_PREQUEUE, serv.state(), conn));
    // An early FIN masks the reset from closing over unread or malformed input.
    if conn.peer_closed()
        && !conn.close_reset()
        && (reason == crate::CloseReason::PeerEof
            || conn.first_close_is(crate::CloseReason::IdleTimeout))
    {
        sock.read(|s| s.finish_stream(false));
    }
    let session = conn.session_id();
    let original = sock.as_ptr();
    // v6.3 process dispatch requires a recovery timer before writing CLOSE to the worker pipe.
    if !track_worker_close(serv, reactor, conn) {
        swoole_rs_corebase::log::warning(
            c"Server::request_close",
            format_args!(
                "failed to monitor worker exit for session#{session}; releasing transport"
            ),
        );
        return close_connection(serv, reactor, Some(sock));
    }
    if crate::server_methods::notify(serv, conn, ServerEvent::Close) {
        return true;
    }
    // The notification can enter PHP and retire this session before returning.
    let Some(socket) = serv
        .verified(session)
        .and_then(crate::Connection::socket)
        .filter(|socket| socket.as_ptr() == original)
    else {
        return false;
    };
    swoole_rs_corebase::log::error_log(
        swoole_rs_corebase::log::LogLevel::SW_LOG_WARNING,
        swoole_rs_error::ErrorCode::SW_ERROR_SESSION_CLOSING as c_int,
        c"Server::request_close",
        format_args!("close notification failed for session#{session}; releasing transport"),
    );
    crate::conn_io::close_connection(serv, reactor, Some(socket))
}

/// Register an active close on its transport owner before handing it to the chosen
/// callback worker. A consumed message must survive that worker exiting unclaimed.
pub(crate) fn forward_close(serv: view::Server<'_>, reactor: Reactor, head: &DataHead) -> bool {
    let Some(conn) = serv.verified(head.fd) else {
        return false;
    };
    if usize::from(conn.reactor_id()) != usize::from(reactor.handle().id()) {
        return false;
    }
    conn.begin_close(crate::CloseReason::Application);
    let worker = u16::try_from(head.reserved)
        .ok()
        .and_then(|id| serv.worker_record(id).map(|worker| (id, worker.pid())));
    let Some((worker, pid)) = worker else {
        close_connection(serv, reactor, conn.socket());
        return false;
    };
    if !track_worker_close(serv, reactor, conn) {
        close_connection(serv, reactor, conn.socket());
        return false;
    }
    conn.set_close_worker(Some((worker, pid)));
    if let Some(thread) = serv
        .state()
        .tables_ref()
        .reactor_thread(usize::from(conn.reactor_id()))
    {
        // This request can arrive after the last exit scan while its target's
        // replacement PID is still unpublished.
        thread.last_worker_exit.set(None);
    }
    conn.set_close_actively(true);
    conn.prevent_connect(head.fd);
    conn.apply_close_flags(head.ext_flags);
    // The owner has applied the flags. Deliver to this logical worker directly,
    // including on retries, without running active-close dispatch again.
    let mut close = SendData::empty(DataHead {
        fd: head.fd,
        kind: ServerEvent::Close.code(),
        reactor_id: i16::from(conn.reactor_id()),
        server_fd: crate::base_factory::low16(conn.server_fd()),
        ..DataHead::default()
    });
    if crate::process_factory::native::send(
        serv,
        crate::process_factory::Pipe::Worker(worker),
        &mut close,
    ) {
        return true;
    }
    close_connection(serv, reactor, conn.socket());
    false
}

/// The owning process-mode reactor checks pending closes after a manager-reaped exit.
/// An acknowledgement removes the session before its descriptor can be reused.
fn track_worker_close(serv: view::Server<'_>, reactor: Reactor, conn: Connection<'_>) -> bool {
    if serv.config().mode_ != Mode::Process || reactor.handle().wait_exit() {
        return true;
    }
    let id = usize::from(reactor.handle().id());
    let Some(thread) = serv.state().tables_ref().reactor_thread(id) else {
        return false;
    };
    if thread.close_timer.get().is_none() {
        let timer = swoole_rs_corebase::timer::add_fn(1000, true, move || {
            if let Some(serv) = reactor.server() {
                check_worker_closes(serv, reactor, id);
            }
        });
        let Some(timer) = timer else { return false };
        thread.close_timer.set(Some(timer));
    }
    thread.waiting_close.with_taken(|waiting| {
        if waiting.is_empty() || conn.close_callback_pid().load(Relaxed) > 0 {
            thread.last_worker_exit.set(None);
        }
        if conn.close_wait_index() == 0 {
            waiting.push(conn.session_id());
            conn.set_close_wait_index(waiting.len());
        }
    });
    true
}

fn check_worker_closes(serv: view::Server<'_>, reactor: Reactor, id: usize) {
    let Some(thread) = serv.state().tables_ref().reactor_thread(id) else {
        return;
    };
    if thread
        .waiting_close
        .with_taken(|waiting| waiting.is_empty())
    {
        if let Some(timer) = thread.close_timer.take() {
            del_id(timer);
        }
        return;
    }
    let exits = serv
        .counters()
        .worker_exits
        .load(core::sync::atomic::Ordering::Acquire);
    if thread.last_worker_exit.replace(Some(exits)) == Some(exits) {
        return;
    }
    let pending = thread.waiting_close.with_taken(|waiting| {
        waiting.retain(|&session| serv.verified(session).is_some());
        for (index, &session) in waiting.iter().enumerate() {
            if let Some(conn) = serv.verified(session) {
                conn.set_close_wait_index(index + 1);
            }
        }
        waiting.clone()
    });
    let mut live_processes = Vec::new();
    let mut alive = |pid| {
        if let Some(&(_, alive)) = live_processes.iter().find(|&&(seen, _)| seen == pid) {
            return alive;
        }
        let alive = loop {
            match swoole_rs_corebase::sys::kill(pid, 0) {
                Ok(()) => break true,
                Err(error) if error.raw_os_error() == Some(libc::EINTR) => {}
                Err(error) => break error.raw_os_error() != Some(libc::ESRCH),
            }
        };
        live_processes.push((pid, alive));
        alive
    };
    for session in pending {
        let Some(conn) = serv.verified(session) else {
            continue;
        };
        let claimed = conn
            .close_callback_pid()
            .load(core::sync::atomic::Ordering::Acquire);
        if claimed > 0 {
            if !alive(claimed) {
                close_connection(serv, reactor, conn.socket());
            }
            continue;
        }
        let Some((worker_id, original)) = conn.close_worker() else {
            continue;
        };
        let replacement = serv
            .worker_record(worker_id)
            .map_or(0, swoole_rs_corebase::process::worker_record::Worker::pid);
        if replacement <= 0 || replacement == original {
            if original <= 0 || !alive(original) {
                // Replacement publication need not increment the exit sequence again.
                thread.last_worker_exit.set(None);
            }
            continue;
        }
        let mut close = SendData::empty(DataHead {
            fd: session,
            kind: ServerEvent::Close.code(),
            reactor_id: i16::from(conn.reactor_id()),
            server_fd: crate::base_factory::low16(conn.server_fd()),
            ..DataHead::default()
        });
        // Preserve the original logical worker, bypassing custom dispatch on retries.
        if crate::process_factory::native::send(
            serv,
            crate::process_factory::Pipe::Worker(worker_id),
            &mut close,
        ) && let Some(conn) = serv.verified(session)
        {
            conn.set_close_worker(Some((worker_id, replacement)));
        }
        // A failed write or a replacement exit before registration needs another pass.
        thread.last_worker_exit.set(None);
    }
}

/// Whether the peer's FIN ends the connection. A synchronous process worker with
/// fixed-worker dispatch still owes its ordered response after a clean FIN; other
/// modes, TLS and fatal closes are terminal (always, without `prequeue`).
fn fin_ends(prequeue: bool, state: &crate::ServerState, conn: Connection<'_>) -> bool {
    let config = state.config_ref();
    let dispatch_func = state.callbacks.slot(CallbackKind::DispatchFunc).is_set();
    !prequeue
        || config.mode_ != Mode::Process
        || !config.dispatch_mode.get().is_hash()
        || dispatch_func
        || config.enable_coroutine.get()
        || conn.ssl()
        || conn.close_errno() != 0
        || conn.close_force()
        || conn.close_reset()
}

/// `Server::close_connection`: release what the connection holds, count the close,
/// clear its session and move the max fd down past it, then take the socket from the
/// connection and close it. False unless `sock` is its connection's.
pub(crate) fn close_connection(
    serv: view::Server<'_>,
    reactor: Reactor,
    sock: Option<Heap<'_>>,
) -> bool {
    let state = serv.state();
    let Some(sock) = sock else {
        return false;
    };
    let fd = sock.fd();
    // A session socket's connection is its fd's slot, which owns it.
    let Some(conn) = state
        .connection(c_long::from(fd), Lookup::ByFd)
        .filter(|conn| {
            conn.socket()
                .is_some_and(|own| own.as_ptr() == sock.as_ptr())
        })
    else {
        return false;
    };
    close_owned_connection(serv, reactor, conn, sock)
}

/// Retire the transport already verified by its owning reactor. Callers keep the
/// connection/socket pair together and enter no callbacks before this operation.
pub(crate) fn close_owned_connection(
    serv: view::Server<'_>,
    reactor: Reactor,
    conn: Connection<'_>,
    sock: Heap<'_>,
) -> bool {
    let state = serv.state();
    let fd = sock.fd();
    let port = serv.port_of_server_fd(conn.server_fd());
    if let Some(timer) = conn.timer() {
        del_id(timer);
        conn.set_timer(None);
    }
    let removed = sock.read(SocketFields::has_left_reactor);
    // A live reactor can finish the TLS close after draining queued output.
    if BUILT_PREQUEUE && !reactor.handle().destroyed() && owes_close_notify(conn, *sock) {
        if !conn.close_queued() {
            queue_close(conn, *sock);
        }
        let events = sock.read(|s| what_event_want(s, Events::WRITE));
        let op = if removed {
            swoole_rs_corebase::reactor::ChangeOp::Add
        } else {
            swoole_rs_corebase::reactor::ChangeOp::Set
        };
        if reactor.change(sock, op, events) {
            return true;
        }
    }
    if let Some(mut websocket) = conn.take_websocket_buffer() {
        websocket.dispose();
        sock.edit(SocketFields::drop_fragment);
    }
    if !removed && !reactor.del(*sock) {
        return false;
    }
    if let Some(index) = conn.close_wait_index().checked_sub(1)
        && let Some(thread) = state
            .tables_ref()
            .reactor_thread(usize::from(reactor.handle().id()))
    {
        thread.waiting_close.with_taken(|waiting| {
            waiting.swap_remove(index);
            conn.set_close_wait_index(0);
            if let Some(moved) = waiting
                .get(index)
                .and_then(|&session| serv.verified(session))
            {
                moved.set_close_wait_index(index + 1);
            }
        });
    }
    count_close(state, port, reactor);
    let ssl = sock.read(|s| !s.ssl().is_null());
    if ssl {
        tls::socket_ssl_close_quietly(*sock, conn.peer_closed());
    }
    sock.edit(SocketFields::free_recv_buffer);
    if let Some(port) = port
        && port.open_http_protocol.get()
    {
        (crate::port_config::methods().destroy_http_request)(conn);
    }
    {
        let _guard_slot = conn.hold_slot();
        conn.begin_close(if conn.recv_shutdown() {
            crate::CloseReason::WorkerShutdown
        } else {
            crate::CloseReason::ServerError
        });
        if let Some(session) = state.session(conn.session_id()) {
            session.set_fd(0);
        }
        conn.active().store(false, Release);
    }
    lower_max_fd(state, fd);
    conn.clear_object();
    // The slot's last write, after the socket leaves it and before close(fd): an
    // accept that gets the fd back acquires it before reusing the slot.
    conn.free_socket(|| conn.closed().store(1, Release));
    true
}

/// Whether a clean close of a ready TLS stream owes a close notify that its
/// shutdown could not send now.
fn owes_close_notify(conn: Connection<'_>, sock: Socket<'_>) -> bool {
    let (ready_stream, ssl_closed) = sock.read(|s| {
        let stream = s.is_stream();
        (
            !s.ssl().is_null() && s.tls_ready() && stream,
            s.tls_closed(),
        )
    });
    ready_stream
        && !(conn.peer_closed() || conn.close_force() || conn.close_reset() || ssl_closed)
        && !tls::socket_ssl_shutdown(sock)
        && sock.read(SocketFields::tls_wants) != Events::NONE
}

/// Queues a close behind the socket's output.
fn queue_close(conn: Connection<'_>, sock: Socket<'_>) {
    sock.edit(|s| {
        s.open_output_queue(SW_SEND_BUFFER_SIZE);
        s.queue_close();
    });
    conn.set_close_queued(true);
}

/// The close's counts: the server's and the port's closes and connections, which
/// base mode counts per reactor.
fn count_close(state: &crate::ServerState, port: Option<&PortConfig>, reactor: Reactor) {
    let gs = crate::shared::server_counters(state);
    let (Some(gs), Some(config)) = (gs, port) else {
        return;
    };
    let Some(port) = config.counters() else {
        return;
    };
    gs.close_count.fetch_add(1, SeqCst);
    port.close_count.fetch_add(1, SeqCst);
    if state.config_ref().mode_ == Mode::Base {
        let id = usize::from(reactor.handle().id());
        let server = state.tables_ref().connection_nums.records();
        for cells in [server, config.cells()] {
            if let Some(cell) = cells.get(id) {
                cell.fetch_sub(1, SeqCst);
            }
        }
    } else {
        gs.connection_num.fetch_sub(1, SeqCst);
        port.connection_num.fetch_sub(1, SeqCst);
    }
}

/// The connection list's max fd moves down past `fd`, if it was `fd`.
fn lower_max_fd(state: &crate::ServerState, fd: c_int) {
    let Some(gs) = crate::shared::server_counters(state) else {
        return;
    };
    let bounds = state.fd_bounds(gs);
    let _guard = state.locked.lock();
    if fd == bounds.max_fd() {
        let mut find = fd - 1;
        while !state
            .connection(c_long::from(find), Lookup::ByFd)
            .is_some_and(Connection::is_active)
            && find > bounds.min_fd()
        {
            find -= 1;
        }
        bounds.max_fd.store(find, Relaxed);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fixture::LiveServer;
    use crate::hybrid::tests::{Call, calls};

    /// The live server with sessions 1 and 2 accepted, and their clients.
    pub(crate) fn accepted() -> (LiveServer, [std::net::TcpStream; 2]) {
        let live = LiveServer::new();
        let bus = crate::reactor_ops::PoolBus::std(swoole_rs_bus::MessageBus::create(
            swoole_rs_corebase::constants::SW_BUFFER_SIZE_STD as usize,
        ));
        let threads =
            crate::reactor_ops::ThreadRecord::new_array(1, crate::objects::Bus::over(&bus));
        live.state().tables_ref().install_reactor_threads(threads);
        let clients = [(); 2].map(|()| {
            let client = live.connect();
            let event = live.accept_event();
            crate::connection::accept(live.server(), live.reactor(), &event);
            client
        });
        drop(calls());
        (live, clients)
    }

    /// Session `id`, which its reactor thread reads.
    pub(crate) fn session(live: &LiveServer, id: c_long) -> Connection<'_> {
        let conn = live.state().connection(id, Lookup::Verified).unwrap();
        let sock = conn.socket().unwrap();
        if sock.read(|s| s.removed) {
            assert!(live.reactor().change(
                sock,
                swoole_rs_corebase::reactor::ChangeOp::Add,
                Events::READ
            ));
        }
        conn
    }

    pub(crate) fn closed(conn: Connection<'_>) -> bool {
        !conn.is_active() && conn.closed().load(Relaxed) == 1 && conn.socket().is_none()
    }

    #[test]
    fn close_releases_counts_and_moves_the_max_fd() {
        let (live, _clients) = accepted();
        let (serv, reactor) = (live.server(), live.reactor());
        let (mut one, mut two) = (session(&live, 1), session(&live, 2));
        if one.fd() > two.fd() {
            core::mem::swap(&mut one, &mut two);
        }
        let gs = live.counters();
        let bounds = serv.fd_bounds();
        bounds.max_fd.store(two.fd(), Relaxed);
        bounds.min_fd.store(0, Relaxed);
        let (gs_before, port_before) = (
            gs.connection_num.load(SeqCst),
            live.port_counters().connection_num.load(SeqCst),
        );
        let session_id = two.session_id();
        assert!(close_connection(serv, reactor, two.socket()));
        assert!(closed(two));
        assert!(two.first_close_is(crate::CloseReason::ServerError));
        assert_eq!(bounds.max_fd(), one.fd(), "down to the open session");
        let session = live.state().session(session_id).unwrap();
        assert_eq!(session.fd(), 0, "the session is clear");
        bounds.max_fd.store(one.fd() + 1, Relaxed);
        assert!(close_connection(serv, reactor, one.socket()));
        assert!(closed(one));
        assert_eq!(bounds.max_fd(), one.fd() + 1, "not the max fd");
        assert_eq!(gs.close_count.load(SeqCst), 2);
        assert_eq!(live.port_counters().close_count.load(SeqCst), 2);
        assert_eq!(gs.connection_num.load(SeqCst), gs_before - 2);
        assert_eq!(
            live.port_counters().connection_num.load(SeqCst),
            port_before - 2
        );
        assert!(!close_connection(serv, reactor, None));
        assert_eq!(calls(), [], "nobody is told");
    }

    // core-tests/src/server/connection_state.cpp
    #[test]
    fn abort_escalation_preserves_first_close_reason() {
        thread_local! { static CALLBACKS: core::cell::Cell<u32> = const { core::cell::Cell::new(0) }; }
        CALLBACKS.set(0);
        let (live, _clients) = accepted();
        let (serv, conn) = (live.server(), session(&live, 1));
        let id = conn.session_id();
        serv.set_callback(crate::callbacks::Callback::Close(|_, _| {
            CALLBACKS.set(CALLBACKS.get() + 1);
        }));
        // The process worker runs the callback and sends CLOSE to the fixture's
        // reactor pipe. The transport stays live until its owner consumes CLOSE.
        assert!(crate::base_factory::end(
            serv,
            id,
            crate::factory::CLOSE_ACTIVELY
        ));
        assert!(!conn.close_force());
        conn.set_close_errno(u16::try_from(libc::EIO).unwrap());
        assert!(peer_close(serv, live.reactor(), &conn.event(0, 0), true));
        assert!(conn.close_force());
        assert!(conn.close_reset());
        assert!(conn.first_close_is(crate::CloseReason::Application));
        assert_eq!(CALLBACKS.get(), 1);
        assert!(crate::send::send_event_to_connection(
            serv,
            &DataHead {
                fd: id,
                kind: ServerEvent::Close.code(),
                ..DataHead::default()
            },
            &[]
        ));
        assert!(closed(conn));
        assert_eq!(CALLBACKS.get(), 1);
    }

    #[test]
    fn peer_close_notifies_once() {
        let (live, mut clients) = accepted();
        let (serv, reactor) = (live.server(), live.reactor());
        let conn = session(&live, 1);
        let fd = conn.fd();
        clients[0].shutdown(std::net::Shutdown::Write).unwrap();
        let mut poll = [libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        }];
        assert_eq!(swoole_rs_corebase::sys::poll(&mut poll, 2000).unwrap(), 1);
        assert_eq!(
            tls::recv(*conn.socket().unwrap(), &mut [0u8; 1], 0),
            Some(0)
        );
        let event = conn.event(0, 0);
        assert!(peer_close(serv, reactor, &event, false));
        assert!(conn.first_close_is(crate::CloseReason::PeerEof));
        let close = Call::Notify(
            c_long::from(fd),
            0,
            ServerEvent::Close.code(),
            u16::try_from(live.listener_fd).unwrap(),
        );
        assert_eq!(calls(), [close]);
        assert!(conn.peer_closed(), "upstream: the connection is gone");
        assert!(conn.socket().unwrap().read(|s| s.close_notified));
        assert!(conn.is_active(), "the worker closes it");
        clients[0]
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        assert_eq!(
            std::io::Read::read(&mut clients[0], &mut [0; 1]).unwrap(),
            0
        );

        let conn = session(&live, 2);
        conn.set_close_queued(true);
        assert!(peer_close(serv, reactor, &conn.event(0, 0), false));
        assert_eq!(calls(), [], "a queued close closes now");
        assert!(closed(conn));
        assert!(!peer_close(serv, reactor, &conn.event(0, 0), false), "gone");
    }

    #[test]
    fn peer_close_releases_a_session_when_monitoring_is_unavailable() {
        let (mut live, _clients) = accepted();
        drop(live.tables_mut().take_reactor_threads());
        let conn = session(&live, 1);
        assert!(peer_close(
            live.server(),
            live.reactor(),
            &conn.event(0, 0),
            false
        ));
        assert!(closed(conn));
        assert_eq!(calls(), []);
    }

    #[test]
    fn peer_close_closes_when_nobody_is_told() {
        let (live, _clients) = accepted();
        live.server().config().disable_notify.set(true);
        let conn = session(&live, 1);
        let event = conn.event(0, 0);
        assert!(peer_close(live.server(), live.reactor(), &event, false));
        assert!(closed(conn));
        assert_eq!(calls(), []);
    }

    #[test]
    fn prequeue_keeps_a_synchronous_process_response() {
        let (mut live, _clients) = accepted();
        let (state, conn) = (live.state(), session(&live, 1));
        let config = state.config_ref();
        assert_eq!(
            config.dispatch_mode.get(),
            crate::DispatchMode::FD_MOD,
            "fixed by fd"
        );
        config.enable_coroutine.set(false);
        assert!(!fin_ends(true, state, conn), "owed its response");
        assert!(fin_ends(false, state, conn), "upstream");
        config.dispatch_mode.set(crate::DispatchMode::ROUND);
        assert!(fin_ends(true, state, conn), "round robin");
        config.dispatch_mode.set(crate::DispatchMode::FD_MOD);
        config.enable_coroutine.set(true);
        assert!(fin_ends(true, state, conn), "a coroutine worker");
        config.enable_coroutine.set(false);
        let terminal: [fn(Connection<'_>, bool); 4] = [
            |c, on| c.set_ssl(on),
            |c, on| c.set_close_errno(u16::from(on)),
            |c, on| c.set_close_force(on),
            |c, on| c.set_close_reset(on),
        ];
        for set in terminal {
            set(conn, true);
            assert!(fin_ends(true, state, conn));
            set(conn, false);
        }
        live.config_mut().mode_ = Mode::Base;
        let (state, conn) = (live.state(), session(&live, 1));
        assert!(fin_ends(true, state, conn), "base mode");
    }

    /// `bytes` queued on the connection's socket.
    pub(crate) fn queue(conn: Connection<'_>, bytes: &[u8]) {
        conn.socket().unwrap().edit(|s| {
            s.open_output_queue(0);
            s.queue_output(bytes);
        });
    }

    #[test]
    fn write_flushes_the_output_then_reads_again() {
        use std::io::Read;
        let (live, [mut client, _]) = accepted();
        let (serv, reactor) = (live.server(), live.reactor());
        let conn = session(&live, 1);
        queue(conn, b"queued");
        conn.set_high_watermark(true);
        assert!(!crate::dispatch::sendwait(serv, 1, b"overtake"));
        assert_eq!(
            swoole_rs_corebase::log::last_error(),
            swoole_rs_error::ErrorCode::SW_ERROR_OPERATION_NOT_SUPPORT as c_int
        );
        let sock = conn.socket().unwrap();
        reactor.change(
            sock,
            swoole_rs_corebase::reactor::ChangeOp::Set,
            Events::READ | Events::WRITE,
        );
        assert!(write(serv, reactor, &mut conn.event(0, 0)));
        let mut got = [0; 6];
        client.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"queued");
        assert_eq!(
            sock.read(|s| (s.queued_bytes(), s.output_drained())),
            (0, true)
        );
        assert_eq!(conn.send_queued_bytes(), 0);
        assert!(
            !conn.high_watermark(),
            "rearm without a BufferEmpty callback"
        );
        let events = sock.read(|s| s.events);
        assert!(!events.intersects(Events::WRITE), "reads only");
        assert_eq!(calls(), []);
        conn.active().store(false, Relaxed);
        assert!(!write(serv, reactor, &mut conn.event(0, 0)), "gone");
    }

    #[test]
    fn write_publishes_partial_vectored_progress() {
        use std::os::{fd::AsRawFd, unix::net::UnixStream};
        use swoole_rs_corebase::{constants::SocketType, reactor::SocketRecord};

        let (writer, reader) = UnixStream::pair().unwrap();
        writer.set_nonblocking(true).unwrap();
        let mut socket = SocketRecord::with_fd(writer.as_raw_fd(), 0);
        socket.socket_type = SocketType::SW_SOCK_UNIX_STREAM.raw();
        if cfg!(miri) {
            // Miri has no setsockopt. Leave 4096 bytes free in its fixed-size socketpair.
            use std::io::{Read, Write};
            loop {
                if let Err(err) = (&writer).write_all(&[0; 4096]) {
                    assert_eq!(err.kind(), std::io::ErrorKind::WouldBlock);
                    break;
                }
            }
            (&reader).read_exact(&mut [0; 4096]).unwrap();
        } else {
            socket.set_kernel_buffer_size(false, true, 4096).unwrap();
        }
        socket.open_output_queue(0);
        let chunk = [0; 2048];
        for _ in 0..16 {
            socket.queue_output(&chunk);
        }
        let sock = Socket::new(&mut socket);
        let record = crate::records::ConnectionRecord::default();
        let conn = Connection::from(&record);
        let initial = sock.read(SocketFields::queued_bytes);
        conn.set_send_queued_bytes(initial);
        assert!(!write_data(conn, sock));
        let remaining = sock.read(SocketFields::queued_bytes);
        assert!(
            remaining > 0 && remaining < initial,
            "{remaining} of {initial}"
        );
        assert_eq!(conn.send_queued_bytes(), remaining);
    }

    #[test]
    fn watermark_transition_stops_on_close_or_session_reuse() {
        use swoole_rs_corebase::reactor::{OwnedSocket, SocketRecord};
        let record = crate::records::ConnectionRecord::default();
        let conn = Connection::from(&record);
        conn.active().store(true, Relaxed);
        conn.set_session_id(1);
        conn.hold_socket(OwnedSocket::new(Box::new(SocketRecord::with_fd(-1, 0))));
        let sock = *conn.socket().unwrap();
        assert!(!watermark_transition(conn, sock, true, || {
            assert!(conn.high_watermark());
            conn.set_session_id(2);
        }));
        assert!(!watermark_transition(conn, sock, false, || {
            assert!(!conn.high_watermark());
            conn.active().store(false, Relaxed);
            conn.free_socket(|| conn.clear());
        }));
    }

    #[test]
    fn buffer_notifications_can_send_again() {
        let (live, _clients) = accepted();
        let conn = session(&live, 1);
        let sock = conn.socket().unwrap();
        sock.edit(|s| s.direct_send = false);
        live.port().buffer_high_watermark.set(1);
        live.state()
            .callbacks
            .set(crate::callbacks::Callback::BufferFull(|_, _| {}));
        let send = || {
            let info = DataHead {
                fd: 1,
                kind: ServerEvent::SendData.code(),
                ..DataHead::default()
            };
            assert!(crate::send::send_event_to_connection(
                live.server(),
                &info,
                b"x"
            ));
        };
        assert!(watermark_transition(conn, *sock, true, send));
        assert_eq!(calls(), [], "nested send must not notify Full again");
        assert!(watermark_transition(conn, *sock, false, send));
        assert!(conn.high_watermark(), "nested send began a new cycle");
        assert_eq!(calls().len(), 1);
    }

    #[test]
    fn write_notifies_or_closes_a_pending_close() {
        let (live, _clients) = accepted();
        let (serv, reactor) = (live.server(), live.reactor());
        let conn = session(&live, 1);
        conn.set_close_notify(true);
        queue(conn, b"kept");
        assert!(write(serv, reactor, &mut conn.event(0, 0)));
        let close = Call::Notify(
            c_long::from(conn.fd()),
            0,
            ServerEvent::Close.code(),
            conn.server_fd().c_cast(),
        );
        assert_eq!(calls(), [close]);
        assert!(!conn.close_notify());
        let queued = conn.socket().unwrap().read(SocketFields::queued_bytes);
        assert_eq!(queued, 4, "nothing flushed");

        live.server().config().disable_notify.set(true);
        let conn = session(&live, 2);
        conn.set_close_force(true);
        assert!(write(serv, reactor, &mut conn.event(0, 0)));
        assert!(closed(conn), "a forced close nobody is told of");
    }

    std::thread_local! {
        static READS: core::cell::RefCell<Vec<c_int>> = const { core::cell::RefCell::new(Vec::new()) };
    }

    /// The port's `onRead`: receives 5 bytes and fails, so its result is told apart.
    fn on_read(
        _: swoole_rs_corebase::reactor::Running<'_>,
        _: view::Port<'_>,
        read: ReadEvent<'_>,
    ) -> bool {
        let (_, event, _) = read.into_parts();
        READS.with_borrow_mut(|reads| reads.push(event.fd()));
        let sock = event.socket().unwrap();
        sock.edit(|s| s.total_recv_bytes += 5);
        false
    }

    /// The fds the port read since the last call.
    fn reads() -> Vec<c_int> {
        READS.with_borrow_mut(core::mem::take)
    }

    /// The live server with sessions 1 and 2 accepted, whose port reads with [`on_read`].
    fn reading() -> (LiveServer, [std::net::TcpStream; 2]) {
        let (live, clients) = accepted();
        live.port().on_read.set(Some(on_read));
        drop(reads());
        (live, clients)
    }

    #[test]
    fn read_lets_the_port_read() {
        let (live, _clients) = reading();
        let (serv, reactor) = (live.server(), live.reactor());
        let conn = session(&live, 1);
        assert!(
            !read(serv, reactor, &mut conn.event(0, 0)),
            "the port's result"
        );
        assert_eq!(reads(), [conn.fd()]);
        assert!(conn.last_recv_time() > 0.0, "stamped");
        assert_eq!(live.counters().total_recv_bytes.load(SeqCst), 5);
        assert_eq!(live.port_counters().total_recv_bytes.load(SeqCst), 5);
        assert_eq!(conn.waiting_time(), 0, "no queue limit");
        conn.active().store(false, SeqCst);
        assert!(read(serv, reactor, &mut conn.event(0, 0)));
        assert_eq!(reads(), [], "a stale event");
    }

    #[test]
    fn read_fails_on_a_port_without_on_read() {
        let (live, _clients) = reading();
        live.port().on_read.set(None);
        let conn = session(&live, 1);
        assert!(!read(live.server(), live.reactor(), &mut conn.event(0, 0)));
        assert_eq!(reads(), [], "nothing read");
        assert_eq!(live.counters().total_recv_bytes.load(SeqCst), 0);
        assert_eq!(live.port_counters().total_recv_bytes.load(SeqCst), 0);
    }

    #[test]
    fn read_pauses_a_process_connection_over_its_queue() {
        let (mut live, _clients) = reading();
        let (serv, reactor) = (live.server(), live.reactor());
        live.state().config_ref().max_queued_bytes.set(8);
        let conn = session(&live, 1);
        conn.recv_queued_bytes().store(9, SeqCst);
        assert!(
            !read(serv, reactor, &mut conn.event(0, 0)),
            "the port's result"
        );
        assert_eq!(conn.waiting_time(), 1);
        assert!(conn.timer().is_some(), "resumes on a timer");
        let events = conn.socket().unwrap().read(|s| s.events);
        assert!(!events.intersects(Events::READ), "paused");

        let conn = session(&live, 2);
        conn.recv_queued_bytes().store(8, SeqCst);
        read(serv, reactor, &mut conn.event(0, 0));
        assert_eq!(conn.waiting_time(), 0, "at the limit");
        conn.recv_queued_bytes().store(9, SeqCst);
        live.config_mut().mode_ = Mode::Base;
        let (serv, conn) = (live.server(), session(&live, 2));
        read(serv, reactor, &mut conn.event(0, 0));
        assert_eq!(conn.waiting_time(), 0, "base mode");
        assert_eq!(reads().len(), 3);
    }

    #[test]
    fn receive_throttle_only_rearms_its_own_live_transport() {
        let (live, _clients) = reading();
        let (serv, conn) = (live.server(), session(&live, 1));
        let socket = conn.socket().unwrap().as_ptr().addr();
        let id = conn.session_id();
        serv.config().max_queued_bytes.set(8);
        conn.recv_queued_bytes().store(9, SeqCst);
        read(serv, live.reactor(), &mut conn.event(0, 0));
        let firing = conn.timer().unwrap();
        for (session, transport, timer) in [
            (id, socket, Held::detached(1)),
            (
                id,
                session(&live, 2).socket().unwrap().as_ptr().addr(),
                firing,
            ),
            (0, socket, firing),
        ] {
            resume_data_receiving(serv, session, transport, timer);
            assert_eq!(conn.timer(), Some(firing));
            assert_eq!(conn.waiting_time(), 1);
        }

        resume_data_receiving(serv, id, socket, firing);
        let replacement = conn.timer().unwrap();
        assert_ne!(replacement, firing);
        assert_eq!(conn.waiting_time(), 2);
        del_id(firing);
        conn.set_closing(true);
        resume_data_receiving(serv, id, socket, replacement);
        assert!(conn.timer().is_none(), "a closing connection cannot rearm");
        assert_eq!(conn.waiting_time(), 2);
        assert!(
            !conn
                .socket()
                .unwrap()
                .read(|s| s.registered_for(Events::READ))
        );
        del_id(replacement);
    }

    #[test]
    fn releasing_the_receive_throttle_preserves_pause_and_shutdown() {
        for shutdown in [false, true] {
            let (live, _clients) = reading();
            let conn = session(&live, 1);
            let serv = live.server();
            serv.config().max_queued_bytes.set(8);
            conn.recv_queued_bytes().store(9, SeqCst);
            read(serv, live.reactor(), &mut conn.event(0, 0));
            let firing = conn.timer().unwrap();
            conn.set_recv_paused(!shutdown);
            conn.set_recv_shutdown(shutdown);
            conn.recv_queued_bytes().store(0, SeqCst);
            let sock = conn.socket().unwrap();
            resume_data_receiving(serv, conn.session_id(), sock.as_ptr().addr(), firing);
            assert!(conn.timer().is_none());
            assert!(!sock.read(|s| s.registered_for(Events::READ)));
            del_id(firing);
        }
    }

    // core-tests/src/server/connection_state.cpp: same published transport and missing DTLS session.
    #[test]
    fn dtls_read_without_a_session_retires_the_connection() {
        let (mut live, _clients) = reading();
        live.enable_ssl();
        let conn = session(&live, 1);
        let id = conn.session_id();
        let context = swoole_rs_corebase::tls::TlsContext::new();
        context
            .borrow_configuration()
            .set_value(swoole_rs_corebase::tls::Value::Protocols(i64::from(
                swoole_rs_corebase::tls::SslVersion::SW_SSL_DTLS.bits(),
            )));
        drop(live.port().ssl_context.replace(Some(context)));
        live.reactor().hold_server(live.server());
        crate::reactor_thread::init_reactor(live.server(), live.reactor());
        let handler = swoole_rs_corebase::reactor::reactor_upstream::reactor_get_handler(
            live.reactor().handle(),
            swoole_rs_corebase::constants::FdType::SW_FD_SESSION as c_int,
            Events::READ,
        )
        .expect("the session read handler is installed");
        assert!(handler(live.reactor().handle(), &mut conn.event(0, 0)));
        assert!(live.state().connection(id, Lookup::Verified).is_none());
        assert_eq!(live.counters().abort_count.load(SeqCst), 0);
        assert_eq!(live.port_counters().abort_count.load(SeqCst), 0);
        assert_eq!(live.counters().close_count.load(SeqCst), 1);
        assert_eq!(live.port_counters().close_count.load(SeqCst), 1);
    }

    #[test]
    fn dtls_read_errors_wait_or_request_one_close() {
        for outcome in [
            DtlsRead::Wait,
            DtlsRead::Error(libc::EAGAIN),
            DtlsRead::Error(libc::EINTR),
            DtlsRead::Error(libc::ECONNRESET),
        ] {
            let (mut live, _clients) = reading();
            live.enable_ssl();
            let conn = session(&live, 1);
            let context = swoole_rs_corebase::tls::TlsContext::new();
            context
                .borrow_configuration()
                .set_value(swoole_rs_corebase::tls::Value::Protocols(i64::from(
                    swoole_rs_corebase::tls::SslVersion::SW_SSL_DTLS.bits(),
                )));
            drop(live.port().ssl_context.replace(Some(context)));
            live.reactor().hold_server(live.server());
            crate::reactor_thread::init_reactor(live.server(), live.reactor());
            live.reactor()
                .set_error_handler(crate::reactor_entry::on_close);
            live.server().config().disable_notify.set(true);
            crate::hybrid::tests::DTLS_READ.set(Some(outcome));
            assert!(read(live.server(), live.reactor(), &mut conn.event(0, 0)));
            assert_eq!(reads(), []);
            let terminal = outcome == DtlsRead::Error(libc::ECONNRESET);
            assert_eq!(conn.is_active(), !terminal);
            assert_eq!(
                live.counters().close_count.load(SeqCst),
                u64::from(terminal)
            );
            assert_eq!(live.counters().abort_count.load(SeqCst), 0);
        }
    }

    #[test]
    fn tls_delay_is_visible_to_connect_and_preserves_write_interest() {
        let (live, _clients) = reading();
        let conn = session(&live, 1);
        let sock = conn.socket().unwrap();
        assert!(
            live.reactor()
                .interest(sock, swoole_rs_corebase::reactor::Interest::AddWrite)
        );
        assert_eq!(
            complete_handshake(live.reactor(), conn, sock, true, || {
                assert!(conn.ssl_ready());
                assert!(conn.recv_paused());
                assert!(read(live.server(), live.reactor(), &mut conn.event(0, 0)));
                assert!(reads().is_empty(), "a reentrant read observes the delay");
            }),
            Handshake::Wait
        );
        assert_eq!(sock.read(|s| s.events), Events::WRITE);
    }

    #[test]
    fn tls_connect_resume_and_pause_control_the_completed_handshake() {
        for resume in [true, false] {
            let (live, _clients) = reading();
            let conn = session(&live, 1);
            let sock = conn.socket().unwrap();
            let outcome = complete_handshake(live.reactor(), conn, sock, resume, || {
                let info = DataHead {
                    fd: conn.session_id(),
                    kind: if resume {
                        ServerEvent::ResumeRecv
                    } else {
                        ServerEvent::PauseRecv
                    }
                    .code(),
                    ..DataHead::default()
                };
                assert!(crate::send::send_event_to_connection(
                    live.server(),
                    &info,
                    &[]
                ));
            });
            assert_eq!(
                outcome,
                if resume {
                    Handshake::Ready
                } else {
                    Handshake::Wait
                }
            );
            assert_eq!(sock.read(|s| s.registered_for(Events::READ)), resume);
        }
    }

    #[test]
    fn tls_connect_close_stops_before_touching_the_retired_transport() {
        let (live, _clients) = reading();
        let conn = session(&live, 1);
        let sock = conn.socket().unwrap();
        assert_eq!(
            complete_handshake(live.reactor(), conn, sock, true, || {
                assert!(close_connection(live.server(), live.reactor(), Some(sock)));
            }),
            Handshake::Wait
        );
        assert!(closed(conn));
        assert_eq!(live.counters().close_count.load(SeqCst), 1);
    }

    // tests/modules/halfclose: a read event cached across a queued close.
    #[test]
    fn prequeue_reads_stop_at_a_queued_or_notified_close() {
        let (live, _clients) = reading();
        let (serv, reactor) = (live.server(), live.reactor());
        let conn = session(&live, 1);
        conn.set_close_queued(true);
        assert!(read_as(false, serv, reactor, &mut conn.event(0, 0)));
        assert_eq!(reads(), [], "v6.3 stops reading while queued output drains");
        assert!(read_as(true, serv, reactor, &mut conn.event(0, 0)));
        assert_eq!(reads(), [], "a queued plain close is not read");
        conn.set_close_queued(false);
        conn.socket().unwrap().edit(|s| s.close_notified = true);
        assert!(read_as(true, serv, reactor, &mut conn.event(0, 0)));
        assert_eq!(reads(), [], "notified is terminal");
        assert!(
            !read_as(false, serv, reactor, &mut conn.event(0, 0)),
            "the port's result"
        );
    }

    #[test]
    fn a_client_certificate_is_dispatched_or_rejected() {
        let fate = |wanted, verify_peer, peer, verified| {
            certificate(wanted, verify_peer, || peer, || verified)
        };
        assert_eq!(
            fate(false, true, false, false),
            Certificate::Rejected,
            "verification also applies without a client certificate file"
        );
        assert_eq!(
            fate(true, true, false, false),
            Certificate::Rejected,
            "missing"
        );
        assert_eq!(
            fate(true, false, false, false),
            Certificate::None,
            "optional"
        );
        assert_eq!(
            fate(true, true, true, false),
            Certificate::Rejected,
            "rejected"
        );
        assert_eq!(
            fate(true, true, true, true),
            Certificate::Dispatched,
            "verified"
        );
        assert_eq!(
            fate(true, false, true, false),
            Certificate::Dispatched,
            "unverified"
        );
    }

    #[test]
    fn a_plain_connection_needs_no_handshake() {
        let (live, _clients) = accepted();
        let sock = session(&live, 1).socket().unwrap();
        let port = live.server().port_by_fd(sock.fd());
        let handshake = verify_ssl(live.server(), live.reactor(), port, *sock);
        assert_eq!(handshake, Handshake::Continue);
    }
}

#[cfg(test)]
#[path = "../../../tests/modules/ports/close_recovery.rs"]
mod close_recovery;
