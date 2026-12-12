//! Choosing a worker, sends from workers, and listen ports.
use crate::base_factory::SendData;
use crate::callbacks::CallbackKind;
use crate::port_config::{PortConfig, methods};
use crate::records::Lookup;
use crate::view::{Port, Server};
use crate::{DispatchMode, Mode};
use core::ffi::{CStr, c_char, c_int, c_long};
use core::sync::atomic::Ordering::{Acquire, Relaxed};
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::ServerEvent;
use swoole_rs_corebase::constants::SocketType;
use swoole_rs_corebase::log::LogLevel::{SW_LOG_ERROR, SW_LOG_TRACE, SW_LOG_WARNING};
use swoole_rs_corebase::utilities::swoole_hash;

/// `Server::DISPATCH_RESULT_*`.
pub(crate) const DISPATCH_DISCARD_PACKET: c_int = -1;
pub(crate) const DISPATCH_CLOSE_CONNECTION: c_int = -2;
const USERFUNC_FALLBACK: c_int = -3;

/// `SW_SOCK_SSL`, `SW_MAX_LISTEN_PORT`, `SW_SYSTEMD_FDS_START`.
const SOCK_SSL: c_int = swoole_rs_corebase::constants::SocketFlag::SW_SOCK_SSL.bits();
const MAX_LISTEN_PORT: usize = 60000;
const SYSTEMD_FDS_START: c_int = 3;

/// `Server::schedule_worker(fd, data)`: the user's dispatch function, else the dispatch
/// mode. `send` is the data the worker takes, if any. The worker's id.
/// # Errors
/// The dispatch function's negative result: `DISPATCH_RESULT_DISCARD_PACKET`,
/// `_CLOSE_CONNECTION`, or an invalid id.
pub fn schedule_worker(serv: Server<'_>, fd: c_int, send: Option<&SendData>) -> Result<u32, c_int> {
    let state = serv.state();
    let key = c_long::from(fd);
    let is_datagram = send.is_some_and(|send| send.info().kind == ServerEvent::RecvDgram.code());
    let dispatch_func = state.callbacks.slot(CallbackKind::DispatchFunc);
    if dispatch_func.is_set() {
        // A datagram's routing key may coincide with a live stream descriptor.
        let conn = if is_datagram {
            None
        } else {
            state.connection(key, Lookup::ByFd)
        };
        let id = state.callbacks.dispatch(serv, conn, send);
        // Packet controls do not suppress lifecycle notifications or worker lookups.
        let data =
            is_datagram || send.is_some_and(|s| s.info().kind == ServerEvent::RecvData.code());
        if id != Err(USERFUNC_FALLBACK)
            && (data || !matches!(id, Err(DISPATCH_DISCARD_PACKET | DISPATCH_CLOSE_CONNECTION)))
        {
            return id;
        }
    }
    let config = serv.config();
    let fd_key = fd.cast_unsigned();
    let workers = config.worker_num.get().max(1);
    let conn = || state.connection(key, Lookup::ByFd);
    let key = match config.dispatch_mode.get() {
        DispatchMode::ROUND => state.next_round(),
        DispatchMode::FD_MOD => fd_key,
        DispatchMode::IP_MOD => ip_key(state, fd, send),
        mode if is_datagram && mode != DispatchMode::IDLE_WORKER => fd_key,
        DispatchMode::UID_MOD => match conn().map_or(0, crate::Connection::uid) {
            0 => fd_key,
            uid => uid,
        },
        DispatchMode::CO_CONN_LB => {
            let Some(conn) = conn() else {
                return Ok(fd_key % workers);
            };
            if let Ok(worker) = u32::try_from(conn.worker_id()) {
                return Ok(worker);
            }
            let lowest = lowest(serv, Load::Coroutines);
            conn.set_worker_id(lowest.cast_signed());
            return Ok(lowest);
        }
        DispatchMode::CO_REQ_LB => return Ok(lowest(serv, Load::Coroutines)),
        DispatchMode::CONCURRENT_LB => return Ok(lowest(serv, Load::Concurrency)),
        // Deliver to an idle worker.
        _ => return Ok(idle_worker(serv)),
    };
    Ok(key % workers)
}

