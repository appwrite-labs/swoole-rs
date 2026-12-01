//! `Server::send` and `Server::send_to_connection`: the master's (or a base-mode
//! worker's) delivery of a send, a close or a receive pause/resume to a connection it
//! owns, over the connection, its socket and its output buffer.
use crate::base_factory::{SendData, allocated};
use crate::callbacks::CallbackKind::{BufferEmpty, BufferFull};
use crate::reactor_handle::Reactor;
use crate::records::Lookup;
use crate::view::Server;
use crate::{Connection, Mode, ServerState};
use core::ffi::{CStr, c_int};
use std::io::IoSlice;
use swoole_rs_corebase::ServerEvent;
use swoole_rs_corebase::buffer::Budget;
use swoole_rs_corebase::constants::SW_SEND_BUFFER_SIZE;
use swoole_rs_corebase::log::LogLevel::{
    SW_LOG_NOTICE as LOG_NOTICE, SW_LOG_TRACE as LOG_TRACE, SW_LOG_WARNING as LOG_WARNING,
};
use swoole_rs_corebase::reactor::{
    Drain, Interest, Socket, SocketFileRequest, count_write, steady_ms,
};
use swoole_rs_corebase::reactor::{Events, SocketFields, SocketIo};
use swoole_rs_corebase::{CCast, DataHead, log, microtime};
use swoole_rs_error::ErrorCode as E;

fn error(level: swoole_rs_corebase::log::LogLevel, code: E, message: core::fmt::Arguments<'_>) {
    log::error_log(level, code as c_int, c"Server::send_to_connection", message);
}

/// `Server::has_kernel_nobufs_error(session_id)`: whether a send to the session's
/// socket, or the sending worker's pipe when forwarded, hit `ENOBUFS` since the
/// last call (which clears it). Only the sending thread's socket records may be
/// read: another worker can close the destination while a send is in flight.
#[must_use]
pub fn has_kernel_nobufs_error(serv: Server<'_>, session_id: core::ffi::c_long) -> bool {
    let state = serv.state();
    let Some(session) = state.session(session_id) else {
        return false;
    };
    let fd = session.fd();
    if fd == 0 || session.id() != session_id {
        return false;
    }
    let owner = session.reactor_bits() & 0xff;
    let config = state.config_ref();
    if config.mode_ != Mode::Process {
        if owner == swoole_rs_corebase::process::methods::swoole_get_worker_id() {
            return state
                .connection(core::ffi::c_long::from(fd), Lookup::ByFd)
                .filter(|conn| conn.is_active() && conn.session_id() == session_id)
                .and_then(crate::Connection::socket)
                .is_some_and(|socket| socket.take_kernel_nobufs());
        }
        return crate::objects::in_worker_bus(
            state,
            config,
            serv.worker_pipe(u16::try_from(owner).unwrap_or(u16::MAX), true),
            |pipe| pipe.take_kernel_nobufs(),
        )
        .unwrap_or(false);
    }
    // Process workers send through their own reactor pipe, never the client's socket.
    let pipes = i64::from(state.tables_ref().reactor_pipe_num.get());
    let Some(index) = session_id.checked_rem(pipes) else {
        return false;
    };
    let id = i64::from(owner) + index * i64::from(config.reactor_num.get());
    let id = u16::try_from(id).unwrap_or(u16::MAX);
    serv.worker_pipe(id, false)
        .is_some_and(|pipe| pipe.take_kernel_nobufs())
}

/// `Server::send(session_id, data, length)`: through the factory, then the server's,
/// port's and worker's counts. A base or thread mode worker that owns the session
/// sends it here, as `BaseFactory::finish` would. The length narrows to `uint32_t`,
/// as the C++ callers' `ZSTR_LEN` did.
#[must_use]
pub fn send(serv: Server<'_>, session_id: core::ffi::c_long, data: &[u8]) -> bool {
    send_resolved(serv, session_id, data).0
}

/// A coroutine send and its ENOBUFS flag. A completed direct write already owns
/// the connection; consume its flag before another lookup would find it again.
/// An output-yield refusal leaves the flag for the caller's retry.
#[must_use]
pub fn send_with_nobufs(
    serv: Server<'_>,
    session_id: core::ffi::c_long,
    data: &[u8],
) -> (bool, bool) {
    let (sent, direct) = send_resolved(serv, session_id, data);
    let nobufs = (sent || log::last_error() != E::SW_ERROR_OUTPUT_SEND_YIELD as c_int)
        && direct.map_or_else(
            || has_kernel_nobufs_error(serv, session_id),
            |conn| {
                conn.socket()
                    .is_some_and(|socket| socket.take_kernel_nobufs())
            },
        );
    (sent, nobufs)
}

// Keep the direct result in the caller: its socket check needs the connection
// already resolved here, without a call boundary and tuple return on every send.
#[inline(always)]
fn send_resolved<'a>(
    serv: Server<'a>,
    session_id: core::ffi::c_long,
    data: &[u8],
) -> (bool, Option<Connection<'a>>) {
    let len = data.len().c_cast::<u32>();
    let info = || DataHead {
        fd: session_id,
        kind: ServerEvent::SendData.code(),
        len,
        ..DataHead::default()
    };
    let data = data.get(..len as usize).unwrap_or(data);
    let state = serv.state();
    let here = serv.config().mode_ != Mode::Process && sends_here(state, session_id);
    let sent = if here {
        let first = send_now(state, session_id, data);
        if let Some((sent, conn)) = first
            && usize::try_from(sent) == Ok(data.len())
        {
            // The session's own slot, which its lookup by id would find again.
            let port = state.port_by_server_fd(conn.server_fd());
            crate::shared::count_sent(state, port.and_then(|port| port.config().counters()), len);
            return (true, Some(conn));
        }
        to_connection(serv, &info(), data, first.map(|(sent, _)| sent), send_file)
    } else {
        let mut send = SendData::new(info(), data);
        crate::hybrid::hybrid().factory_finish(serv, &mut send)
    };
    if sent {
        crate::shared::count_send(state, session_id, len);
    }
    (sent, None)
}

/// Whether `BaseFactory::finish` would send to `session_id` from this worker: it owns
/// the session, or there is none.
fn sends_here(state: &ServerState, session_id: core::ffi::c_long) -> bool {
    let worker = swoole_rs_corebase::process::methods::swoole_get_worker_id();
    !allocated(state)
        || state
            .session(session_id)
            .is_none_or(|session| session.reactor_bits() & 0xff == worker)
}

