//! Accepting connections and their idle and health checks.
use core::ffi::{c_int, c_long};
use core::sync::atomic::Ordering::{Acquire, Relaxed, Release, SeqCst};
use swoole_rs_corebase::ServerEvent;
use swoole_rs_corebase::reactor::Events;

use swoole_rs_corebase::constants::{
    SW_ACCEPT_MAX_COUNT as ACCEPT_MAX_COUNT, SW_ACCEPT_RETRY_TIME,
    SW_MAX_CONNECTION as MAX_CONNECTION, SW_SESSION_LIST_SIZE as SESSION_LIST_SIZE, SocketType,
    SocketTypeCode,
};
use swoole_rs_corebase::reactor::{Event, Heap, OwnedSocket, SocketFields};
use swoole_rs_corebase::{CCast, log};
use swoole_rs_error::ErrorCode as E;

use crate::reactor_handle::Reactor;
use crate::records::Lookup;
use crate::{Connection, Mode, view};
use swoole_rs_corebase::log::LogLevel::SW_LOG_WARNING as LOG_WARNING;

use swoole_rs_corebase::sys::errno;

/// `Server::accept_connection`: up to `SW_ACCEPT_MAX_COUNT` sockets per readable
/// event on `reactor`, this thread's.
pub(crate) fn accept(serv: view::Server<'_>, reactor: Reactor, event: &Event) {
    let Some(listener) = event.socket() else {
        return;
    };
    // A listening socket's object is its port.
    let Some(port) = serv
        .state()
        .listed_port(listener.read(swoole_rs_corebase::reactor::SocketFields::attached_object))
    else {
        return;
    };
    for _ in 0..ACCEPT_MAX_COUNT {
        // The record `accepted` just made: the connection takes it, or `discard` frees it.
        let accepted = listener.edit(swoole_rs_corebase::reactor::SocketFields::accepted);
        let Some(sock) = accepted.map(OwnedSocket::new) else {
            if accept_failed(serv, errno()) {
                continue;
            }
            return;
        };
        let fd = sock.socket().fd();
        if i64::from(fd) >= i64::from(serv.max_connection()) {
            let m = format_args!("Too many connections [now: {fd}]");
            log::error_log(
                LOG_WARNING,
                E::SW_ERROR_SERVER_TOO_MANY_SOCKET as c_int,
                c"Server::accept_connection",
                m,
            );
            discard(serv, Some(port), sock);
            disable_accept(serv);
            return;
        }
        if !dispatch(serv, reactor, port, sock, |port, conn| {
            incoming(serv, reactor, port, conn)
        }) {
            return;
        }
    }
}

/// Whether the batch retries after `accept()` failed with `errno`. Out of
/// descriptors, accepting waits for the retry timer.
fn accept_failed(serv: view::Server<'_>, errno: c_int) -> bool {
    match errno {
        libc::EAGAIN => return false,
        libc::EINTR => return true,
        libc::EMFILE | libc::ENFILE => disable_accept(serv),
        _ => {}
    }
    log::sys_warning(
        c"Server::accept_connection",
        format_args!("accept() failed"),
    );
    false
}

/// Transfer an unpublished socket to the reactor selected by its descriptor.
pub(crate) fn dispatch<'a>(
    serv: view::Server<'a>,
    reactor: Reactor,
    port: view::Port<'a>,
    sock: OwnedSocket,
    start: impl FnOnce(view::Port<'a>, Connection<'a>) -> bool,
) -> bool {
    let owner = sock.socket().fd() % c_int::from(serv.config().reactor_num.get());
    if serv.config().mode_ == Mode::Base
        || serv.config().single_thread.get()
        || (swoole_rs_corebase::thread_kind() != crate::THREAD_MASTER
            && c_int::from(reactor.handle().id()) == owner)
    {
        return initialize(serv, reactor, port, sock, start);
    }
    handoff(serv, port, sock)
}