/// IPMOD uses the peer address of a stream or the sender in a datagram's header.
fn ip_key(state: &crate::ServerState, fd: c_int, send: Option<&SendData>) -> u32 {
    let addr = match send {
        Some(send) if send.info().kind == ServerEvent::RecvDgram.code() => send.datagram_sender(),
        _ => state
            .connection(c_long::from(fd), Lookup::ByFd)
            .map(crate::Connection::info),
    };
    let Some(addr) = addr else {
        return fd.cast_unsigned();
    };
    let bytes = match SocketType::from_raw(addr.kind) {
        Some(kind) if kind.is_inet4() => return u32::from_be(addr.addr.v4().sin_addr.s_addr),
        Some(kind) if kind.is_inet6() => &addr.addr.v6().sin6_addr.s6_addr[..],
        Some(kind) if kind.is_local() => addr.unix_peer_path(),
        _ => &[],
    };
    if bytes.is_empty() {
        fd.cast_unsigned()
    } else {
        swoole_hash(bytes, 0, c_char::MIN != 0).c_cast::<u32>()
    }
}

/// What [`lowest`] compares.
#[derive(Clone, Copy)]
enum Load {
    Coroutines,
    Concurrency,
}

/// `get_lowest_load_worker_id` and `get_lowest_concurrent_worker_id`: the first event
/// worker with the fewest.
fn lowest(serv: Server<'_>, load: Load) -> u32 {
    let workers = serv.config().worker_num.get();
    let of = |id: u32| {
        let worker = u16::try_from(id).ok().and_then(|id| serv.worker_record(id));
        worker.map_or(0, |worker| match load {
            Load::Coroutines => worker.coroutine_num(),
            Load::Concurrency => worker.concurrency_count() as usize,
        })
    };
    (0..workers.max(1)).min_by_key(|&id| of(id)).unwrap_or(0)
}

/// `get_idle_worker_id`: up to `worker_num + 1` round-robin tries for an idle worker,
/// else the last one tried, with the scheduler warning raised.
fn idle_worker(serv: Server<'_>) -> u32 {
    let workers = serv.config().worker_num.get().max(1);
    let mut key = 0;
    for _ in 0..=workers {
        key = serv.state().next_round() % workers;
        if is_idle(serv, key) {
            return key;
        }
    }
    serv.config().scheduler_warning.store(true, Relaxed);
    key
}

fn is_idle(serv: Server<'_>, id: u32) -> bool {
    let worker = u16::try_from(id).ok().and_then(|id| serv.worker_record(id));
    worker.is_some_and(swoole_rs_corebase::process::worker_record::Worker::is_idle)
}

/// `Server::get_idle_worker_num` (event workers) and `get_idle_task_worker_num`.
#[must_use]
pub(crate) fn idle_workers(serv: Server<'_>, task: bool) -> u32 {
    let config = serv.config();
    let workers = config.worker_num.get();
    let range = if task {
        workers..workers.saturating_add(config.task_worker_num.get())
    } else {
        0..workers
    };
    let idle = range.filter(|&id| is_idle(serv, id)).count();
    u32::try_from(idle).unwrap_or(u32::MAX)
}

/// `Server::get_tasking_num`: an acquire snapshot, without changing the counter.
#[must_use]
pub(crate) fn tasking(serv: Server<'_>) -> u32 {
    serv.counters().tasking_num.load(Acquire)
}

/// `Server::feedback(session_id, event)`: a connection event from a worker to the master,
/// through a reactor thread in process mode, else sent here.
#[must_use]
pub fn feedback(serv: Server<'_>, session_id: c_long, event: ServerEvent) -> bool {
    use swoole_rs_error::ErrorCode as E;
    let Some(conn) = serv.verified(session_id) else {
        swoole_rs_corebase::log::set_last_error(E::SW_ERROR_SESSION_NOT_EXIST as c_int);
        return false;
    };
    let guard = conn.hold_slot();
    if !conn.current_session(session_id) || (conn.ssl() && !conn.ssl_ready()) {
        swoole_rs_corebase::log::set_last_error(E::SW_ERROR_SESSION_NOT_EXIST as c_int);
        return false;
    }
    if conn.close_requested() {
        swoole_rs_corebase::log::set_last_error(E::SW_ERROR_SESSION_CLOSING as c_int);
        return false;
    }
    let info = swoole_rs_corebase::DataHead {
        fd: session_id,
        reactor_id: conn.reactor_id().into(),
        kind: event.code(),
        ..Default::default()
    };
    drop(guard);
    if serv.config().mode_ == Mode::Process {
        return crate::hybrid::hybrid().to_reactor_thread(serv, &info) > Some(0);
    }
    crate::send::send_event_to_connection(serv, &info, &[])
}