/// [`send`] of `head` then `body` as one `writev(2)`, so a large body is not copied
/// behind its head. `None`, with nothing sent, unless this worker writes straight to the
/// session's socket ([`write_now`]): the caller joins the two for [`send`]. What the
/// socket does not take is queued, as [`send`] queues it.
#[must_use]
pub fn send_parts(
    serv: Server<'_>,
    session_id: core::ffi::c_long,
    head: &[u8],
    body: &[u8],
) -> Option<bool> {
    let state = serv.state();
    if serv.config().mode_ == Mode::Process || !sends_here(state, session_id) {
        return None;
    }
    let parts = [IoSlice::new(head), IoSlice::new(body)];
    let write = |io: SocketIo| io.writev(&parts);
    // A failed write sent nothing: all of it is queued, where the reactor meets the error.
    let (conn, sent) = write_now(state, session_id, write)?;
    let sent = sent.unwrap_or(0);
    let total = head.len() + body.len();
    let done = if sent == total {
        conn.set_last_send_time(microtime());
        true
    } else {
        let head_left = head.get(sent..).unwrap_or_default();
        let body_left = body.get(sent.saturating_sub(head.len())..);
        [head_left, body_left.unwrap_or_default()]
            .into_iter()
            .filter(|left| !left.is_empty())
            .all(|left| {
                let info = DataHead {
                    fd: session_id,
                    kind: ServerEvent::SendData.code(),
                    len: left.len().c_cast::<u32>(),
                    ..DataHead::default()
                };
                to_connection(serv, &info, left, Some(0), send_file)
            })
    };
    if done {
        crate::shared::count_send(state, session_id, total.c_cast::<u32>());
    }
    Some(done)
}

/// A direct plaintext write on this worker's session. Read the descriptor and retry
/// policy together with the direct-send checks, then release the borrow before I/O.
#[inline(always)]
fn write_now(
    state: &ServerState,
    session_id: core::ffi::c_long,
    write: impl Fn(SocketIo) -> Option<usize>,
) -> Option<(Connection<'_>, Option<usize>)> {
    let conn = state.connection(session_id, Lookup::VerifiedTls)?;
    if conn.overflow() || conn.peer_closed() {
        return None;
    }
    let socket = conn.socket()?;
    let io = socket.read(|s| s.may_write_directly().then(|| s.io()))?;
    let sent = count_write(*socket, io.dont_restart(), || write(io), steady_ms);
    Some((conn, sent))
}

/// [`send`]'s direct write, made here when it needs nothing else ([`write_now`]).
/// `None` leaves the whole send to [`to_connection`]; otherwise `Socket::send`'s result
/// after EINTR retries, and the session's connection, whose `last_send_time` a complete
/// send has set.
fn send_now<'a>(
    state: &'a ServerState,
    session_id: core::ffi::c_long,
    data: &[u8],
) -> Option<(i64, Connection<'a>)> {
    let (conn, sent) = loop {
        let (conn, sent) = write_now(state, session_id, |io| io.send(Drain::new(data), 0))?;
        if sent.is_some() || std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            break (conn, sent);
        }
    };
    if sent == Some(data.len()) {
        conn.set_last_send_time(microtime());
    }
    Some((
        sent.map_or(-1, |sent| i64::try_from(sent).unwrap_or(-1)),
        conn,
    ))
}

/// `Server::send_to_connection(send)`: false for `SW_ERR`.
///
/// A file's payload is its `SendfileTask` and name.
pub fn send_to_connection(serv: Server<'_>, send: &SendData) -> bool {
    to_connection(serv, send.info(), send.payload(), None, send_file)
}

/// Resume an EOF parser that already holds bytes after its last delivered packet.
struct ResumeBuffered(core::ffi::c_long);

impl swoole_rs_corebase::reactor::event_api::Deferred for ResumeBuffered {
    fn run(self) {
        let reactor = Reactor::thread();
        if let Some(serv) = reactor.server()
            && let Some(conn) = serv.verified(self.0)
            && conn.socket().is_some_and(|sock| {
                sock.read(|s| s.skip_recv && s.registered_for(Events::READ) && !s.close_reported())
            })
        {
            let kind = swoole_rs_corebase::constants::FdType::SW_FD_SESSION as c_int;
            let running = reactor.handle();
            if let Some(read) = swoole_rs_corebase::reactor::reactor_upstream::reactor_get_handler(
                running,
                kind,
                Events::READ,
            ) {
                read(running, &mut conn.event(i16::from(conn.reactor_id()), kind));
            }
        }
    }

    fn dispose(self) {}
}

/// Restore read interest when neither an application pause nor queue throttling holds it.
pub(crate) fn resume_read(
    reactor: Reactor,
    conn: Connection<'_>,
    sock: swoole_rs_corebase::reactor::Heap<'_>,
) -> bool {
    if conn.recv_paused()
        || conn.recv_shutdown()
        || conn.timer().is_some()
        || conn.closed().load(core::sync::atomic::Ordering::Relaxed) != 0
        || conn.peer_closed()
        || conn.close_queued()
        || sock.read(|s| s.registered_for(Events::READ) || s.close_reported())
    {
        return true;
    }
    reactor.interest(sock, Interest::AddRead)
        && (!sock.read(|s| s.skip_recv)
            || swoole_rs_corebase::reactor::event_api::swoole_event_defer_value(ResumeBuffered(
                conn.session_id(),
            ))
            .is_ok())
}

/// [`send_to_connection`] of the event `info` with the bytes `data` it carries.
pub fn send_event_to_connection(serv: Server<'_>, info: &DataHead, data: &[u8]) -> bool {
    to_connection(serv, info, data, None, send_file)
}

fn missing_session(info: &DataHead) {
    let session = info.fd;
    let code = E::SW_ERROR_SESSION_NOT_EXIST;
    if info.event() == Some(ServerEvent::SendData) {
        let length = info.len;
        let m = format_args!("send {length} byte failed, session#{session} does not exist");
        error(LOG_TRACE, code, m);
    } else {
        let kind = info.kind;
        let m = format_args!("send event[{kind}] failed, session#{session} does not exist");
        error(LOG_TRACE, code, m);
    }
}

/// Static ranges already have an open file on this reactor.
pub(crate) fn send_static_range(
    serv: Server<'_>,
    session: core::ffi::c_long,
    file: &std::sync::Arc<swoole_rs_corebase::ossupport::FileRecord>,
    part: &swoole_rs_http::HttpStaticTask,
) -> bool {
    let info = DataHead {
        fd: session,
        kind: ServerEvent::SendFile.code(),
        ..Default::default()
    };
    to_connection(serv, &info, &[], None, OpenedRange(file, part))
}

/// How a `SEND_FILE` event's request is queued, and what it holds once queued: the
/// [`SocketFileRequest::footprint_of`] its file's path, which admission charges.
trait FileQueue {
    fn footprint(&self, data: &[u8]) -> usize;
    /// Queues the request; false when it failed.
    fn queue(self, sock: Socket<'_>, data: &[u8], delete_file: bool) -> bool;
}

/// A function queuing the file an event's `SendfileTask` names ([`send_file`]).
impl<F: FnOnce(Socket<'_>, &[u8], bool) -> bool> FileQueue for F {
    fn footprint(&self, task: &[u8]) -> usize {
        task_name(task).map_or(0, |name| {
            SocketFileRequest::footprint_of(name.to_bytes().len())
        })
    }
    fn queue(self, sock: Socket<'_>, task: &[u8], delete_file: bool) -> bool {
        self(sock, task, delete_file)
    }
}

/// A static range of a file the handler already opened.
struct OpenedRange<'a>(
    &'a std::sync::Arc<swoole_rs_corebase::ossupport::FileRecord>,
    &'a swoole_rs_http::HttpStaticTask,
);