/// The registry keeps the socket alive across queued and kernel-buffered sends.
/// Once sent, the producer must not access it: the owner may already have closed it.
fn handoff(serv: view::Server<'_>, port: view::Port<'_>, sock: OwnedSocket) -> bool {
    let fd = sock.socket().fd();
    let head = swoole_rs_corebase::DataHead {
        fd: c_long::from(fd),
        reactor_id: (fd % c_int::from(serv.config().reactor_num.get())).c_cast(),
        kind: ServerEvent::Incoming.code(),
        server_fd: u16::try_from(port.fd()).unwrap_or(u16::MAX),
        ..swoole_rs_corebase::DataHead::default()
    };
    serv.state().queue_connection(port.fd(), sock);
    if crate::event_worker::native::send_to_reactor_thread(serv, &head).is_some() {
        return true;
    }
    discard_pending(serv, fd);
    false
}

/// Consume a notification once, including when shutdown rejects it.
pub(crate) fn adopt<'a>(
    serv: view::Server<'a>,
    reactor: Reactor,
    fd: c_int,
    start: impl FnOnce(view::Port<'a>, Connection<'a>) -> bool,
) {
    let pending = serv.state().take_connection(fd);
    let Some((server_fd, sock)) = pending else {
        return;
    };
    let port = serv.port_by_server_fd(server_fd);
    if !reactor.handle().wait_exit()
        && let Some(port) = port
    {
        initialize(serv, reactor, port, sock, start);
    } else {
        discard(serv, port, sock);
    }
}

/// Release an unsent or unread notification's socket, if no consumer took it.
pub(crate) fn discard_pending(serv: view::Server<'_>, fd: c_int) {
    let pending = serv.state().take_connection(fd);
    if let Some((server_fd, sock)) = pending {
        discard(serv, serv.port_by_server_fd(server_fd), sock);
    }
}

/// After all consumers stop, reclaim even handoffs whose pipe wrapper was destroyed.
pub(crate) fn discard_all_pending(serv: view::Server<'_>) {
    for (server_fd, sock) in serv.state().drain_connections() {
        discard(serv, serv.port_by_server_fd(server_fd), sock);
    }
}

/// Only the owning reactor sets up TLS, publishes the session and calls onConnect.
fn initialize<'a>(
    serv: view::Server<'a>,
    reactor: Reactor,
    port: view::Port<'a>,
    sock: OwnedSocket,
    start: impl FnOnce(view::Port<'a>, Connection<'a>) -> bool,
) -> bool {
    debug_assert!(
        serv.config().mode_ == Mode::Base
            || sock.socket().fd() % c_int::from(serv.config().reactor_num.get())
                == c_int::from(reactor.handle().id()),
        "only the owning reactor initializes an accepted socket"
    );
    if i64::from(sock.socket().fd()) >= i64::from(serv.max_connection())
        || (port.config().ssl
            && !sock.socket().read(|s| s.tls.dtls)
            && !crate::port_tls::ssl_create(port.config(), sock.socket()))
    {
        discard(serv, Some(port), sock);
        return false;
    }
    sock.socket().edit(|s| {
        if s.tls.dtls {
            s.send_in_dtls_records();
        } else {
            s.send_in_chunks();
        }
    });
    let conn = match add(serv, port, sock, port.fd()) {
        Ok(conn) => conn,
        Err(sock) => {
            discard(serv, Some(port), sock);
            return false;
        }
    };
    if start(port, conn) {
        return true;
    }
    if let Some(sock) = conn.socket() {
        abort(serv, reactor, sock);
    }
    false
}