/// `Server::sendwait(session_id, data, length)`: a blocking send of all of `data` to
/// the session's socket.
#[must_use]
pub fn sendwait(serv: Server<'_>, session_id: c_long, data: &[u8]) -> bool {
    let Some(conn) = serv.state().connection(session_id, Lookup::VerifiedTls) else {
        let length = data.len();
        let m =
            format_args!("send {length} byte failed, because session#{session_id} is not exists");
        swoole_rs_corebase::log::error_log(
            SW_LOG_TRACE,
            swoole_rs_error::ErrorCode::SW_ERROR_SESSION_NOT_EXIST as c_int,
            c"Server::sendwait",
            m,
        );
        return false;
    };
    let Some(socket) = conn.socket() else {
        return false;
    };
    // A synchronous write cannot overtake queued asynchronous output.
    if !socket.read(swoole_rs_corebase::reactor::SocketFields::output_drained) {
        let error = swoole_rs_error::ErrorCode::SW_ERROR_OPERATION_NOT_SUPPORT;
        // The caller needs the code even before the logging hooks are installed.
        swoole_rs_corebase::log::set_last_error(error as c_int);
        log_error(
            swoole_rs_corebase::log::LogLevel::SW_LOG_NOTICE,
            error,
            c"Server::sendwait",
            format_args!(
                "sendwait() cannot bypass queued output, session#{session_id}; use send()"
            ),
        );
        return false;
    }
    swoole_rs_corebase::tls::upstream::send_sync(*socket, data, 0) == Some(data.len())
}

const IPC_BUFFER_SIZE: usize = swoole_rs_corebase::constants::SW_IPC_BUFFER_SIZE;
/// `sizeof(SendfileTask)`: its `off_t offset` and `size_t length`, then the name.
const SENDFILE_TASK_SIZE: usize = 16;

/// `Server::sendfile`'s buffer, aligned for the `SendfileTask` it starts with.
#[repr(align(8))]
struct SendfileBuffer([u8; IPC_BUFFER_SIZE]);

fn log_error(
    level: swoole_rs_corebase::log::LogLevel,
    code: swoole_rs_error::ErrorCode,
    origin: &CStr,
    m: core::fmt::Arguments<'_>,
) {
    swoole_rs_corebase::log::error_log(level, code as c_int, origin, m);
}

fn sendfile_error(
    level: swoole_rs_corebase::log::LogLevel,
    code: swoole_rs_error::ErrorCode,
    m: core::fmt::Arguments<'_>,
) {
    log_error(level, code, c"Server::sendfile", m);
}

/// `Server::sendfile(session_id, file, l_file, offset, length)`, `l_file` being the
/// name's length narrowed to `uint32_t`, as upstream's callers do: checks the session
/// and the file, then hands the `SendfileTask` to the factory. The task copies the name
/// up to its first NUL (`swoole_strlcpy`).
#[expect(
    clippy::must_use_candidate,
    reason = "callers ignore the result where upstream's do"
)]
pub fn sendfile(
    serv: Server<'_>,
    session_id: c_long,
    file: &[u8],
    offset: libc::off_t,
    length: usize,
) -> bool {
    sendfile_with_cleanup(serv, session_id, file, offset, length, &mut false)
}