impl FileQueue for OpenedRange<'_> {
    fn footprint(&self, _: &[u8]) -> usize {
        SocketFileRequest::footprint_of(self.0.path().len())
    }
    fn queue(self, sock: Socket<'_>, _: &[u8], _: bool) -> bool {
        let Self(file, part) = self;
        swoole_rs_corebase::tls::upstream::socket_sendfile_opened(
            sock,
            file,
            part.offset,
            part.length,
        )
    }
}

/// [`send_to_connection`] of the event `info` with its `data`, where `first` is what
/// [`send_now`] already sent, short of all of it.
fn to_connection(
    serv: Server<'_>,
    info: &DataHead,
    data: &[u8],
    first: Option<i64>,
    queue_file: impl FileQueue,
) -> bool {
    let state = serv.state();
    let (kind, session) = (info.event(), info.fd);
    let cleanup = file_cleanup(info, data);
    let close = kind == Some(ServerEvent::Close);
    let lookup = if close {
        Lookup::Verified
    } else {
        Lookup::VerifiedTls
    };
    let found = state.connection(session, lookup);
    let Some((conn, sock)) = found.and_then(|conn| Some((conn, conn.socket()?))) else {
        missing_session(info);
        return false;
    };
    let reactor = Reactor::thread();
    let config = serv.config();
    debug_assert!(
        config.single_thread.get()
            || i64::from(conn.fd()) % i64::from(config.reactor_num.get())
                == i64::from(swoole_rs_corebase::thread_id()),
        "a connection is sent to on its own reactor thread"
    );
    let send_yield = config.send_yield.get();
    let yield_error = || log::set_last_error(E::SW_ERROR_OUTPUT_SEND_YIELD as c_int);
    let output = matches!(kind, Some(ServerEvent::SendFile | ServerEvent::SendData));
    if output && conn.overflow() && config.mode_ != Mode::Process {
        if conn.peer_closed() || conn.close_reset() || conn.close_force() {
            let m = format_args!("socket#{} is closed by client", conn.fd());
            error(LOG_NOTICE, E::SW_ERROR_SESSION_CLOSED_BY_CLIENT, m);
        } else if send_yield {
            yield_error();
        } else {
            let m = format_args!("socket#{} output buffer overflow", conn.fd());
            error(LOG_WARNING, E::SW_ERROR_OUTPUT_BUFFER_OVERFLOW, m);
        }
        return false;
    }
    if output && conn.peer_closed() {
        log::set_last_error(E::SW_ERROR_SESSION_CLOSING as c_int);
        return false;
    }
    if close {
        return close_on_owner(serv, conn, sock, info.ext_flags);
    }
    if matches!(kind, Some(ServerEvent::PauseRecv | ServerEvent::ResumeRecv)) {
        if kind == Some(ServerEvent::PauseRecv) {
            if sock.read(|s| s.registered_for(Events::READ))
                && !reactor.interest(sock, Interest::RemoveRead)
            {
                return false;
            }
            conn.set_recv_paused(true);
            return true;
        }
        conn.set_recv_paused(false);
        return resume_read(reactor, conn, sock);
    }
    let (mut data, file) = (data, kind == Some(ServerEvent::SendFile));
    let (out_empty, unbuffered, direct) = sock.read(|s| {
        (
            s.output_drained(),
            !s.has_output_queue(),
            s.may_send_directly(),
        )
    });
    if out_empty {
        if !file && direct && direct_send(conn, *sock, &mut data, first) {
            return true;
        }
        if unbuffered {
            sock.edit(|s| s.open_output_queue(SW_SEND_BUFFER_SIZE));
        }
    }
    let port = serv.port_by_server_fd(conn.server_fd());
    // A file is charged its request's footprint, not its bytes.
    let more = if file {
        queue_file.footprint(data)
    } else {
        data.len()
    };
    let budget = port.map_or(Budget::DEFAULT, |port| port.config().budget());
    let pending = conn.pending_bytes();
    if !sock.read(|s| budget.admits(s.held_bytes() + pending, more)) {
        return over_budget(serv, reactor, conn, budget);
    }
    if file {
        if !queue_file.queue(*sock, data, core::mem::DropGuard::dismiss(cleanup)) {
            return false;
        }
    } else {
        let callback = |index| state.callbacks.slot(index).is_set();
        let (on_full, on_empty) = (callback(BufferFull), callback(BufferEmpty));
        if sock.read(SocketFields::output_full) {
            if send_yield {
                yield_error();
            } else {
                let m = format_args!("connection#{} output buffer overflow", conn.fd());
                error(LOG_WARNING, E::SW_ERROR_OUTPUT_BUFFER_OVERFLOW, m);
            }
            conn.set_overflow(true);
            if on_empty && !on_full {
                conn.set_high_watermark(true);
            }
        }
        // `Buffer::append`'s `uint32_t` size.
        let size = data.len().c_cast::<u32>() as usize;
        let bytes = sock.read(|s| append(s, data.get(..size).unwrap_or(data)));
        conn.set_send_queued_bytes(bytes);
        let high = port.map_or(u32::MAX, |port| port.config().buffer_high_watermark.get());
        if on_full && !conn.high_watermark() && bytes >= high {
            crate::server_methods::notify(serv, conn, ServerEvent::BufferFull);
            conn.set_high_watermark(true);
        }
    }
    let idle = port.map_or(0.0, |port| port.config().max_idle_time.get());
    watch_output(reactor, conn, sock, idle);
    true
}

/// Apply a CLOSE already validated on its owning reactor. Base workers have the
/// revalidated connection after `onClose`; forwarded commands use the same policy.
pub(crate) fn close_on_owner(
    serv: Server<'_>,
    conn: Connection<'_>,
    sock: swoole_rs_corebase::reactor::Heap<'_>,
    flags: u16,
) -> bool {
    let reactor = Reactor::thread();
    if i32::from(flags) & crate::factory::CLOSE_RESET != 0 {
        conn.set_close_reset(true);
    }
    if i32::from(flags) & crate::factory::CLOSE_ABORT != 0 {
        conn.set_close_force(true);
    }
    if conn.close_reset()
        || conn.close_force()
        || conn.peer_closed()
        || sock.read(SocketFields::output_drained)
    {
        crate::conn_io::close_owned_connection(serv, reactor, conn, sock);
        return true;
    }
    if !queue_close(reactor, conn, sock) {
        return false;
    }
    let idle = serv
        .port_by_server_fd(conn.server_fd())
        .map_or(0.0, |port| port.config().max_idle_time.get());
    watch_output(reactor, conn, sock, idle);
    true
}