/// `Server::add_connection(port, sock, server_fd)`: the next free session slot after
/// `session_round` takes `sock`, and its fd's connection slot is set up and owns it.
///
/// # Errors
/// `sock`, which no connection took, when its fd has no slot or every session is taken.
pub fn add<'a>(
    serv: view::Server<'a>,
    port: view::Port<'_>,
    sock: OwnedSocket,
    server_fd: c_int,
) -> Result<Connection<'a>, OwnedSocket> {
    let state = serv.state();
    let config = serv.config();
    let ls = port.config();
    let gs = serv.counters();
    let fd = sock.socket().fd();
    let Some(conn) = state.tables_ref().connection_at(fd) else {
        return Err(sock);
    };
    // C++'s ReactorId (uint8_t).
    let reactor_id = if config.mode_ == Mode::Base {
        swoole_rs_corebase::process::methods::swoole_get_worker_id().c_cast::<u8>()
    } else {
        (fd % c_int::from(config.reactor_num.get())).c_cast::<u8>()
    };
    // `sw_spinlock`, with `SW_SPINLOCK_LOOP_N`.
    let cpus = u32::from(swoole_rs_corebase::swr_v1_core_cpu_num());
    swoole_rs_corebase::utilities::swr_v1_utils_spinlock(Some(&gs.spinlock), cpus, 1024);
    let mut session_id = gs.session_round.load(Relaxed);
    let mut found = false;
    for _ in 0..serv.max_connection() {
        session_id += 1;
        let Some(session) = state.session(session_id) else {
            continue;
        };
        if session.fd() == 0 {
            session.set_id(session_id);
            session.set_reactor_bits((session.reactor_bits() & !0xff) | u32::from(reactor_id));
            session.set_fd(fd);
            found = true;
            break;
        }
    }
    if found {
        gs.session_round.store(session_id, Relaxed);
    }
    gs.spinlock.store(0, Release);
    if !found {
        let m = format_args!("no available session slot, fd={fd}");
        log::error_log(
            LOG_WARNING,
            E::SW_ERROR_SERVER_TOO_MANY_SOCKET as c_int,
            c"Server::add_connection",
            m,
        );
        return Err(sock);
    }
    let buffer_size = ls.socket_buffer_size.get().cast_unsigned();
    let socket = sock.socket();
    socket.edit(|s| {
        s.attach_object(conn.as_ptr());
        s.note_left_reactor();
        s.limit_output(buffer_size);
        s.clear_io_timeouts();
    });

    let listener = ls.listening_socket();
    let tcp = listener.is_some_and(|l| l.read(swoole_rs_corebase::reactor::SocketFields::is_tcp));
    if ls.open_tcp_nodelay.get() && tcp && !socket.edit(SocketFields::keep_tcp_nodelay) {
        log::sys_warning(
            c"Server::add_connection",
            format_args!("setsockopt(TCP_NODELAY) failed"),
        );
    }
    for (name, label, size) in [
        (
            libc::SO_RCVBUF,
            "SO_RCVBUF",
            ls.kernel_socket_recv_buffer_size.get(),
        ),
        (
            libc::SO_SNDBUF,
            "SO_SNDBUF",
            ls.kernel_socket_send_buffer_size.get(),
        ),
    ] {
        if size > 0
            && swoole_rs_corebase::sys::setsockopt(fd, libc::SOL_SOCKET, name, &size).is_err()
        {
            let m = format_args!("setsockopt({label}, {size}) failed");
            log::sys_warning(c"Server::add_connection", m);
        }
    }
    if !ls.ssl {
        socket.edit(SocketFields::allow_direct_send);
    }
    let guard = conn.hold_slot();
    conn.closed().load(Acquire);
    conn.active().store(false, Relaxed);
    state.tables_ref().reset_connection(fd);
    conn.open_session(session_id);
    init(serv, conn, ls, sock, server_fd, reactor_id);
    drop(guard);

    let bounds = state.fd_bounds(gs);
    {
        let _guard = state.locked.lock();
        if fd > bounds.max_fd() {
            bounds.max_fd.store(fd, Relaxed);
        } else if fd < bounds.min_fd() {
            bounds.min_fd.store(fd, Relaxed);
        }
    }

    gs.accept_count.fetch_add(1, Relaxed);
    let port_gs = ls.counters();
    if let Some(port_gs) = port_gs {
        port_gs.accept_count.fetch_add(1, Relaxed);
    }
    if config.mode_ == Mode::Base {
        // Base mode counts connections per worker; the reactor id is the accepting worker's.
        let at = usize::from(reactor_id);
        for cell in [
            serv.worker_connections(at),
            serv.port_worker_connections(port, at),
        ]
        .into_iter()
        .flatten()
        {
            cell.fetch_add(1, SeqCst);
        }
    } else {
        gs.connection_num.fetch_add(1, SeqCst);
        if let Some(port_gs) = port_gs {
            port_gs.connection_num.fetch_add(1, SeqCst);
        }
    }
    Ok(conn)
}