/// Move cleanup into the event once native validation succeeds. A caller that still
/// owns cleanup on return decides whether to unlink or leave the descriptor reusable.
#[must_use]
pub fn sendfile_with_cleanup(
    serv: Server<'_>,
    session_id: c_long,
    file: &[u8],
    offset: libc::off_t,
    length: usize,
    delete_file: &mut bool,
) -> bool {
    use swoole_rs_error::ErrorCode as E;
    if session_id <= 0 {
        let m = format_args!("invalid fd[{session_id}]");
        sendfile_error(SW_LOG_WARNING, E::SW_ERROR_SESSION_INVALID_ID, m);
        return false;
    }
    let master = swoole_rs_corebase::process::worker_record::WorkerType::Master;
    if swoole_rs_corebase::process::methods::worker_type() == Some(master) {
        let m = format_args!("can't send data to the connections in master process");
        sendfile_error(SW_LOG_ERROR, E::SW_ERROR_SERVER_SEND_IN_MASTER, m);
        return false;
    }
    let l_file = file.len().c_cast::<u32>();
    let name = file.split(|&byte| byte == 0).next().unwrap_or_default();
    let max = IPC_BUFFER_SIZE - SENDFILE_TASK_SIZE - 1;
    if l_file as usize > max {
        // `%.8s`: at most 8 bytes of the name.
        let head = String::from_utf8_lossy(name.get(..8).unwrap_or(name));
        let m = format_args!(
            "sendfile name[{head}...] length {l_file} is exceed the max name len {max}"
        );
        sendfile_error(SW_LOG_WARNING, E::SW_ERROR_NAME_TOO_LONG, m);
        return false;
    }
    let mut buffer = SendfileBuffer([0; IPC_BUFFER_SIZE]);
    let (task, field) = buffer.0.split_at_mut(SENDFILE_TASK_SIZE);
    let (head, tail) = task.split_at_mut(8);
    head.copy_from_slice(&offset.to_ne_bytes());
    tail.copy_from_slice(&length.to_ne_bytes());
    // `swoole_strlcpy(req->filename, file, ...)`: the name, cut to leave room for its
    // NUL, which the zeroed buffer already holds. One copy: a loop over the bytes costs
    // the static handler about 800 instructions a file.
    let (copied, _) = name.split_at(name.len().min(field.len() - 1));
    let (target, _) = field.split_at_mut(copied.len());
    target.copy_from_slice(copied);
    let path = CStr::from_bytes_until_nul(field).unwrap_or_default();
    let Some(st) = swoole_rs_corebase::sys::stat(path) else {
        let m = format_args!("stat({}) failed", path.to_string_lossy());
        sendfile_error(SW_LOG_WARNING, E::SW_ERROR_SYSTEM_CALL_FAIL, m);
        return false;
    };
    if st.st_mode & libc::S_IFMT != libc::S_IFREG {
        let path = path.to_string_lossy();
        let m = format_args!("the path[{path}] given is not a regular file");
        sendfile_error(SW_LOG_WARNING, E::SW_ERROR_SERVER_IS_NOT_REGULAR_FILE, m);
        return false;
    }
    if offset < 0 || st.st_size <= offset {
        let m = format_args!("file[offset={offset}] is empty");
        sendfile_error(SW_LOG_WARNING, E::SW_ERROR_SYSTEM_CALL_FAIL, m);
        return false;
    }
    if length > (st.st_size - offset).c_cast::<usize>() {
        let m = format_args!("sendfile length[{length}] exceeds the file size");
        sendfile_error(SW_LOG_WARNING, E::SW_ERROR_INVALID_PARAMS, m);
        return false;
    }
    let info = swoole_rs_corebase::DataHead {
        fd: session_id,
        kind: ServerEvent::SendFile.code(),
        ext_flags: if std::mem::take(delete_file) {
            crate::send::SENDFILE_DELETE
        } else {
            0
        },
        ..Default::default()
    };
    // The task, the name and its NUL: within the buffer, as `max` keeps the name.
    let len = SENDFILE_TASK_SIZE + l_file as usize + 1;
    let mut send = SendData::new(info, buffer.0.get(..len).unwrap_or(&buffer.0));
    crate::hybrid::hybrid().factory_finish(serv, &mut send)
}

/// `SW_HOST_MAXSIZE`: `sizeof(sockaddr_un::sun_path)`.
fn host_maxsize() -> usize {
    // `sun_path` is the struct's last field, with no padding after its bytes.
    size_of::<libc::sockaddr_un>() - core::mem::offset_of!(libc::sockaddr_un, sun_path)
}

/// `Server::add_port(type, host, port)`: validates, creates the listen socket, and
/// keeps the port; `None` with the error logged or set.
#[must_use]
pub fn add_port<'a>(
    serv: Server<'a>,
    socket_type: c_int,
    host: &CStr,
    number: c_int,
) -> Option<Port<'a>> {
    use swoole_rs_error::ErrorCode as E;
    let fail = |code, m: core::fmt::Arguments<'_>| {
        log_error(SW_LOG_ERROR, code, c"Server::add_port", m);
        None
    };
    if !serv.state().config_ref().factory_.get().is_null() {
        let m = format_args!("must add port before server is created");
        return fail(E::SW_ERROR_WRONG_OPERATION, m);
    }
    if serv.ports().len() >= MAX_LISTEN_PORT {
        let m = format_args!("up to 60000 listening ports are allowed");
        return fail(E::SW_ERROR_SERVER_TOO_MANY_LISTEN_PORT, m);
    }
    let local = SocketType::from_raw(socket_type).is_some_and(SocketType::is_local);
    if !local && !(0..=65535).contains(&number) {
        let m = format_args!("invalid port [{number}]");
        return fail(E::SW_ERROR_SERVER_INVALID_LISTEN_PORT, m);
    }
    if host.count_bytes() + 1 > host_maxsize() {
        let host = host.to_string_lossy();
        let limit = host_maxsize() - 1;
        let m = format_args!("address '{host}' exceeds the limit of {limit} characters");
        return fail(E::SW_ERROR_NAME_TOO_LONG, m);
    }
    let mut port = PortConfig::new_port(serv.raw());
    port.r#type = socket_type;
    port.port.set(number);
    if !port.host.set(host.to_bytes()) {
        // `throw std::bad_alloc()`, which nothing catches.
        swoole_rs_corebase::fatal("out of memory storing a port's host");
    }
    if socket_type & SOCK_SSL != 0 {
        port.r#type = socket_type & !SOCK_SSL;
        port.ssl = true;
        crate::port_tls::ssl_context_init(&mut port);
    }
    if !(methods().create_socket)(&port, serv.config().enable_reuse_port.get()) {
        let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        swoole_rs_corebase::log::set_last_error(errno);
        port.delete();
        return None;
    }
    Some(keep_port(serv, port))
}