fn watch_output(
    reactor: Reactor,
    conn: Connection<'_>,
    sock: swoole_rs_corebase::reactor::Heap<'_>,
    idle: f64,
) {
    if idle > 0.0 && sock.read(|s| s.send_timer().is_none()) {
        idle_timer(conn, *sock, idle);
    }
    if !sock.read(|s| s.registered_for(Events::WRITE)) {
        reactor.interest(sock, Interest::AddWrite);
    }
}

/// Output past the connection's memory budget: the peer has stopped reading, so the
/// send fails and the connection closes as an idle one does, its output discarded.
#[cold]
#[inline(never)]
fn over_budget(serv: Server<'_>, reactor: Reactor, conn: Connection<'_>, budget: Budget) -> bool {
    let (fd, session, limit) = (conn.fd(), conn.session_id(), budget.limit());
    let m = format_args!(
        "connection#{fd} (session#{session}) output exceeds connection_max_memory({limit}), closing"
    );
    error(LOG_WARNING, E::SW_ERROR_OUTPUT_BUFFER_OVERFLOW, m);
    conn.set_overflow(true);
    if crate::connection::begin_idle_close(serv, reactor, conn, None) {
        reactor.trigger_close(&mut conn.event(0, 0));
    }
    false
}

/// A graceful close stops receiving while its remaining output drains.
pub(crate) fn queue_close(
    reactor: Reactor,
    conn: Connection<'_>,
    sock: swoole_rs_corebase::reactor::Heap<'_>,
) -> bool {
    // The close callback may already have run. Keep the close behind queued data
    // even if the kernel refuses to update the socket's read interest.
    if !conn.close_queued() {
        sock.read(SocketFields::queue_close);
        conn.set_close_queued(true);
    }
    !sock.read(|s| s.registered_for(Events::READ)) || reactor.interest(sock, Interest::RemoveRead)
}

/// Queues `data` in the socket's output buffer, if it has one: the bytes queued after.
fn append(s: &SocketFields, data: &[u8]) -> u32 {
    s.queue_output(data);
    s.queued_bytes()
}

/// Writes the bytes straight to the socket: true when all of them went, else the rest
/// is left in `data` for the buffer. After `send_now`'s attempt only its progress is
/// recorded.
fn direct_send(
    conn: Connection<'_>,
    sock: Socket<'_>,
    data: &mut &[u8],
    first: Option<i64>,
) -> bool {
    if let Some(sent) = first {
        advance(data, sent);
        return false;
    }
    loop {
        let sent = swoole_rs_corebase::tls::upstream::send(sock, data, 0);
        if sent == Some(data.len()) {
            conn.set_last_send_time(microtime());
            return true;
        }
        if let Some(sent @ 1..) = sent {
            advance(data, i64::try_from(sent).unwrap_or(0));
            return false;
        }
        if std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            return false;
        }
    }
}

/// Moves past the `sent` bytes of `data`, if any.
fn advance(data: &mut &[u8], sent: i64) {
    let step = usize::try_from(sent).unwrap_or(0).min(data.len());
    *data = data.get(step..).unwrap_or_default();
}

/// `SendfileTask`'s head: its `off_t offset` and `size_t length`; the name follows.
const TASK_HEAD: usize = 16;

/// `SW_SERVER_SENDFILE_DELETE` on a `SEND_FILE` event.
pub(crate) const SENDFILE_DELETE: u16 = 1;

/// Unlink a rejected event's file unless its socket request takes ownership first.
fn file_cleanup<'a>(
    info: &DataHead,
    data: &'a [u8],
) -> core::mem::DropGuard<bool, impl FnOnce(bool) + 'a> {
    let owned = owns_file(info);
    core::mem::DropGuard::new(owned, move |owned| {
        if owned {
            unlink_task(data);
        }
    })
}

fn owns_file(info: &DataHead) -> bool {
    info.event() == Some(ServerEvent::SendFile) && info.ext_flags & SENDFILE_DELETE != 0
}

/// A rejected handoff still owns its file. Only a chunk's first packet carries the name.
pub(crate) fn discard_file(info: &DataHead, data: &[u8]) {
    use swoole_rs_corebase::constants::EventDataFlag as Flag;
    let chunk = Flag::SW_EVENT_DATA_CHUNK.bits();
    let begin = Flag::SW_EVENT_DATA_BEGIN.bits();
    if owns_file(info) && info.flags & (chunk | begin) != chunk {
        unlink_task(data);
    }
}

fn unlink_task(data: &[u8]) {
    if let Some(name) = task_name(data) {
        _ = swoole_rs_corebase::sys::unlink(name);
    }
}

fn task_name(task: &[u8]) -> Option<&CStr> {
    CStr::from_bytes_until_nul(task.get(TASK_HEAD..)?).ok()
}

/// `sock->sendfile_async(task->filename, task->offset, task->length)`: false when it
/// failed or the task lacks its head or name.
fn send_file(sock: Socket<'_>, task: &[u8], delete_file: bool) -> bool {
    let word = |at: usize| <[u8; 8]>::try_from(task.get(at..at + 8)?).ok();
    let (Some(offset), Some(length)) = (word(0), word(8)) else {
        return false;
    };
    let Some(name) = task_name(task) else {
        return false;
    };
    let (offset, length) = (i64::from_ne_bytes(offset), usize::from_ne_bytes(length));
    swoole_rs_corebase::tls::upstream::socket_sendfile_async(
        sock,
        name,
        offset,
        length,
        delete_file,
    )
}