/// The connection's fields from its socket: the peer address, then the local one
/// `getsockname` writes over it in the socket.
fn init(
    serv: view::Server<'_>,
    conn: Connection<'_>,
    ls: &crate::port_config::PortConfig,
    sock: OwnedSocket,
    server_fd: c_int,
    reactor_id: u8,
) {
    let state = serv.state();
    let (ssl, local_port, local_addr_index) = sock.socket().edit(|sock| {
        // The peer the accept recorded, typed as the socket, then the socket's own name,
        // which `get_name` types the same way.
        let (addr, len) = sock.address_storage();
        let kind = sock.socket_type;
        conn.set_info(swoole_rs_corebase::net_types::SocketAddress { addr, len, kind });
        sock.get_name();
        let (local, _) = sock.address_storage();
        let v6 = kind != SocketType::SW_SOCK_TCP.raw();
        // The family's address bytes, as they are stored.
        let (inet_v6, inet_v4) = (local.v6().sin6_addr.s6_addr, local.v4().sin_addr.s_addr);
        let inet_v4 = inet_v4.to_ne_bytes();
        let addr: &[u8] = if v6 { &inet_v6 } else { &inet_v4 };
        let index = crate::local_addr::index(state, v6, addr);
        (!sock.ssl().is_null(), sock.port(), index)
    });
    conn.set_fd(sock.socket().fd());
    conn.set_reactor_id(reactor_id);
    conn.set_server_fd(server_fd);
    let now = swoole_rs_corebase::microtime();
    conn.set_last_recv_time(now);
    conn.set_connect_time(now);
    conn.closed().store(0, Relaxed);
    conn.set_worker_id(-1);
    conn.set_socket_type(SocketTypeCode(ls.r#type));
    // The slot is empty: `reset_connection` cleared it, and each close takes its socket.
    conn.hold_socket(sock);
    conn.set_ssl(ssl);
    conn.info().kind = conn.socket_type().0;
    conn.set_local_port(local_port);
    conn.set_local_addr_index(local_addr_index);
    // Last: a reactor thread that sees the slot active (`is_active`) reads the fields
    // above, which this publishes.
    conn.active().store(true, Release);
}

/// Close a published accept on its owner, balancing it with one close count.
pub(crate) fn abort(serv: view::Server<'_>, reactor: Reactor, sock: Heap<'_>) {
    crate::conn_io::close_connection(serv, reactor, Some(sock));
}

/// `Server::abort_connection` of an accepted socket no connection took: counted, then
/// freed.
pub(crate) fn discard(serv: view::Server<'_>, port: Option<view::Port<'_>>, sock: OwnedSocket) {
    count_abort(serv, port);
    swoole_rs_corebase::tls::upstream::socket_free(Some(sock));
}

fn count_abort(serv: view::Server<'_>, port: Option<view::Port<'_>>) {
    serv.counters().abort_count.fetch_add(1, SeqCst);
    if let Some(gs) = port.and_then(|port| port.config().counters()) {
        gs.abort_count.fetch_add(1, SeqCst);
    }
}

/// `Server::connection_incoming(reactor, conn)`, over `port`, the one `conn` arrived
/// on: the idle timer, reading, and `onConnect`; false when one failed.
pub(crate) fn incoming(
    serv: view::Server<'_>,
    reactor: Reactor,
    port: view::Port<'_>,
    conn: Connection<'_>,
) -> bool {
    let Some(sock) = conn.socket() else {
        return false;
    };
    let idle = port.config().max_idle_time.get();
    if idle > 0.0 {
        let timer = idle_timer(conn, idle);
        sock.edit(|s| s.watch_recv_idle(idle, timer));
    }
    if !sock.read(|s| s.ssl().is_null()) {
        return reactor.add(sock, Events::READ);
    }
    // Delayed receive waits for the resume command.
    conn.set_recv_paused(serv.config().enable_delay_receive.get());
    if !conn.recv_paused() && !reactor.add(sock, Events::READ) {
        return false;
    }
    if serv.has_callback(crate::callbacks::CallbackKind::Connect)
        && !crate::server_methods::notify(serv, conn, ServerEvent::Connect)
    {
        return false;
    }
    true
}

/// `swoole_timer_add(sec2msec(idle), true, Server::get_timeout_callback(...))`: the
/// persistent idle check of `conn`, on this thread's reactor, or none.
pub(crate) fn idle_timer(
    conn: Connection<'_>,
    idle: f64,
) -> Option<swoole_rs_corebase::timer::Held> {
    // sec2msec's (long) cast.
    let msec = (idle * 1000.0).c_cast::<c_long>();
    let session = conn.session_id();
    swoole_rs_corebase::timer::add_fn(msec, true, move || {
        // The server of the reactor that armed the timer: this thread's.
        let Some(reactor) = Reactor::current() else {
            return;
        };
        // Only the session that armed the timer can expire.
        if let Some(serv) = reactor.server()
            && let Some(conn) = serv.state().connection(session, Lookup::Verified)
        {
            idle_timeout(serv, reactor, conn);
        }
    })
}

/// The idle timer: closes a connection idle in both directions for `max_idle_time`.
pub(crate) fn idle_timeout(serv: view::Server<'_>, reactor: Reactor, conn: Connection<'_>) {
    if conn.protect() {
        return;
    }
    let idle = serv
        .port_by_server_fd(conn.server_fd())
        .map_or(0.0, |port| port.config().max_idle_time.get());
    let now = swoole_rs_corebase::reactor::steady_ms();
    let active = conn
        .socket()
        .map_or_default(|s| s.read(|s| s.active_within(now, idle * 1000.0)));
    if !active && begin_idle_close(serv, reactor, conn, None) {
        reactor.trigger_close(&mut conn.event(0, 0));
    }
}

/// Detach an expired (or over-budget) stream and signal EOF before dispatching its close
/// notification. A queued heartbeat rechecks its original generation, owner and
/// current activity under the same slot lock as `protect()`, before publishing close.
pub(crate) fn begin_idle_close(
    serv: view::Server<'_>,
    reactor: Reactor,
    conn: Connection<'_>,
    heartbeat_session: Option<c_long>,
) -> bool {
    let guard = conn.hold_slot();
    if let Some(session) = heartbeat_session
        && (!conn.current_session(session)
            || u16::from(conn.reactor_id()) != reactor.handle().id()
            || serv.healthy(swoole_rs_corebase::microtime(), conn))
    {
        return false;
    }
    let Some(socket) = conn.socket() else {
        return false;
    };
    // The owner tracks a pending notification even before a worker PID is
    // published. Recovery or callback dispatch retires it; another timeout cannot.
    if conn.close_force()
        && conn.closed().load(Relaxed) == 0
        && conn.close_worker().map_or_else(
            || conn.close_wait_index() != 0,
            |(worker, pid)| serv.worker_record(worker).is_some_and(|w| w.pid() == pid),
        )
    {
        return false;
    }
    if serv.config().disable_notify.get()
        || conn.closed().load(Relaxed) != 0
        || conn.close_force()
        || (conn.ssl() && !conn.ssl_ready())
        || socket.read(SocketFields::tls_handshaking)
    {
        conn.begin_close(crate::CloseReason::IdleTimeout);
        // Publish the close before releasing the lock shared with protect().
        conn.set_close_force(true);
        // Physical cleanup can call back into the server and reacquire this slot.
        drop(guard);
        crate::conn_io::close_connection(serv, reactor, Some(socket));
        return false;
    }
    if !socket.read(SocketFields::has_left_reactor) && !reactor.del(*socket) {
        return false;
    }
    swoole_rs_corebase::timer::del_disarmed(socket.edit(SocketFields::disarm_recv_timer));
    if !conn.close_reset() {
        socket.read(|s| s.finish_stream(true));
    }
    conn.begin_close(crate::CloseReason::IdleTimeout);
    conn.set_close_force(true);
    true
}

/// `Server::disable_accept`: stop accepting on stream ports until the retry timer.
pub(crate) fn disable_accept(serv: view::Server<'_>) {
    /// `SW_ACCEPT_RETRY_TIME`, in milliseconds.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a constant, where c_cast can't run: 1.0 second is 1000"
    )]
    const RETRY_MSEC: c_long = (SW_ACCEPT_RETRY_TIME * 1000.0) as c_long;
    let timer = swoole_rs_corebase::timer::add_fn(RETRY_MSEC, false, || {
        // The server of the reactor that armed the timer: this thread's.
        if let Some(serv) = Reactor::current().and_then(Reactor::server) {
            enable_accept(serv);
        }
    });
    let tables = serv.state().tables_ref();
    tables.enable_accept_timer.store(timer);
    if timer.is_none() {
        return;
    }
    for_stream_ports(serv, |reactor, sock| reactor.del(*sock));
}