/// `Server::check_port_type(port)` then `ports.push_back(port)`: the server keeps the port.
/// The port is the server's last of its type, which is how upstream's
/// `udp_socket_ipv4`, `udp_socket_ipv6` and `dgram_socket` name their listeners
/// ([`Server::dgram_socket`] finds them).
fn keep_port(serv: Server<'_>, port: Box<PortConfig>) -> Port<'_> {
    let config = serv.config();
    if SocketType::from_raw(port.r#type).is_some_and(SocketType::is_dgram) {
        let fd = port.listening_socket().map_or(-1, |socket| socket.fd());
        let size = port.socket_buffer_size.get().cast_unsigned();
        _ = swoole_rs_corebase::reactor::set_socket_buffer_size(fd, true, true, size);
        config.have_dgram_sock.set(true);
        let ports = config.dgram_port_num.get();
        config.dgram_port_num.set(ports.wrapping_add(1));
    } else {
        config.have_stream_sock.set(true);
    }
    serv.state().ports.push(port)
}

/// `Server::add_systemd_socket()`: imports the sockets systemd passed; the number
/// imported.
#[must_use]
pub fn add_systemd_socket(serv: Server<'_>) -> u32 {
    let start = || {
        std::env::var_os("LISTEN_FDS_START").map_or(Some(SYSTEMD_FDS_START), |value| {
            swoole_rs_corebase::parse_env_int(value.as_encoded_bytes())
        })
    };
    import_sockets(serv, swoole_rs_corebase::get_systemd_listen_fds(), start)
}

fn import_sockets(
    serv: Server<'_>,
    count: Option<c_int>,
    start: impl FnOnce() -> Option<c_int>,
) -> u32 {
    let Some(count) = count.filter(|&count| count > 0) else {
        return 0;
    };
    let Some(start) = start().filter(|&fd| fd >= 0 && fd <= c_int::MAX - (count - 1)) else {
        swoole_rs_corebase::log::warning(
            c"Server::add_systemd_socket",
            format_args!("invalid LISTEN_FDS_START"),
        );
        return 0;
    };
    let mut imported = 0;
    for fd in start..=start + (count - 1) {
        let mut port = PortConfig::new_port(serv.raw());
        if !(methods().import)(&mut port, fd) {
            port.delete();
            continue;
        }
        // The record `import` made: O_NONBLOCK and O_CLOEXEC.
        if let Some(socket) = port.listening_socket() {
            socket.edit(|socket| socket.set_fd_option_or_warn(1, 1));
        }
        keep_port(serv, port);
        imported += 1;
    }
    imported
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::Ordering::SeqCst;

    use crate::fixture::LiveServer;
    use swoole_rs_corebase::process::worker_record::{WorkerRecord, WorkerStatus};

    const SOCK_UDP: c_int = SocketType::SW_SOCK_UDP.raw();
    const SOCK_UNIX_STREAM: c_int = SocketType::SW_SOCK_UNIX_STREAM.raw();

    #[test]
    fn unix_peer_path_observes_length_and_abstract_names() {
        let mut addr = swoole_rs_corebase::net_types::SocketAddress::default();
        addr.addr.edit_unix(|un| {
            un.sun_path[..6].copy_from_slice(&[0, 97, 0, 98, 99, 100]);
        });
        addr.len = (core::mem::offset_of!(libc::sockaddr_un, sun_path) + 4)
            .try_into()
            .unwrap();
        assert_eq!(addr.unix_peer_path(), b"\0a\0b");
        addr.addr.edit_unix(|un| un.sun_path[0] = 120);
        assert_eq!(addr.unix_peer_path(), b"xa");
        addr.len = 0;
        assert_eq!(addr.unix_peer_path(), b"");
    }

    /// The live server with `n` event workers in `dispatch` mode: their records, and
    /// the server.
    struct Workers {
        live: LiveServer,
        records: Vec<WorkerRecord>,
    }

    impl Workers {
        fn new(n: u32, dispatch: DispatchMode) -> Self {
            let mut live = LiveServer::new();
            let mut records: Vec<WorkerRecord> = (0..n).map(|_| *WorkerRecord::boxed()).collect();
            let config = live.config_mut();
            config.worker_num.set(n);
            config.dispatch_mode.set(dispatch);
            live.tables_mut().workers =
                unsafe { crate::records::tests::naming_at(records.as_mut_ptr(), records.len()) };
            Self { live, records }
        }

        fn serv(&self) -> Server<'_> {
            self.live.server()
        }

        fn schedule(&self, fd: c_int) -> c_int {
            schedule_worker(self.serv(), fd, None).map_or_else(|code| code, u32::cast_signed)
        }

        fn set(&self, ids: &[u16], status: WorkerStatus) {
            for &id in ids {
                self.serv().worker_record(id).unwrap().set_status(status);
            }
        }

        fn warned(&self) -> bool {
            self.serv().config().scheduler_warning.swap(false, Relaxed)
        }
    }

    impl Drop for Workers {
        fn drop(&mut self) {
            // The records drop after the server forgets them.
            self.live.tables_mut().workers = crate::table::Table::empty();
        }
    }

    /// A connection on `fd` with `uid` and pinned `worker`.
    fn connect(w: &Workers, fd: c_int, uid: u32, worker: c_int) {
        let conn = w.live.state().tables_ref().connection_at(fd).unwrap();
        conn.set_fd(fd);
        conn.set_uid(uid);
        conn.set_worker_id(worker);
    }

    /// Past the connection table: no connection.
    const UNLISTED: c_int = 5000;

    #[test]
    fn schedule_by_mode() {
        assert_eq!(
            Workers::new(4, DispatchMode::FD_MOD).schedule(10),
            2,
            "fd mod"
        );
        let round = Workers::new(4, DispatchMode::ROUND);
        assert_eq!(
            [round.schedule(10), round.schedule(10)],
            [0, 1],
            "round robin"
        );
        let uid = Workers::new(4, DispatchMode::UID_MOD);
        assert_eq!(uid.schedule(10), 2, "no uid: fd");
        assert_eq!(uid.schedule(UNLISTED), 0, "no connection: fd");
        connect(&uid, 10, 5, -1);
        assert_eq!(uid.schedule(10), 1, "uid");

        let co = Workers::new(4, DispatchMode::CO_CONN_LB);
        assert_eq!(co.schedule(UNLISTED), 0, "no connection: fd");
        co.records[0].coroutine_num.set(5);
        connect(&co, 10, 0, -1);
        assert_eq!(co.schedule(10), 1, "pinned to the lowest load");
        let conn = co.live.state().tables_ref().connection_at(10).unwrap();
        assert_eq!(conn.worker_id(), 1, "and stays there");
        co.records[1].coroutine_num.set(9);
        assert_eq!(co.schedule(10), 1, "pinned");

        let mut req = Workers::new(4, DispatchMode::CO_REQ_LB);
        for (record, load) in req.records.iter_mut().zip([5, 3, 3, 9]) {
            record.coroutine_num.set(load);
        }
        assert_eq!(req.schedule(10), 1, "the first lowest load");
        let concurrent = Workers::new(3, DispatchMode::CONCURRENT_LB);
        concurrent.records[0].concurrency.store(2, Relaxed);
        assert_eq!(concurrent.schedule(10), 1, "the lowest concurrency");

        let unknown = Workers::new(3, DispatchMode(255));
        assert_eq!(unknown.serv().config().dispatch_mode.get().0, 255);
        unknown.set(&[1], WorkerStatus::Idle);
        assert_eq!(
            unknown.schedule(10),
            1,
            "unknown codes use idle-worker dispatch"
        );

        let idle = Workers::new(3, DispatchMode::IDLE_WORKER);
        idle.set(&[1], WorkerStatus::Idle);
        assert_eq!(idle.schedule(10), 1, "the first idle worker round robin");
        assert!(!idle.warned());
        idle.set(&[1], WorkerStatus::Busy);
        assert_eq!(idle.schedule(10), 2, "the last of worker_num + 1 tries");
        assert!(idle.warned(), "none idle: the scheduler warns");
        assert_eq!(idle.live.state().next_round(), 6, "four tries after two");
    }

    #[test]
    fn a_dispatch_function_comes_first_unless_it_falls_back() {
        let w = Workers::new(4, DispatchMode::FD_MOD);
        let callbacks = &w.live.state().callbacks;
        callbacks.set(crate::callbacks::Callback::DispatchFunc(|_, _, _| Ok(6)));
        assert_eq!(w.schedule(10), 6, "user function");
        callbacks.set(crate::callbacks::Callback::DispatchFunc(|_, _, _| {
            Err(USERFUNC_FALLBACK)
        }));
        assert_eq!(w.schedule(10), 2, "user function falls back");
        callbacks.set(crate::callbacks::Callback::DispatchFunc(|_, _, _| Err(-2)));
        assert_eq!(w.schedule(10), 2, "routing-only requests still resolve");
        let route = |event: ServerEvent| {
            let packet = SendData::empty(swoole_rs_corebase::DataHead {
                kind: event.code(),
                ..Default::default()
            });
            schedule_worker(w.serv(), 10, Some(&packet))
        };
        assert_eq!(route(ServerEvent::Connect), Ok(2));
        assert_eq!(route(ServerEvent::Close), Ok(2));
        assert_eq!(route(ServerEvent::RecvData), Err(-2));
        assert_eq!(route(ServerEvent::RecvDgram), Err(-2));
    }

    #[test]
    fn datagram_fallback_preserves_stream_uid_routing() {
        let w = Workers::new(4, DispatchMode::UID_MOD);
        connect(&w, 10, 9, -1);
        let packet = SendData::empty(swoole_rs_corebase::DataHead {
            kind: ServerEvent::RecvDgram.code(),
            ..Default::default()
        });
        assert_eq!(schedule_worker(w.serv(), 10, Some(&packet)), Ok(2));
        assert_eq!(w.schedule(10), 1, "stream still uses uid 9");
    }

    #[test]
    fn a_datagram_hashes_its_sender() {
        let w = Workers::new(4, DispatchMode::IP_MOD);
        w.live
            .state()
            .callbacks
            .set(crate::callbacks::Callback::DispatchFunc(|_, conn, _| {
                assert!(conn.is_none(), "a datagram has no stream session");
                Err(USERFUNC_FALLBACK)
            }));
        let mut packet = crate::reactor_entry::DgramPacket::default();
        packet.socket_addr.kind = 2;
        packet.socket_addr.addr.inet_v4.sin_addr.s_addr = 0x0a00_0001_u32.to_be();
        // The event's length covers the packet's head, which names its sender.
        let head = packet.to_bytes();
        let info = swoole_rs_corebase::DataHead {
            kind: ServerEvent::RecvDgram.code(),
            ..Default::default()
        };
        let send = SendData::new(info, &head);
        assert_eq!(ip_key(w.live.state(), 10, Some(&send)), 0x0a00_0001);
        assert_eq!(
            schedule_worker(w.serv(), 10, Some(&send)),
            Ok(1),
            "10.0.0.1 mod 4"
        );
    }

    #[test]
    fn worker_side_sends() {
        use crate::hybrid::tests::{Call, calls};
        let live = LiveServer::new();
        let conn = live.state().tables_ref().connection_at(10).unwrap();
        conn.set_session_id(7);
        conn.set_reactor_id(1);
        conn.active()
            .store(true, std::sync::atomic::Ordering::Release);
        let session = live.server().session(7).unwrap();
        session.set_id(7);
        session.set_fd(10);
        calls();
        assert!(
            feedback(live.server(), 7, ServerEvent::Connect),
            "process mode goes through the reactor thread"
        );
        assert_eq!(calls(), [Call::ToReactorThread(7, 1, 5)]);
        assert!(!sendwait(live.server(), 3, b"data"), "missing session");
    }

    #[test]
    fn idle_and_tasking_counts() {
        let w = Workers::new(3, DispatchMode::FD_MOD);
        w.set(&[0, 2], WorkerStatus::Idle);
        assert_eq!(idle_workers(w.serv(), false), 2, "idle event workers");
        assert_eq!(idle_workers(w.serv(), true), 0, "no task workers");
        let tasking = &w.live.counters().tasking_num;
        tasking.store(3, SeqCst);
        assert_eq!(super::tasking(w.serv()), 3);
        tasking.store(u32::MAX, SeqCst);
        assert_eq!(super::tasking(w.serv()), u32::MAX, "raw counter snapshot");
        assert_eq!(tasking.load(SeqCst), u32::MAX, "query preserves updates");
    }

    #[test]
    fn sendfile_checks() {
        use crate::hybrid::tests::{Call, calls};
        let live = LiveServer::new();
        let serv = live.server();
        calls();
        assert!(!sendfile(serv, 0, b"Cargo.toml", 0, 1), "invalid session");
        let long = vec![b'a'; IPC_BUFFER_SIZE - SENDFILE_TASK_SIZE];
        assert!(!sendfile(serv, 1, &long, 0, 1), "name too long");
        assert!(!sendfile(serv, 1, b"no-such-file", 0, 1), "missing");
        assert!(!sendfile(serv, 1, b"src", 0, 1), "directory");
        assert!(
            !sendfile(serv, 1, b"Cargo.toml", 1 << 40, 1),
            "offset past the end"
        );
        assert!(!sendfile(serv, 1, b"Cargo.toml", -1, 1), "negative offset");
        let size = std::fs::metadata("Cargo.toml")
            .unwrap()
            .len()
            .c_cast::<i64>();
        assert!(
            !sendfile(serv, 1, b"Cargo.toml", size - 1, 2),
            "length extends past EOF"
        );
        assert_eq!(calls(), [], "none reached the factory");
        let given = b"Cargo.toml\0junk";
        assert!(sendfile(serv, 12, given, 3, 99), "regular file");
        // The head, `l_file` (the whole given length) and the NUL.
        let len = 16 + 15 + 1;
        assert_eq!(
            calls(),
            [Call::Finish(
                12,
                ServerEvent::SendFile.code(),
                len,
                3,
                99,
                *b"Cargo.to"
            )],
            "the task: its offset and length, then the name up to its NUL"
        );
    }

    /// Port methods whose `create_socket` fails for port 1, and whose `import` takes
    /// fd 3 as TCP, fd 4 as UDP and refuses the rest, keeping the fd as the port.
    fn fake_port_methods() {
        crate::port_config::set_methods(crate::port_config::PortMethods {
            import: |config, fd| {
                config.r#type = if fd == 4 { SOCK_UDP } else { 1 };
                config.port.set(fd);
                fd < 5
            },
            close: |_| unreachable!(),
            listen: |_| unreachable!(),
            create_socket: |config, _| config.port.get() != 1,
            close_socket: |_| unreachable!(),
            get_protocols: |_| unreachable!(),
            init_protocol: |_| unreachable!(),
            destroy_http_request: |_| unreachable!(),
        });
    }

    #[test]
    fn add_port_checks_then_keeps_the_port() {
        fake_port_methods();
        let live = LiveServer::new();
        let serv = live.server();
        let before = serv.ports().len();
        assert!(add_port(serv, 1, c"127.0.0.1", 70000).is_none(), "bad port");
        let long = std::ffi::CString::new(vec![b'a'; host_maxsize()]).unwrap();
        assert!(
            add_port(serv, SOCK_UNIX_STREAM, &long, 70000).is_none(),
            "unix sockets skip the port check, then the path is too long"
        );
        assert!(add_port(serv, 1, c"127.0.0.1", 1).is_none(), "no socket");
        assert_eq!(serv.ports().len(), before, "none kept");
        assert!(!serv.config().have_dgram_sock.get());

        let port = add_port(serv, SOCK_UDP | SOCK_SSL, c"127.0.0.1", 9501).unwrap();
        assert_eq!(
            serv.port_by_address(SOCK_UDP | SOCK_SSL, b"127.0.0.1", 9501)
                .map(Port::raw),
            Some(port.raw())
        );
        assert!(serv.port_by_address(SOCK_UDP, b"127.0.0.1", 9501).is_none());
        let config = port.config();
        assert_eq!(
            (config.r#type, config.ssl, config.port.get()),
            (SOCK_UDP, true, 9501)
        );
        assert_eq!(serv.ports().len(), before + 1, "kept");
        assert_eq!(serv.ports().get(before).unwrap().raw(), port.raw());
        assert!(serv.config().have_dgram_sock.get());
        assert_eq!(serv.config().dgram_port_num.get(), 1);
        assert!(add_port(serv, 1, c"::", 9502).is_some(), "a stream port");
        assert!(serv.config().have_stream_sock.get());

        let config = serv.config();
        config.factory_.set(core::ptr::NonNull::dangling().as_ptr());
        assert!(add_port(serv, 1, c"::", 9503).is_none(), "created");
        config.factory_.set(core::ptr::null_mut());
    }

    #[test]
    fn systemd_sockets_import_from_listen_fds_start() {
        fake_port_methods();
        let live = LiveServer::new();
        let serv = live.server();
        let before = serv.ports().len();
        for count in [None, Some(0)] {
            assert_eq!(import_sockets(serv, count, || unreachable!()), 0);
        }
        for start in [None, Some(-1), Some(c_int::MAX - 1)] {
            assert_eq!(
                import_sockets(serv, Some(3), || start),
                0,
                "invalid or overflowing descriptor range"
            );
        }
        assert_eq!(serv.ports().len(), before);
        assert_eq!(
            import_sockets(serv, Some(3), || Some(SYSTEMD_FDS_START)),
            2,
            "from fd 3; 5 refused"
        );
        let kept: Vec<_> = serv
            .ports()
            .iter()
            .skip(before)
            .map(|port| (port.config().port.get(), port.config().r#type))
            .collect();
        assert_eq!(kept, [(3, 1), (4, SOCK_UDP)]);
        assert!(serv.config().have_stream_sock.get() && serv.config().have_dgram_sock.get());
    }
}