/// `swoole_timer_add(sec2msec(port->max_idle_time), true, ...)` for the socket's
/// sends.
fn idle_timer(conn: Connection<'_>, sock: Socket<'_>, idle: f64) {
    let timer = crate::connection::idle_timer(conn, idle);
    let now = steady_ms();
    sock.edit(|sock| sock.watch_send_idle(idle, timer, now));
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::LiveServer;
    use crate::hybrid::tests::{Call, calls};

    mod queued_send {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/modules/ports/queued_send.rs"
        ));
    }

    const SW_OK: c_int = swoole_rs_corebase::constants::ResultCode::SW_OK as c_int;
    const SW_ERR: c_int = swoole_rs_corebase::constants::ResultCode::SW_ERR as c_int;
    use std::io::Read;

    /// The live server with one accepted connection, session 1, and its client.
    struct Accepted {
        live: LiveServer,
        client: std::net::TcpStream,
    }

    impl Accepted {
        fn new() -> Self {
            let live = LiveServer::new();
            let client = live.connect();
            let event = live.accept_event();
            crate::connection::accept(live.server(), live.reactor(), &event);
            client
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            Self { live, client }
        }
        fn serv(&self) -> Server<'_> {
            self.live.server()
        }
        fn conn(&self) -> Connection<'_> {
            let state = self.live.state();
            state.connection(1, Lookup::Verified).unwrap()
        }
        fn sock(&self) -> Socket<'_> {
            *self.conn().socket().unwrap()
        }
        /// `send_to_connection` of an event of `kind` with `data` to `session`.
        fn send(&self, kind: ServerEvent, session: i64, data: &[u8]) -> c_int {
            let sent = send_to_connection(self.serv(), &event(kind, session, data));
            if sent { SW_OK } else { SW_ERR }
        }
        /// Whether the connection on `fd` was closed: its slot freed its socket.
        fn closed(&self, fd: c_int) -> bool {
            let state = self.live.state();
            let conn = state.connection(core::ffi::c_long::from(fd), Lookup::ByFd);
            conn.is_some_and(|conn| !conn.is_active() && conn.socket().is_none())
        }
        fn queued(&self) -> u32 {
            self.sock().read(SocketFields::queued_bytes)
        }
        fn read(&mut self, len: usize) -> Vec<u8> {
            let mut got = vec![0; len];
            self.client.read_exact(&mut got).unwrap();
            got
        }
    }

    fn event(kind: ServerEvent, session: i64, data: &[u8]) -> SendData<'_> {
        let info = DataHead {
            fd: session,
            kind: kind.code(),
            ..DataHead::default()
        };
        SendData::new(info, data)
    }

    #[test]
    fn a_missing_session_fails() {
        let a = Accepted::new();
        assert_eq!(a.send(ServerEvent::SendData, 9, b"data"), SW_ERR);
        assert_eq!(a.send(ServerEvent::Close, 9, b""), SW_ERR);
    }

    #[test]
    fn overflow_outside_process_mode_refuses() {
        let mut a = Accepted::new();
        a.conn().set_overflow(true);
        assert_eq!(
            a.send(ServerEvent::SendData, 1, b"data"),
            SW_OK,
            "process mode buffers it"
        );
        a.live.config_mut().mode_ = Mode::Base;
        assert_eq!(a.send(ServerEvent::SendData, 1, b"data"), SW_ERR);
        a.serv().config().send_yield.set(true);
        assert_eq!(a.send(ServerEvent::SendData, 1, b"data"), SW_ERR);
        assert_eq!(
            log::last_error(),
            E::SW_ERROR_OUTPUT_SEND_YIELD as c_int,
            "send_yield reports it instead"
        );
    }

    #[test]
    fn pause_and_resume_move_the_read_event() {
        let a = Accepted::new();
        let events = || {
            a.sock()
                .read(|s| (s.has_left_reactor(), s.registered_for(Events::READ)))
        };
        assert_eq!(
            events(),
            (false, true),
            "the owner registered its accepted socket"
        );
        assert_eq!(
            a.send(ServerEvent::PauseRecv, 1, b""),
            SW_OK,
            "pause reading"
        );
        assert_eq!(a.send(ServerEvent::ResumeRecv, 1, b""), SW_OK);
        assert_eq!(events(), (false, true), "reading");
        assert_eq!(
            a.send(ServerEvent::ResumeRecv, 1, b""),
            SW_OK,
            "already reading"
        );
        assert_eq!(a.send(ServerEvent::PauseRecv, 1, b""), SW_OK);
        assert_eq!(events(), (true, false), "removed");
    }

    #[test]
    fn a_direct_send_reaches_the_peer() {
        let mut a = Accepted::new();
        assert_eq!(a.send(ServerEvent::SendData, 1, b"hello"), SW_OK);
        assert_eq!(a.read(5), b"hello");
        assert_eq!(a.queued(), 0, "nothing buffered");
        assert!(a.conn().last_send_time() > 0.0, "touched");
        a.live.config_mut().mode_ = Mode::Base;
        a.conn().set_peer_closed(true);
        assert!(!send(a.serv(), 1, b"after close"));
        assert!(a.client.set_nonblocking(true).is_ok());
        assert_eq!(
            (&a.client).read(&mut [0; 1]).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        assert_eq!(a.queued(), 0);
    }

    #[test]
    fn parts_go_out_in_one_write_where_the_worker_writes_to_the_socket() {
        let mut a = Accepted::new();
        assert_eq!(
            send_parts(a.serv(), 1, b"head", b"body"),
            None,
            "process mode sends through the factory"
        );
        a.live.config_mut().mode_ = Mode::Base;
        assert_eq!(send_parts(a.serv(), 1, b"head", b"body"), Some(true));
        assert_eq!(a.read(8), b"headbody");
        assert_eq!(a.queued(), 0, "nothing buffered");
        assert!(a.conn().last_send_time() > 0.0, "touched");
        a.sock().edit(|s| s.direct_send = false);
        assert_eq!(send_parts(a.serv(), 1, b"head", b"body"), None);
        assert!(a.client.set_nonblocking(true).is_ok());
        assert!((&a.client).read(&mut [0; 1]).is_err(), "nothing sent");
    }

    #[test]
    #[cfg_attr(miri, ignore = "building a 16 MiB body takes Miri over half an hour")]
    fn parts_the_socket_does_not_take_are_queued_in_order() {
        let mut a = Accepted::new();
        a.live.config_mut().mode_ = Mode::Base;
        // More than a loopback socket's buffers hold while the peer reads nothing.
        let body: Vec<u8> = (0..16usize << 20).map(|at| at.to_le_bytes()[0]).collect();
        assert_eq!(send_parts(a.serv(), 1, b"head", &body), Some(true));
        let queued = a.queued() as usize;
        assert!(queued > 0 && queued < body.len(), "the body's tail waits");
        assert_eq!(a.conn().send_queued_bytes() as usize, queued);
        assert!(
            a.sock().read(|s| s.events.intersects(Events::WRITE)),
            "waits to write"
        );
        let sent = 4 + body.len() - queued;
        let got = a.read(sent);
        assert_eq!(got.get(..4), Some(&b"head"[..]));
        assert_eq!(got.get(4..), body.get(..sent - 4), "the body's start, once");
        assert!(a.client.set_nonblocking(true).is_ok());
        assert!((&a.client).read(&mut [0; 1]).is_err(), "and no more");
    }

    #[test]
    fn without_direct_send_the_data_is_buffered_for_the_write_event() {
        let a = Accepted::new();
        a.sock().edit(|s| s.direct_send = false);
        assert_eq!(a.send(ServerEvent::SendData, 1, b"hello"), SW_OK);
        assert_eq!(a.queued(), 5);
        assert_eq!(a.conn().send_queued_bytes(), 5);
        assert!(
            a.sock().read(|s| s.events.intersects(Events::WRITE)),
            "waits to write"
        );
        a.conn().set_peer_closed(true);
        assert_eq!(
            a.send(ServerEvent::SendData, 1, b"more"),
            SW_ERR,
            "closed by the client"
        );
        assert_eq!(log::last_error(), E::SW_ERROR_SESSION_CLOSING as c_int);
        assert_eq!(a.queued(), 5);
    }

    #[test]
    fn a_send_made_first_is_not_repeated() {
        let mut a = Accepted::new();
        let data = b"0123456789";
        let info = *event(ServerEvent::SendData, 1, data).info();
        assert_eq!(
            send_now(a.live.state(), 1, data).map(|(sent, _)| sent),
            Some(10),
            "all of it went"
        );
        assert_eq!(a.read(10), data);
        // As if only four had gone.
        assert!(to_connection(a.serv(), &info, data, Some(4), send_file));
        assert_eq!(a.queued(), 6, "the rest is buffered");
        let a = Accepted::new();
        assert!(to_connection(a.serv(), &info, data, Some(-1), send_file));
        assert_eq!(a.queued(), 10, "would block: all of it is buffered");
        assert!(a.client.set_nonblocking(true).is_ok());
        assert!((&a.client).read(&mut [0; 1]).is_err(), "nothing sent");
    }

    #[test]
    fn a_full_buffer_overflows_and_the_watermark_notifies() {
        fn full(_: Server<'_>, _: &DataHead) {}
        let a = Accepted::new();
        a.sock().edit(|s| {
            s.direct_send = false;
            s.limit_output(4);
        });
        a.live.port().buffer_high_watermark.set(2);
        let callbacks = &a.live.state().callbacks;
        callbacks.set(crate::callbacks::Callback::BufferFull(full));
        calls();
        assert_eq!(a.send(ServerEvent::SendData, 1, b"abc"), SW_OK);
        let fd = a.conn().fd();
        assert_eq!(
            calls(),
            [Call::Notify(
                fd.into(),
                0,
                13,
                a.conn().server_fd().c_cast()
            )],
            "past the high watermark"
        );
        assert!(a.conn().high_watermark());
        assert_eq!(a.send(ServerEvent::SendData, 1, b"de"), SW_OK);
        assert_eq!(calls(), [], "already above the watermark");
        assert!(!a.conn().overflow());
        assert_eq!(
            a.send(ServerEvent::SendData, 1, b"f"),
            SW_OK,
            "buffered all the same"
        );
        assert!(a.conn().overflow(), "the buffer was full");
        assert_eq!(a.queued(), 6);
    }

    #[test]
    fn output_past_the_connection_budget_closes_it() {
        let a = Accepted::new();
        a.sock().edit(|s| s.direct_send = false);
        a.live.port().connection_max_memory.set(8);
        assert_eq!(a.send(ServerEvent::SendData, 1, b"hello"), SW_OK);
        assert_eq!(
            a.send(ServerEvent::SendData, 1, b"abc"),
            SW_OK,
            "exactly fits"
        );
        assert!(!a.conn().overflow());
        assert_eq!(
            a.send(ServerEvent::SendData, 1, b"x"),
            SW_ERR,
            "one byte over"
        );
        assert_eq!(a.queued(), 8, "nothing past the budget is queued");
        assert!(a.conn().overflow() && a.conn().close_force(), "closing");

        // The kept receive buffer draws from the same budget.
        let a = Accepted::new();
        a.sock().edit(|s| s.direct_send = false);
        let mut recv = Box::<swoole_rs_corebase::buffer::string::OwnedString>::default();
        recv.alloc(16, None);
        a.sock().edit(|s| s.keep_recv_buffer(recv));
        a.live.port().connection_max_memory.set(20);
        assert_eq!(a.send(ServerEvent::SendData, 1, b"four"), SW_OK);
        assert_eq!(
            a.send(ServerEvent::SendData, 1, b"!"),
            SW_ERR,
            "each buffer under its own limit, but not both together"
        );
        assert_eq!(a.queued(), 4);
        assert!(a.conn().close_force(), "closing");

        // Queued files hold no queued bytes, but their requests draw from it too, each
        // admitted at exactly what it holds once queued.
        let mut task = 0i64.to_ne_bytes().to_vec();
        task.extend(3usize.to_ne_bytes());
        task.extend(b"Cargo.toml\0");
        let one = SocketFileRequest::footprint_of(b"Cargo.toml".len());
        let a = Accepted::new();
        a.live.port().connection_max_memory.set((2 * one).c_cast());
        let held = || a.sock().read(SocketFields::held_bytes);
        assert_eq!(a.send(ServerEvent::SendFile, 1, &task), SW_OK);
        assert_eq!(
            (held(), a.queued()),
            (one, 0),
            "held, though no bytes are queued"
        );
        assert_eq!(
            a.send(ServerEvent::SendFile, 1, &task),
            SW_OK,
            "exactly fits"
        );
        assert_eq!(held(), 2 * one);
        assert_eq!(
            a.send(ServerEvent::SendFile, 1, &task),
            SW_ERR,
            "a third request is over"
        );
        assert_eq!(held(), 2 * one);
        assert!(a.conn().close_force(), "closing");

        // A static range is charged its opened file's path too: room for the request
        // but not its path is not enough.
        let path = std::env::current_dir().unwrap().join("Cargo.toml");
        let name = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        let file = std::sync::Arc::new(
            swoole_rs_corebase::ossupport::FileRecord::open_readonly(&name).unwrap(),
        );
        let part = swoole_rs_http::HttpStaticTask {
            length: 3,
            ..Default::default()
        };
        let whole = SocketFileRequest::footprint_of(name.as_bytes().len());
        let a = Accepted::new();
        a.live.port().connection_max_memory.set(whole.c_cast());
        assert!(send_static_range(a.serv(), 1, &file, &part), "exactly fits");
        assert_eq!(a.sock().read(SocketFields::held_bytes), whole);
        let a = Accepted::new();
        a.live
            .port()
            .connection_max_memory
            .set((whole - 1).c_cast());
        assert!(
            !send_static_range(a.serv(), 1, &file, &part),
            "the path is over"
        );
        assert_eq!(a.sock().read(SocketFields::held_bytes), 0);
        assert!(a.conn().close_force(), "closing");
    }

    /// Bytes pending in workers and the HTTP request the connection holds count
    /// beside the socket's own: a send over the total is refused, and a released
    /// request no longer counts.
    #[test]
    fn pending_bytes_and_a_held_request_count_against_the_budget() {
        use core::sync::atomic::Ordering::Relaxed;
        let a = Accepted::new();
        a.sock().edit(|s| s.direct_send = false);
        a.conn().recv_queued_bytes().store(10, Relaxed);
        a.live.port().connection_max_memory.set(14);
        assert_eq!(a.send(ServerEvent::SendData, 1, b"four"), SW_OK, "10 + 4");
        assert_eq!(
            a.send(ServerEvent::SendData, 1, b"!"),
            SW_ERR,
            "pending bytes count"
        );

        // What a worker holds for the connection (its HTTP/2 streams) counts too, and
        // a worker's charge counts the bytes pending in workers.
        let a = Accepted::new();
        a.sock().edit(|s| s.direct_send = false);
        let budget = swoole_rs_corebase::buffer::Budget::new(14);
        a.live.port().connection_max_memory.set(14);
        a.conn().recv_queued_bytes().store(4, Relaxed);
        let session = a.conn().session_id();
        assert!(
            !a.conn().charge_worker(session, budget, 11),
            "4 pending + 11 is over 14"
        );
        assert!(
            a.conn().charge_worker(session, budget, 6),
            "4 pending + 6 fits"
        );
        assert_eq!(a.conn().pending_bytes(), 10);
        assert_eq!(a.send(ServerEvent::SendData, 1, b"four"), SW_OK, "10 + 4");
        assert_eq!(
            a.send(ServerEvent::SendData, 1, b"!"),
            SW_ERR,
            "the worker's charge counts"
        );
        a.conn().refund_worker(session, 6);
        assert_eq!(a.conn().pending_bytes(), 4, "refunded");
        a.conn().refund_worker(session, 6);
        assert_eq!(a.conn().pending_bytes(), 4, "never below what was charged");

        // The connection closed and an accept gave its slot to the next session: a
        // worker still holding the first session's charge changes nothing of it.
        let conn = a.conn();
        assert!(conn.charge_worker(session, budget, 6));
        conn.recv_queued_bytes().store(0, Relaxed);
        conn.open_session(session + 1);
        assert_eq!(conn.pending_bytes(), 0, "the successor holds nothing");
        assert!(conn.charge_worker(session + 1, budget, 3));
        conn.refund_worker(session, 6);
        assert!(
            !conn.charge_worker(session, budget, 1),
            "a stale charge fails"
        );
        assert_eq!(
            conn.pending_bytes(),
            3,
            "the stale refund and charge left the successor's count"
        );

        let a = Accepted::new();
        a.sock().edit(|s| s.direct_send = false);
        let request = swoole_rs_http::request_new();
        let footprint = request.footprint();
        a.conn().hold_http_request(request);
        let held = || a.sock().read(SocketFields::held_bytes);
        assert_eq!(held(), footprint, "the held request counts");
        a.live
            .port()
            .connection_max_memory
            .set((footprint + 4).c_cast());
        assert_eq!(a.send(ServerEvent::SendData, 1, b"four"), SW_OK);
        assert_eq!(
            a.send(ServerEvent::SendData, 1, b"!"),
            SW_ERR,
            "the held request and the output together are over"
        );
        let request = a.conn().take_http_request();
        assert_eq!(
            held(),
            footprint + 4,
            "a read that has it out still counts it"
        );
        swoole_rs_http::request_free(request);
        a.conn().release_http_request();
        assert_eq!(held(), 4, "released, it no longer counts");
    }

    /// A callback closed the connection during a read, and an accept gave its slot to
    /// a successor: the first read's cleanup frees its request off its own socket, and
    /// the successor's charge through the slot survives it.
    #[test]
    fn a_reads_cleanup_leaves_a_successors_request_charge() {
        use swoole_rs_corebase::reactor::SocketRecord;
        // The successor holds the slot, and its socket a charged request.
        let a = Accepted::new();
        let successor = swoole_rs_http::request_new();
        let footprint = successor.footprint();
        a.conn().hold_http_request(successor);
        let held = || a.sock().read(SocketFields::held_bytes);
        assert_eq!(held(), footprint);
        // The first connection's socket, closed by the callback: out of the reactor.
        let mut first = SocketRecord::new();
        let own = Socket::new(&mut first);
        own.edit(SocketFields::note_left_reactor);
        a.conn()
            .settle_http_request(own, swoole_rs_http::request_new());
        assert_eq!(held(), footprint, "settling the first read leaves it");
        crate::records::free_http_request(own, Some(swoole_rs_http::request_new()));
        assert_eq!(held(), footprint, "and so does freeing its request");
        swoole_rs_http::request_free(a.conn().take_http_request());
    }

    /// Dispatching a payload grows what workers hold for the connection: the budget
    /// admits it beside the rest, and a refusal leaves nothing more pending.
    #[test]
    fn a_dispatch_past_the_budget_is_refused() {
        use core::sync::atomic::Ordering::Relaxed;
        let a = Accepted::new();
        let conn = a.conn();
        conn.recv_queued_bytes().store(15, Relaxed);
        a.live.port().connection_max_memory.set(20);
        let head = DataHead {
            len: 10,
            ..DataHead::default()
        };
        let payload = [7u8; 10];
        let data = SendData::new(head, &payload);
        calls();
        assert!(
            !crate::reactor_entry::dispatch_data(a.serv(), conn, data, None),
            "15 pending + 10 is over 20"
        );
        assert_eq!(
            conn.recv_queued_bytes().load(Relaxed),
            15,
            "nothing more pending"
        );
        assert_eq!(calls(), [], "nothing reached a worker");

        // Base mode makes no lasting copy: the worker runs inline on the reader's own
        // buffer. The same dispatch needs no admission and goes.
        let mut a = Accepted::new();
        a.live.config_mut().mode_ = Mode::Base;
        let conn = a.conn();
        conn.recv_queued_bytes().store(15, Relaxed);
        a.live.port().connection_max_memory.set(20);
        let data = SendData::new(head, &payload);
        calls();
        assert!(
            crate::reactor_entry::dispatch_data(a.serv(), conn, data, None),
            "15 pending + 10 is not refused in base mode"
        );
        assert_ne!(calls(), [], "it reached the worker");
    }

    #[test]
    fn an_inline_send_counts_the_read_buffer_once() {
        // A read's buffer is out of the socket while its callbacks run, and counts all
        // the same: an inline send during the read sees it, once. A read takes the
        // buffer as `on_read` does, through `lend_recv_buffer`, the only way to.
        let a = Accepted::new();
        a.sock().edit(|s| s.direct_send = false);
        a.live.port().connection_max_memory.set(20);
        let held = || a.sock().read(SocketFields::held_bytes);
        let fresh = a.sock().edit(|s| s.lend_recv_buffer(16));
        assert!(
            fresh.is_none(),
            "nothing kept: the read makes a fresh buffer"
        );
        let mut recv = Box::<swoole_rs_corebase::buffer::string::OwnedString>::default();
        recv.alloc(16, None);
        assert_eq!(held(), 16, "which counts while the read holds it");
        assert_eq!(a.send(ServerEvent::SendData, 1, b"four"), SW_OK);
        assert_eq!(held(), 4 + 16, "queued output and the read's buffer");
        assert_eq!(
            a.send(ServerEvent::SendData, 1, b"!"),
            SW_ERR,
            "the read's buffer and the output together are over"
        );
        assert!(a.conn().close_force(), "closing");
        a.sock().edit(|s| s.keep_recv_buffer(recv));
        assert_eq!(held(), 4 + 16, "kept, it counts once");
        let recv = a.sock().edit(|s| s.lend_recv_buffer(1 << 16));
        assert_eq!(
            held(),
            4 + 16,
            "the next read takes the kept one, still once"
        );
        a.sock().edit(SocketFields::return_recv);
        assert_eq!(held(), 4, "and nothing once the read is done with it");
        drop(recv);
    }

    /// A view kept past its server's run (not the process's running server) reads
    /// no connection, so a worker's refund at that point touches nothing.
    #[test]
    fn a_view_past_its_servers_run_reads_no_connection() {
        let a = Accepted::new();
        let serv = a.serv();
        assert!(serv.verified(1).is_some(), "the session's slot is there");
        assert!(
            !serv.running(),
            "but this is not the process's running server"
        );
        let fd = a.conn().fd();
        assert!(
            serv.session_at_while_running(fd, 1).is_none(),
            "so nothing of it is read"
        );
    }

    #[test]
    fn close_closes_now_or_queues_behind_the_output() {
        let a = Accepted::new();
        let fd = a.conn().fd();
        a.sock().edit(|s| s.direct_send = false);
        assert_eq!(a.send(ServerEvent::SendData, 1, b"hello"), SW_OK);
        assert_eq!(a.send(ServerEvent::Close, 1, b""), SW_OK);
        assert!(a.conn().close_queued(), "behind the output");
        assert!(!a.sock().read(|s| s.registered_for(Events::READ)));
        assert!(a.sock().read(|s| s.registered_for(Events::WRITE)));
        assert!(!a.closed(fd), "not yet");

        let a = Accepted::new();
        let fd = a.conn().fd();
        assert_eq!(a.send(ServerEvent::Close, 1, b""), SW_OK);
        assert!(a.closed(fd), "closed now");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn queued_close_survives_a_stale_epoll_registration() {
        let a = Accepted::new();
        a.sock().edit(|s| s.direct_send = false);
        assert_eq!(a.send(ServerEvent::SendData, 1, b"hello"), SW_OK);
        let reactor = a.live.reactor();
        let conn = a.conn();
        let sock = conn.socket().unwrap();
        assert!(reactor.del(*sock));
        // Simulate an epoll registration lost while the socket still records it.
        sock.edit(|s| {
            s.events = Events::READ | Events::WRITE;
            s.removed = false;
        });
        assert!(!queue_close(reactor, conn, sock));
        assert!(conn.close_queued());
        assert!(reactor.add(sock, Events::WRITE));
        let fd = conn.fd();
        assert!(crate::conn_io::write(
            a.serv(),
            reactor,
            &mut conn.event(0, 0)
        ));
        assert!(a.closed(fd));
    }

    #[test]
    fn a_forced_close_skips_the_output() {
        let a = Accepted::new();
        let fd = a.conn().fd();
        a.sock().edit(|s| s.direct_send = false);
        assert_eq!(a.send(ServerEvent::SendData, 1, b"hello"), SW_OK);
        a.conn().set_close_force(true);
        assert_eq!(a.send(ServerEvent::Close, 1, b""), SW_OK);
        assert!(a.closed(fd), "closed with output still queued");
    }

    #[test]
    fn files_are_queued_never_sent_directly() {
        let task = |name: &[u8]| {
            let mut task = 0i64.to_ne_bytes().to_vec();
            task.extend(3usize.to_ne_bytes());
            task.extend(name);
            task.push(0);
            task
        };
        let a = Accepted::new();
        let file = task(b"Cargo.toml");
        assert_eq!(a.send(ServerEvent::SendFile, 1, &file), SW_OK);
        assert!(
            a.sock().read(|s| s.events.intersects(Events::WRITE)),
            "waits to write"
        );
        assert_eq!(
            a.send(ServerEvent::SendFile, 1, &task(b"no-such-file")),
            SW_ERR
        );
    }

    #[test]
    fn coroutine_sends_take_nobufs_for_direct_and_queued_output() {
        for direct in [true, false] {
            let mut a = Accepted::new();
            a.live.config_mut().mode_ = Mode::Base;
            a.sock().edit(|socket| {
                socket.direct_send = direct;
                socket.kernel_nobufs = true;
            });
            assert_eq!(send_with_nobufs(a.serv(), 1, b"first"), (true, true));
            assert_eq!(send_with_nobufs(a.serv(), 1, b"second"), (true, false));
            a.sock().edit(|socket| socket.kernel_nobufs = true);
            assert!(send(a.serv(), 1, b"plain"));
            assert!(
                a.sock().read(|socket| socket.kernel_nobufs),
                "plain sends leave the flag"
            );
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri can't call sendfile")]
    fn owned_file_event_cleans_up_on_drain_close_and_refusal() {
        let path =
            std::env::temp_dir().join(format!("swoole-event-sendfile-{}", std::process::id()));
        let mut task = 0i64.to_ne_bytes().to_vec();
        task.extend(3usize.to_ne_bytes());
        task.extend(path.as_os_str().as_encoded_bytes());
        task.push(0);
        for (session, disconnect) in [(1, false), (1, true), (9, false)] {
            std::fs::write(&path, b"abc").unwrap();
            let mut a = Accepted::new();
            let info = DataHead {
                fd: session,
                kind: ServerEvent::SendFile.code(),
                ext_flags: SENDFILE_DELETE,
                ..DataHead::default()
            };
            assert_eq!(
                send_event_to_connection(a.serv(), &info, &task),
                session == 1
            );
            if session == 1 {
                assert!(path.is_file(), "cleanup waits for the queued file");
                if disconnect {
                    a.conn().set_close_force(true);
                    assert_eq!(a.send(ServerEvent::Close, 1, b""), SW_OK);
                } else {
                    assert!(swoole_rs_corebase::tls::upstream::socket_handle_sendfile(
                        a.sock()
                    ));
                    assert_eq!(a.read(3), b"abc");
                }
            }
            assert!(!path.exists());
        }
    }

    #[test]
    fn send_goes_through_the_factory_in_process_mode_and_here_otherwise() {
        let mut a = Accepted::new();
        let counters = |a: &Accepted| {
            let count = &a.live.counters().response_count;
            count.load(core::sync::atomic::Ordering::SeqCst)
        };
        calls();
        let data = [7u8; 16];
        assert!(send(a.serv(), 1, &data));
        assert_eq!(
            calls(),
            [Call::Finish(
                1,
                ServerEvent::SendData.code(),
                16,
                0x0707_0707_0707_0707,
                0x0707_0707_0707_0707,
                [0; 8]
            )]
        );
        assert_eq!(counters(&a), 1, "counted");
        a.live.config_mut().mode_ = Mode::Base;
        assert!(send(a.serv(), 1, b"here"));
        assert_eq!(calls(), [], "no factory");
        assert_eq!(a.read(4), b"here");
        assert_eq!(counters(&a), 2);
        assert!(!send(a.serv(), 9, b"lost"), "no session");
        assert_eq!(counters(&a), 2);
    }
}