/// The accept retry timer: accept on stream ports again.
pub(crate) fn enable_accept(serv: view::Server<'_>) {
    for_stream_ports(serv, |reactor, sock| reactor.add(sock, Events::READ));
    let tables = serv.state().tables_ref();
    tables.enable_accept_timer.store(None);
}

/// `swoole_event_add`/`_del` on each stream port's listening socket.
fn for_stream_ports(serv: view::Server<'_>, change: impl Fn(Reactor, Heap<'_>) -> bool) {
    let reactor = Reactor::thread();
    for port in serv.ports() {
        if !SocketType::from_raw(port.config().r#type).is_some_and(SocketType::is_dgram) {
            port.with_socket(|sock| change(reactor, sock));
        }
    }
}

/// `Server::set_max_connection`: 0 means the default, bounded by the session list
/// and `SwooleG.max_sockets`.
pub fn set_max_connection(serv: view::Server<'_>, requested: u32) {
    let tables = serv.state().tables_ref();
    if tables.connections_mapped() {
        let m = format_args!("max_connection must be set before server create");
        log::warning(c"Server::set_max_connection", m);
        return;
    }
    let max_sockets = swoole_rs_corebase::max_sockets();
    let mut value = requested;
    if value == 0 {
        value = MAX_CONNECTION.min(max_sockets);
    } else if value > SESSION_LIST_SIZE {
        value = SESSION_LIST_SIZE;
        let m = format_args!(
            "max_connection is exceed the SW_SESSION_LIST_SIZE, it's reset to {SESSION_LIST_SIZE}"
        );
        log::warning(c"Server::set_max_connection", m);
    }
    if max_sockets > 0 && value > max_sockets {
        value = max_sockets;
        let m = format_args!("max_connection is exceed the maximum value, it's reset to {value}");
        log::warning(c"Server::set_max_connection", m);
    }
    tables.set_max_connection(value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::LiveServer;
    use std::io::{ErrorKind, Read};
    use std::net::TcpStream;

    const OK: c_int = swoole_rs_corebase::constants::ResultCode::SW_OK as c_int;

    /// The read handler's status, which upstream's accept always returns `SW_OK`.
    fn accept_on(live: &LiveServer) -> c_int {
        let event = live.accept_event();
        accept(live.server(), live.reactor(), &event);
        OK
    }

    #[test]
    fn eagain_ends_an_empty_batch() {
        let live = LiveServer::new();
        assert_eq!(accept_on(&live), OK, "nothing to accept");
        assert_eq!(live.counters().accept_count.load(Relaxed), 0, "no accept");
    }

    #[test]
    fn too_many_connections_aborts_and_disables_accept() {
        let live = LiveServer::new();
        set_tables_max(&live, 1);
        let mut client = live.connect();
        assert_eq!(accept_on(&live), OK, "a full table is not fatal");
        let gs = live.counters();
        assert_eq!(gs.abort_count.load(Relaxed), 1, "aborted");
        assert_eq!(
            live.port_counters().abort_count.load(Relaxed),
            1,
            "on the port"
        );
        assert_eq!(gs.accept_count.load(Relaxed), 0, "no connection made");
        assert!(
            live.state().tables_ref().enable_accept_timer.is_some(),
            "accepting waits for the retry timer"
        );
        assert_closed(live, &mut client);
    }

    #[test]
    fn a_full_session_list_aborts() {
        let live = LiveServer::new();
        // Every session `max_connection` tries after the round is taken.
        for id in 1..=crate::fixture::CONNECTIONS {
            let id = c_long::try_from(id).unwrap();
            live.state().session(id).unwrap().set_fd(1);
        }
        let mut client = live.connect();
        assert_eq!(accept_on(&live), OK, "not fatal");
        let gs = live.counters();
        assert_eq!(gs.abort_count.load(Relaxed), 1, "aborted");
        assert_eq!(gs.session_round.load(Relaxed), 0, "the round stays");
        assert_eq!(gs.spinlock.load(Relaxed), 0, "the lock is released");
        assert_closed(live, &mut client);
    }

    #[test]
    fn session_ids_continue_from_the_round_and_skip_taken_slots() {
        let live = LiveServer::new();
        live.counters().session_round.store(41, Relaxed);
        live.state().session(42).unwrap().set_fd(1);
        let _client = live.connect();
        assert_eq!(accept_on(&live), OK);
        let gs = live.counters();
        assert_eq!(
            gs.session_round.load(Relaxed),
            43,
            "bound to the next free id"
        );
        let session = live.state().session(43).unwrap();
        let conn = live
            .state()
            .tables_ref()
            .connection_at(session.fd())
            .unwrap();
        assert_eq!(conn.session_id(), 43, "the connection has it");
        assert_eq!(conn.server_fd(), live.listener_fd, "from the listener");
        assert!(conn.is_active(), "active");
        conn.socket().unwrap().read(|s| {
            assert!(s.direct_send, "plain sockets send directly");
            assert_eq!(
                s.chunk_size,
                swoole_rs_corebase::constants::SW_SEND_BUFFER_SIZE,
                "chunked"
            );
            assert_eq!(
                s.attached_object(),
                conn.as_ptr(),
                "the socket names its connection"
            );
        });
    }

    #[test]
    fn single_thread_reads_inline_and_counts_the_fd_range() {
        let live = LiveServer::new();
        live.server().config().single_thread.set(true);
        let _first = live.connect();
        assert_eq!(accept_on(&live), OK, "EAGAIN ends the batch");
        let _second = live.connect();
        assert_eq!(accept_on(&live), OK, "EAGAIN ends the batch");
        let gs = live.counters();
        assert_eq!(gs.accept_count.load(Relaxed), 2, "both accepted");
        assert_eq!(gs.connection_num.load(Relaxed), 2, "both counted");
        let first = live.state().session(1).unwrap().fd();
        let second = live.state().session(2).unwrap().fd();
        assert_eq!(
            live.server().fd_bounds().max_fd(),
            first.max(second),
            "maxfd grows to the highest fd"
        );
        let conn = live.state().tables_ref().connection_at(second).unwrap();
        assert!(reading(*conn.socket().unwrap()), "reading");
    }

    #[test]
    fn abort_closes_a_connection_through_the_reactor() {
        let live = LiveServer::new();
        live.server().config().single_thread.set(true);
        let mut client = live.connect();
        assert_eq!(accept_on(&live), OK);
        let fd = live.state().session(1).unwrap().fd();
        let sock = live
            .state()
            .tables_ref()
            .connection_at(fd)
            .unwrap()
            .socket()
            .unwrap();
        abort(live.server(), live.reactor(), sock);
        assert_eq!(
            live.counters().abort_count.load(Relaxed),
            0,
            "published accepts close"
        );
        assert_eq!(
            live.port_counters().abort_count.load(Relaxed),
            0,
            "published accepts close on the port"
        );
        assert_eq!(live.counters().close_count.load(Relaxed), 1);
        assert_eq!(live.port_counters().close_count.load(Relaxed), 1);
        assert_closed(live, &mut client);
    }

    #[test]
    fn delayed_receive_waits_for_the_resume() {
        let live = LiveServer::new();
        live.server().config().single_thread.set(true);
        live.server().config().enable_delay_receive.set(true);
        let _client = live.connect();
        assert_eq!(accept_on(&live), OK);
        let fd = live.state().session(1).unwrap().fd();
        let sock = live
            .state()
            .tables_ref()
            .connection_at(fd)
            .unwrap()
            .socket()
            .unwrap();
        assert!(!reading(*sock), "not read yet");
    }

    #[test]
    fn idle_timeout_closes_only_idle_connections() {
        let live = LiveServer::new();
        live.port().max_idle_time.set(1.0);
        let _client = live.connect();
        live.server().config().single_thread.set(true);
        accept_on(&live);
        let fd = live.state().session(1).unwrap().fd();
        let conn = live.state().tables_ref().connection_at(fd).unwrap();
        let sock = conn.socket().unwrap();
        assert!(
            sock.read(|s| s.recv_timer).is_some(),
            "the idle timer is armed"
        );
        let now = swoole_rs_corebase::reactor::steady_ms();
        sock.edit(|s| {
            s.last_received_time = now;
            s.last_sent_time = now;
        });
        idle_timeout(live.server(), live.reactor(), conn);
        assert!(!conn.close_force(), "active");

        conn.set_protect(true);
        sock.edit(|s| s.last_received_time = 0.0);
        idle_timeout(live.server(), live.reactor(), conn);
        assert!(!conn.close_force(), "protected");

        conn.set_protect(false);
        idle_timeout(live.server(), live.reactor(), conn);
        assert!(
            !conn.close_force(),
            "recent output keeps the connection active"
        );
        sock.edit(|s| s.last_sent_time = 0.0);
        idle_timeout(live.server(), live.reactor(), conn);
        assert!(conn.close_force(), "idle receive closes with notify");
    }

    #[test]
    fn accept_retry_reenables_stream_ports() {
        let live = LiveServer::new();
        let listener = live.port_socket();
        assert!(live.reactor().add(listener, Events::READ), "reading");
        disable_accept(live.server());
        let tables = live.state().tables_ref();
        assert!(tables.enable_accept_timer.is_some(), "armed");
        assert!(!reading(*listener), "no longer reading");
        enable_accept(live.server());
        assert!(!tables.enable_accept_timer.is_some(), "cleared");
        assert!(reading(*listener), "reading again");
    }

    #[test]
    fn eintr_retries_and_running_out_of_descriptors_disables_accept() {
        let live = LiveServer::new();
        let listener = live.port_socket();
        assert!(live.reactor().add(listener, Events::READ), "reading");
        let tables = live.state().tables_ref();
        let armed = || tables.enable_accept_timer.is_some();
        assert!(accept_failed(live.server(), libc::EINTR), "EINTR retries");
        assert!(!accept_failed(live.server(), libc::EAGAIN), "EAGAIN ends");
        assert!(
            !accept_failed(live.server(), libc::ECONNABORTED),
            "others end"
        );
        assert!(
            !armed() && reading(*listener),
            "none of them disables accept"
        );
        for errno in [libc::EMFILE, libc::ENFILE] {
            assert!(!accept_failed(live.server(), errno), "{errno} ends");
            assert!(armed(), "{errno} arms the retry timer");
            assert!(!reading(*listener), "{errno} stops reading");
            enable_accept(live.server());
        }
    }

    #[test]
    fn max_connection_bounds() {
        let live = LiveServer::new();
        let before = live.server().max_connection();
        set_max_connection(live.server(), 7);
        assert_eq!(live.server().max_connection(), before, "too late");

        // SAFETY: the fixture's tables, which no other thread reads.
        let tables = unsafe { &mut *live.state().tables() };
        let list = core::mem::take(tables.connection_list_mut());
        let run = |requested| {
            set_max_connection(live.server(), requested);
            live.server().max_connection()
        };
        let sockets = swoole_rs_corebase::max_sockets();
        let bound = |value: u32| {
            if sockets > 0 {
                value.min(sockets)
            } else {
                value
            }
        };
        assert_eq!(run(0), MAX_CONNECTION.min(sockets), "default");
        assert_eq!(run(5), bound(5), "as asked");
        assert_eq!(
            run(2_000_000),
            bound(SESSION_LIST_SIZE),
            "session list bound"
        );
        // SAFETY: as above.
        *unsafe { &mut *live.state().tables() }.connection_list_mut() = list;
    }

    /// Whether the reactor reads `sock`.
    fn reading(sock: swoole_rs_corebase::reactor::Socket<'_>) -> bool {
        sock.read(|s| !s.has_left_reactor() && s.registered_for(Events::READ))
    }

    fn set_tables_max(live: &LiveServer, max: u32) {
        // SAFETY: the fixture's tables, which no other thread reads.
        unsafe { live.state().tables_ref().set_max_connection_unchecked(max) };
    }

    /// The peer sees the server close its end, once the reactor has run the close it
    /// deferred: here, as it goes.
    fn assert_closed(live: LiveServer, client: &mut TcpStream) {
        drop(live);
        client
            .set_read_timeout(Some(core::time::Duration::from_secs(5)))
            .unwrap();
        let mut byte = [0];
        match client.read(&mut byte) {
            Ok(0) => {}
            Err(e) if e.kind() == ErrorKind::ConnectionReset => {}
            other => panic!("still open: {other:?}"),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/modules/ports/connection_handoff.rs"]
mod handoff_tests;
