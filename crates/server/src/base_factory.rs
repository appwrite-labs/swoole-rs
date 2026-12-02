//! `BaseFactory` (`src/server/base.cc`): base and thread mode hand events to the worker
//! in this process, send replies, and close connections. The message bus and the
//! worker's event loop are the hybrid's ([`crate::hybrid`]).
use crate::callbacks::{CallbackKind, EventSlot, ReceiveSlot};
use crate::factory::{CLOSE_ACTIVELY, CLOSE_RESET};
use crate::hybrid::hybrid;
use crate::records::Lookup;
use crate::table::Table;
use crate::view;
use core::ffi::{c_char, c_int, c_long, c_void};
use core::sync::atomic::Ordering;
use swoole_rs_corebase::DataHead;
use swoole_rs_corebase::ServerEvent;
use swoole_rs_corebase::constants::EventDataFlag;
use swoole_rs_corebase::log::LogLevel::SW_LOG_TRACE as LOG_TRACE;
use swoole_rs_corebase::process::methods::swoole_get_worker_id;
use swoole_rs_corebase::process::worker_globals::{with_current, with_globals};
use swoole_rs_corebase::process::worker_record::{Worker, WorkerStatus};
use swoole_rs_corebase::{CCast, log};

/// `swoole::SendData`, and the `swoole::RecvData` a receive callback reads (the same
/// two fields): an event's head and the payload it lends for `'a`, or none.
///
/// The fields are private to this module, so only the
/// constructors set the payload, `data` (its start, or null) and `info.len`, which
/// [`SendData::payload`] bounds by the payload; the setters change the rest of the
/// head, and only the bus's writes ([`SendData::send`]) lower `len`.
#[derive(Clone, Copy)]
pub struct SendData<'a> {
    info: DataHead,
    data: *const c_char,
    payload: Option<&'a [u8]>,
}

impl<'a> SendData<'a> {
    /// An event with no payload.
    #[must_use]
    pub const fn empty(info: DataHead) -> Self {
        Self {
            info,
            data: core::ptr::null(),
            payload: None,
        }
    }

    /// `info` and the bytes of `data`, whose length becomes `info.len` (at most
    /// `u32::MAX` of them).
    #[must_use]
    pub fn new(mut info: DataHead, data: &'a [u8]) -> Self {
        info.len = u32::try_from(data.len()).unwrap_or(u32::MAX);
        Self {
            info,
            data: data.as_ptr().cast(),
            payload: Some(data),
        }
    }

    /// `info` over the lent `data`: [`SendData::new`], or [`SendData::empty`] (its
    /// `len` 0) without bytes.
    #[must_use]
    pub fn lent(info: DataHead, data: &'a [u8]) -> Self {
        if data.is_empty() {
            Self::empty(DataHead { len: 0, ..info })
        } else {
            Self::new(info, data)
        }
    }

    /// The event's head.
    #[must_use]
    pub fn info(&self) -> &DataHead {
        &self.info
    }

    /// Where the payload starts, or null without one.
    #[must_use]
    pub fn data(&self) -> *const c_char {
        self.data
    }

    /// The payload's `info.len` bytes; none without a payload.
    #[must_use]
    pub fn payload(&self) -> &'a [u8] {
        self.payload.map_or(&[], |data| {
            data.get(..self.info.len as usize).unwrap_or(data)
        })
    }

    /// The head's session, and the listening fd it arrived on.
    pub(crate) fn set_session(&mut self, fd: c_long, server_fd: u16) {
        self.info.fd = fd;
        self.info.server_fd = server_fd;
    }

    /// The head's reactor and server fd, as a reply's route names them.
    pub(crate) fn set_route(&mut self, reactor_id: i16, server_fd: u16) {
        self.info.reactor_id = reactor_id;
        self.info.server_fd = server_fd;
    }

    /// The payload under the head `info`, whose `len` stays the payload's.
    #[must_use]
    pub(crate) fn rehead(self, info: DataHead) -> Self {
        let len = self.info.len;
        Self {
            info: DataHead { len, ..info },
            ..self
        }
    }

    /// The head's flags.
    pub(crate) fn set_flags(&mut self, flags: u8) {
        self.info.flags = flags;
    }

    /// [`swoole_rs_bus::Bus::send`] of the head and payload to `pipe`.
    pub(crate) fn send(
        &mut self,
        bus: &swoole_rs_bus::Bus,
        pipe: crate::view::PipeSocket<'_>,
    ) -> bool {
        let data = self.payload.map(|_| self.payload());
        bus.send(pipe.socket(), &mut self.info, data)
    }
}

/// `SW_EVENT_DATA_PTR`: `MessageBus::pass`'s flags for a payload it points at.
const DATA_PTR: u8 = EventDataFlag::SW_EVENT_DATA_PTR.bits();
/// `SW_EVENT_DATA_POP_PTR`: the payload is the whole receive buffer, which the worker
/// may take.
pub(crate) const POP_PTR: u8 = EventDataFlag::SW_EVENT_DATA_POP_PTR.bits();
/// `swLog_level`'s `SW_LOG_TRACE`, `SW_LOG_NOTICE`; the `SW_ERROR_SESSION_*` codes.
const SESSION_CLOSING: c_int = swoole_rs_error::ErrorCode::SW_ERROR_SESSION_CLOSING as c_int;
const SESSION_CLOSED: c_int = swoole_rs_error::ErrorCode::SW_ERROR_SESSION_CLOSED as c_int;
const SESSION_NOT_EXIST: c_int = swoole_rs_error::ErrorCode::SW_ERROR_SESSION_NOT_EXIST as c_int;

/// `DataHead::server_fd` is `uint16_t`; native's assignment keeps the low bits.
pub(crate) fn low16(value: c_int) -> u16 {
    u16::try_from(value.cast_unsigned() & 0xffff).unwrap_or_default()
}

/// Whether the server has allocated its session and connection tables.
pub(crate) fn allocated(state: &crate::ServerState) -> bool {
    let tables = state.tables_ref();
    tables.sessions_mapped() && tables.connections_mapped()
}

/// onClose's event for session `fd`: `reactor_id` is -1 when the server closed it.
fn close_event(c: crate::Connection<'_>, fd: c_long) -> DataHead {
    use crate::callbacks::{
        CLOSE_CALLBACK_ACTIVELY, CLOSE_CALLBACK_HTTP2, CLOSE_CALLBACK_WEBSOCKET,
    };
    let active = c.close_actively();
    let websocket = matches!(c.websocket(), crate::WebSocket::Open(_));
    DataHead {
        ext_flags: (u16::from(active) * CLOSE_CALLBACK_ACTIVELY)
            | (u16::from(websocket) * CLOSE_CALLBACK_WEBSOCKET)
            | (u16::from(c.http2_stream()) * CLOSE_CALLBACK_HTTP2),
        fd,
        reactor_id: if active {
            -1
        } else {
            i16::from(c.reactor_id())
        },
        server_fd: low16(c.server_fd()),
        ..DataHead::default()
    }
}

/// `Server::create_base_factory`: one reactor per worker, this process's connection
/// list and per-worker connection counts, then the factory; null when an allocation
/// fails. It runs in `Server::create`, before any other thread or process exists.
pub(crate) fn create(serv: view::Server<'_>) -> *mut c_void {
    /// `sizeof(sw_atomic_t)`.
    const ATOMIC_SIZE: usize = 4;
    let state = serv.state();
    let config = state.config_ref();
    let workers = config.worker_num.get();
    config.reactor_num.set(workers.c_cast::<u16>());
    let origin = c"Server::create_base_factory";
    // Private, as `sw_calloc`'s memory was: each base worker indexes its own fds.
    let max = state.tables_ref().max_connection() as usize;
    let connections = Table::<crate::ConnectionRecord>::calloc_private(max);
    if connections.is_null() {
        let size = max * size_of::<crate::ConnectionRecord>();
        log::sys_warning(origin, format_args!("calloc[2]({size}) failed"));
        return core::ptr::null_mut();
    }
    state.tables_ref().map_connections(connections);
    let counts = |what: &str| {
        let cells = Table::calloc(workers as usize);
        if cells.is_null() {
            let size = workers as usize * ATOMIC_SIZE;
            let m = format_args!("sw_shm_calloc({size}) for {what}->connection_nums failed");
            log::sys_warning(origin, m);
        }
        (!cells.is_null()).then_some(cells)
    };
    // The server's, and each port's that has counters; no other process shares them yet.
    let Some(cells) = counts("gs") else {
        return core::ptr::null_mut();
    };
    state.tables_ref().connection_nums.fill(cells);
    for port in &state.ports {
        if port.config().counters().is_none() {
            continue;
        }
        let Some(cells) = counts("port") else {
            return core::ptr::null_mut();
        };
        port.config().connection_nums.fill(cells);
    }
    hybrid().factory_new(serv)
}

/// `BaseFactory::dispatch`: a stream event needs an active connection the server has
/// not closed and goes out under its session id; the bus hands it to this worker.
/// `direct` (base mode's reactor) lets this worker take it without the bus.
#[inline(always)]
pub(crate) fn dispatch(serv: view::Server<'_>, task: &mut SendData, direct: bool) -> bool {
    dispatch_buffer(serv, task, direct, None)
}

/// A local worker may take the complete receive buffer during its callback.
/// Other deliveries lend the bytes only for the duration of the send.
#[inline(always)]
pub(crate) fn dispatch_buffer(
    serv: view::Server<'_>,
    task: &mut SendData,
    direct: bool,
    mut buffer: Option<&mut swoole_rs_corebase::buffer::string::StringBuffer>,
) -> bool {
    let info = &mut task.info;
    if info.event().is_some_and(ServerEvent::is_stream) {
        let conn = serv.state().connection(info.fd, Lookup::ByFd);
        let Some(c) = conn.filter(|c| c.is_active()) else {
            log::warning(
                c"BaseFactory::dispatch",
                format_args!(
                    "dispatch[type={}] failed, socket#{} is not active",
                    info.kind, info.fd
                ),
            );
            return false;
        };
        // server active close, discard data.
        if c.closed().load(Ordering::Relaxed) != 0 {
            log::warning(
                c"BaseFactory::dispatch",
                format_args!(
                    "dispatch[type={}] failed, socket#{} is closed by server",
                    info.kind, info.fd
                ),
            );
            return false;
        }
        info.fd = c.session_id();
        info.server_fd = low16(c.server_fd());
    }
    // `MessageBus::pass` replaces the flags of every payload with `SW_EVENT_DATA_PTR`,
    // so `SW_EVENT_DATA_POP_PTR` reaches a worker only through `receive_now`.
    if !direct || !receive_now(serv, task, buffer.as_deref_mut()) {
        if let Some(buffer) = buffer {
            hybrid().base_pass(serv, &SendData::new(task.info, buffer.view()));
        } else {
            hybrid().base_pass(serv, task);
        }
    }
    true
}

/// `worker_accept_event` of a base-mode `RECV_DATA` or `RECV_DGRAM` without the message
/// bus. When this worker has no request limit (and, for data, the session's verified
/// connection is open), Rust does what the event's `EVENT_BEGIN`, `RECV_CONN`, `DO_TASK`
/// and `EVENT_END` did and only `onReceive` or `onPacket` is native: it gets the bytes
/// `MessageBus::pass` and `get_packet` would have handed it, under `SW_EVENT_DATA_PTR`,
/// and nothing reads the bus after them in base mode. False leaves the event to the bus,
/// untouched.
#[inline(always)]
fn receive_now(
    serv: view::Server<'_>,
    task: &SendData,
    buffer: Option<&mut swoole_rs_corebase::buffer::string::StringBuffer>,
) -> bool {
    let dgram = task.info.event() == Some(ServerEvent::RecvDgram);
    if !dgram && task.info.event() != Some(ServerEvent::RecvData) {
        return false;
    }
    if with_globals(|g| g.max_request.load(Ordering::Relaxed)) != 0 {
        return false;
    }
    // The current worker's record, which this worker loop owns.
    with_current(|&worker| receive_as(serv, task, dgram, worker, buffer)).unwrap_or(false)
}

/// [`receive_now`] for the worker this loop runs.
#[inline(always)]
fn receive_as(
    serv: view::Server<'_>,
    task: &SendData,
    dgram: bool,
    worker: Worker<'_>,
    buffer: Option<&mut swoole_rs_corebase::buffer::string::StringBuffer>,
) -> bool {
    let state = serv.state();
    let conn = if dgram {
        None
    } else {
        let conn = state.connection(task.info.fd, Lookup::VerifiedTls);
        let Some(c) = conn.filter(|c| c.closed().load(Ordering::Relaxed) == 0) else {
            return false;
        };
        Some(c)
    };
    worker.set_status(WorkerStatus::Busy);
    if let Some(c) = conn {
        if task.info.len > 0 {
            c.recv_queued_bytes()
                .fetch_sub(task.info.len, Ordering::SeqCst);
        }
        c.set_last_dispatch_time(task.info.time);
    }
    // The head as it is, a block copy: the payload is already `len` bytes.
    let mut recv = match buffer {
        Some(buffer) => crate::reactor_entry::RecvData::buffer(task.info, buffer),
        None => crate::reactor_entry::RecvData::within(task.info, task.payload()),
    };
    if task.info.len > 0 {
        recv.set_flags(DATA_PTR | (task.info.flags & POP_PTR));
    }
    let slot = if dgram {
        ReceiveSlot::Packet
    } else {
        ReceiveSlot::Receive
    };
    let result = state.callbacks.receive(slot, serv, &mut recv);
    if swoole_rs_corebase::process::pool::bailout_pending() {
        // The callback already received the packet. Keep it out of the bus fallback.
        return true;
    }
    if result.is_ok() {
        worker.add_request_count();
        if let Some(gs) = crate::shared::server_counters(state) {
            gs.request_count.fetch_add(1, Ordering::SeqCst);
        }
    }
    worker.set_status(WorkerStatus::Idle);
    true
}

/// `BaseFactory::notify`: only active stream connections the server has not closed.
pub(crate) fn notify(serv: view::Server<'_>, head: &mut DataHead) -> bool {
    let conn = serv.state().connection(head.fd, Lookup::ByFd);
    let Some(c) = conn.filter(|c| c.is_active()) else {
        log::warning(
            c"BaseFactory::notify",
            format_args!(
                "dispatch[type={}] failed, socket#{} is not active",
                head.kind, head.fd
            ),
        );
        return false;
    };
    if c.closed().load(Ordering::Relaxed) != 0 {
        log::warning(
            c"BaseFactory::notify",
            format_args!(
                "dispatch[type={}] failed, session#{} is closed by server",
                head.kind,
                c.session_id()
            ),
        );
        return false;
    }
    head.fd = c.session_id();
    head.server_fd = low16(c.server_fd());
    head.flags = 0;
    hybrid().accept_event(serv, head);
    true
}

/// `BaseFactory::forward_message`: to the worker whose reactor owns the session.
fn forward(serv: view::Server<'_>, send: &SendData) -> bool {
    if hybrid().forward(serv, send) {
        return true;
    }
    crate::send::discard_file(send.info(), send.payload());
    log::sys_warning(
        c"BaseFactory::forward_message",
        format_args!("failed to send {} bytes to pipe_master", send.info.len),
    );
    false
}

/// The session's reactor (its worker) and fd, or `None` before the tables.
fn session(state: &crate::ServerState, id: c_long) -> Option<(u32, c_int)> {
    if !allocated(state) {
        return None;
    }
    let slot = state.session(id)?;
    Some((slot.reactor_bits() & 0xff, slot.fd()))
}

/// `BaseFactory::end`: forward the close to the session's worker, or mark the
/// connection, run `onClose`, and close the socket or queue the close behind its output.
pub(crate) fn end(serv: view::Server<'_>, id: c_long, flags: c_int) -> bool {
    let state = serv.state();
    let worker = swoole_get_worker_id();
    let Some((owner, _)) = session(state, id).filter(|&(_, fd)| fd != 0) else {
        log::error_log(
            LOG_TRACE,
            SESSION_NOT_EXIST,
            c"BaseFactory::end",
            format_args!("failed to close connection, session#{id} does not exist"),
        );
        return false;
    };
    if serv.config().mode_ != crate::Mode::Process && owner != worker {
        let send = SendData::empty(DataHead {
            fd: id,
            kind: ServerEvent::CloseForward.code(),
            ext_flags: low16(flags),
            // `int16_t` from `swoole_get_worker_id()`.
            reactor_id: i16::from_ne_bytes(
                u16::try_from(worker & 0xffff)
                    .unwrap_or_default()
                    .to_ne_bytes(),
            ),
            ..DataHead::default()
        });
        return forward(serv, &send);
    }
    let Some(conn) = serv.verified(id) else {
        log::set_last_error(SESSION_NOT_EXIST);
        return false;
    };
    let mut close = SendData::empty(DataHead {
        fd: id,
        kind: ServerEvent::Close.code(),
        ext_flags: low16(flags & (CLOSE_RESET | crate::factory::CLOSE_ABORT)),
        ..DataHead::default()
    });
    let guard = conn.hold_slot();
    if !conn.current_session(id) {
        log::set_last_error(SESSION_NOT_EXIST);
        return false;
    }
    if flags & CLOSE_ACTIVELY != 0 {
        conn.begin_close(crate::CloseReason::Application);
    }
    conn.prevent_connect(id);
    let claimed = !conn.close_worker_claimed();
    let call_close = claimed
        && conn.closed().load(Ordering::Relaxed) == 0
        && state.callbacks.slot(CallbackKind::Close).is_set();
    let duplicate_error = if conn.closing() {
        SESSION_CLOSING
    } else {
        SESSION_CLOSED
    };
    let info = if claimed {
        conn.set_close_worker_claimed(true);
        conn.close_callback_pid()
            .store(std::process::id().cast_signed(), Ordering::Release);
        if flags & CLOSE_ACTIVELY != 0 {
            conn.set_close_actively(true);
        }
        conn.closed().store(1, Ordering::Release);
        conn.set_closing(call_close);
        conn.free_client_cert();
        Some(close_event(conn, id))
    } else {
        None
    };
    drop(guard);
    if !claimed && flags & (CLOSE_RESET | crate::factory::CLOSE_ABORT) == 0 {
        log::set_last_error(duplicate_error);
        return false;
    }
    if call_close && let Some(info) = info {
        state.callbacks.event(EventSlot::Close, serv, &info);
        if swoole_rs_corebase::process::pool::bailout_pending() {
            close.info.ext_flags |= low16(crate::factory::CLOSE_ABORT);
        }
    }
    let Some(conn) = serv.verified(id) else {
        return true;
    };
    if call_close {
        let _guard_slot = conn.hold_slot();
        if !conn.current_session(id) {
            return true;
        }
        conn.set_closing(false);
    }
    let sent = if serv.config().mode_ == crate::Mode::Process {
        crate::process_factory::finish(serv, &close)
    } else {
        conn.socket()
            .is_some_and(|sock| crate::send::close_on_owner(serv, conn, sock, close.info.ext_flags))
    };
    if !sent
        && claimed
        && let Some(conn) = serv.verified(id)
    {
        let _guard_slot = conn.hold_slot();
        if conn.current_session(id) {
            conn.set_close_worker_claimed(false);
            conn.close_callback_pid().store(0, Ordering::Release);
        }
    }
    sent
}

/// `BaseFactory::finish`: send here, or forward data and files to the session's worker.
pub(crate) fn finish(serv: view::Server<'_>, send: &SendData) -> bool {
    let worker = swoole_get_worker_id();
    let here = session(serv.state(), send.info.fd).is_none_or(|(owner, _)| owner == worker);
    if here {
        return crate::send::send_to_connection(serv, send);
    }
    if matches!(
        send.info.event(),
        Some(ServerEvent::SendData | ServerEvent::SendFile)
    ) {
        return forward(serv, send);
    }
    log::warning(
        c"BaseFactory::finish",
        format_args!("unknown event type[{}]", send.info.kind),
    );
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::callbacks::Callback;
    use crate::conn_io::tests::{accepted, closed, queue, session};
    use crate::hybrid::tests::{Call, calls};
    use crate::reactor_entry::RecvData;
    use std::cell::RefCell;
    use swoole_rs_corebase::process::worker_globals::set_current_worker;

    /// An event a callback heard: kind (0 receive, 1 packet, 4 close), fd, reactor,
    /// flags and length.
    type Heard = (u8, c_long, i16, u8, u32);

    thread_local! {
        /// The events this thread's callbacks heard.
        static HEARD: RefCell<Vec<Heard>> = const { RefCell::new(Vec::new()) };
    }

    fn heard() -> Vec<Heard> {
        HEARD.with_borrow_mut(core::mem::take)
    }

    fn on_receive(_: view::Server<'_>, data: &mut RecvData<'_>) {
        let i = data.info();
        HEARD.with_borrow_mut(|h| h.push((i.kind, i.fd, i.reactor_id, i.flags, i.len)));
    }

    fn closing(_: view::Server<'_>, i: &DataHead) {
        HEARD.with_borrow_mut(|h| h.push((4, i.fd, i.reactor_id, i.flags, i.len)));
    }

    /// An event of `len` bytes.
    fn send(fd: c_long, kind: ServerEvent, len: u32) -> SendData<'static> {
        let head = DataHead {
            fd,
            kind: kind.code(),
            ..DataHead::default()
        };
        if len == 0 {
            return SendData::empty(head);
        }
        SendData::new(head, &[b'x'; 16][..len as usize])
    }

    #[test]
    fn dispatch_converts_stream_events_to_their_session() {
        let (live, _clients) = accepted();
        let (serv, conn) = (live.server(), session(&live, 1));
        let listen = low16(live.listener_fd);
        let mut task = send(c_long::from(conn.fd()), ServerEvent::RecvData, 5);
        assert!(dispatch(serv, &mut task, true), "no worker here");
        assert_eq!(
            (task.info.fd, task.info.server_fd),
            (1, listen),
            "session id"
        );
        let mut packet = send(9, ServerEvent::RecvDgram, 5);
        assert!(
            dispatch(serv, &mut packet, false),
            "datagrams need no connection"
        );
        assert_eq!(
            calls(),
            [
                Call::BasePass(1, ServerEvent::RecvData.code(), 5),
                Call::BasePass(9, ServerEvent::RecvDgram.code(), 5)
            ],
            "the bus"
        );

        conn.closed().store(1, Ordering::Relaxed);
        let mut task = send(c_long::from(conn.fd()), ServerEvent::RecvData, 5);
        assert!(!dispatch(serv, &mut task, true), "closed by server");
        conn.active().store(false, Ordering::Relaxed);
        assert!(!dispatch(serv, &mut task, true), "inactive");
        let mut far = send(1 << 20, ServerEvent::Close, 0);
        assert!(!dispatch(serv, &mut far, true), "past max_connection");
        assert_eq!(task.info.fd, c_long::from(conn.fd()), "unconverted");
        assert_eq!(calls(), []);
    }

    #[test]
    fn base_mode_receives_without_the_bus() {
        use swoole_rs_corebase::process::worker_record::WorkerRecord;
        let (live, _clients) = accepted();
        let (serv, state, conn) = (live.server(), live.state(), session(&live, 1));
        state.callbacks.set(Callback::Receive(|s, data| {
            on_receive(s, data);
            Ok(())
        }));
        state.callbacks.set(Callback::Packet(|s, data| {
            on_receive(s, data);
            Ok(())
        }));
        conn.recv_queued_bytes().store(5, Ordering::Relaxed);
        // SAFETY: a worker record is plain data; zero is a fresh one.
        let mut worker: WorkerRecord = unsafe { core::mem::zeroed() };
        // SAFETY: a local record, current until the slot is cleared below.
        unsafe { set_current_worker(&raw mut worker) };
        let mut task = send(c_long::from(conn.fd()), ServerEvent::RecvData, 5);
        task.info.time = 1.5;
        assert!(dispatch(serv, &mut task, true));
        assert!(Worker::from(&worker).is_idle());
        assert_eq!(
            conn.recv_queued_bytes().load(Ordering::Relaxed),
            0,
            "unqueued"
        );
        assert!((conn.last_dispatch_time() - 1.5).abs() < f64::EPSILON);

        // A datagram has no connection to check or update.
        let mut packet = send(9, ServerEvent::RecvDgram, 5);
        assert!(dispatch(serv, &mut packet, true));
        // The worker hears that the payload is the reader's whole buffer.
        let mut whole = send(c_long::from(conn.fd()), ServerEvent::RecvData, 5);
        whole.set_flags(POP_PTR);
        assert!(dispatch(serv, &mut whole, true));
        assert_eq!(
            heard(),
            [
                (ServerEvent::RecvData.code(), 1, 0, DATA_PTR, 5),
                (ServerEvent::RecvDgram.code(), 9, 0, DATA_PTR, 5),
                (ServerEvent::RecvData.code(), 1, 0, DATA_PTR | POP_PTR, 5)
            ]
        );

        // A request limit, or a factory dispatch, takes the bus.
        with_globals(|g| g.max_request.store(1, Ordering::Relaxed));
        let mut task = send(c_long::from(conn.fd()), ServerEvent::RecvData, 5);
        assert!(dispatch(serv, &mut task, true));
        with_globals(|g| g.max_request.store(0, Ordering::Relaxed));
        let mut again = send(c_long::from(conn.fd()), ServerEvent::RecvData, 5);
        assert!(dispatch(serv, &mut again, false));
        // SAFETY: null.
        unsafe { set_current_worker(core::ptr::null_mut()) };
        assert_eq!(heard(), []);
        assert_eq!(
            calls(),
            [Call::BasePass(1, ServerEvent::RecvData.code(), 5); 2]
        );
    }

    #[test]
    fn base_receive_buffer_transfers_inline_and_lends_to_the_bus() {
        use swoole_rs_corebase::buffer::string::OwnedString;
        use swoole_rs_corebase::process::worker_record::WorkerRecord;

        thread_local! {
            static PACKET: RefCell<Option<OwnedString>> = const { RefCell::new(None) };
        }
        fn take(_: view::Server<'_>, recv: &mut RecvData<'_>) {
            assert_eq!(recv.info().flags, DATA_PTR | POP_PTR);
            assert_eq!(recv.info().len, 5);
            assert!(PACKET.replace(recv.take_packet()).is_none());
            assert!(recv.take_packet().is_none());
        }

        let (mut live, _clients) = accepted();
        live.config_mut().mode_ = crate::Mode::Base;
        let serv = live.server();
        let conn = session(&live, 1);
        live.state().callbacks.set(Callback::Receive(|s, data| {
            take(s, data);
            Ok(())
        }));
        let mut buffer = OwnedString::default();
        buffer.alloc(64, None);
        buffer.append(b"first");
        buffer.set_offset(5);
        let original = buffer.view().as_ptr();
        let head = DataHead {
            flags: POP_PTR,
            ..DataHead::default()
        };

        // SAFETY: a zeroed worker is fresh, and is current only for this dispatch.
        let mut worker: WorkerRecord = unsafe { core::mem::zeroed() };
        unsafe { set_current_worker(&raw mut worker) };
        let delivered = crate::reactor_entry::dispatch_buffer(serv, conn, head, &mut buffer);
        unsafe { set_current_worker(core::ptr::null_mut()) };
        assert!(delivered);
        let packet = PACKET.take().unwrap();
        assert_eq!(packet.view().as_ptr(), original);
        assert_eq!(packet.view(), b"first");
        assert!(buffer.is_empty());
        assert_eq!(calls(), []);

        // Without a current worker, the bus receives the bytes and the reader keeps them.
        buffer.append(b"second");
        buffer.set_offset(6);
        let original = buffer.view().as_ptr();
        assert!(crate::reactor_entry::dispatch_buffer(
            serv,
            conn,
            head,
            &mut buffer
        ));
        assert_eq!(
            calls(),
            [Call::BasePass(1, ServerEvent::RecvData.code(), 6)]
        );
        assert_eq!(crate::hybrid::tests::BASE_PAYLOAD.take(), b"second");
        assert_eq!(buffer.view().as_ptr(), original);
        assert_eq!(buffer.view(), b"second");
        assert!(PACKET.take().is_none());
    }

    #[test]
    fn notify_converts_to_the_session() {
        let (live, _clients) = accepted();
        let (serv, conn) = (live.server(), session(&live, 1));
        let mut head = send(c_long::from(conn.fd()), ServerEvent::Connect, 0).info;
        head.flags = 9;
        assert!(notify(serv, &mut head));
        assert_eq!((head.fd, head.flags), (1, 0));
        let listen = low16(live.listener_fd);
        assert_eq!(calls(), [Call::AcceptEvent(1, 5, listen)]);
        conn.closed().store(1, Ordering::Relaxed);
        let mut head = send(c_long::from(conn.fd()), ServerEvent::Connect, 0).info;
        assert!(!notify(serv, &mut head), "closed by server");
        assert_eq!(calls(), []);
    }

    #[test]
    fn end_forwards_foreign_sessions() {
        let (mut live, _clients) = accepted();
        live.config_mut().mode_ = crate::Mode::Base;
        let (serv, conn) = (live.server(), session(&live, 1));
        live.state().session(1).unwrap().set_reactor_bits(1);
        assert!(end(serv, 1, CLOSE_ACTIVELY), "forwarded");
        assert_eq!(
            calls(),
            [Call::Forward(1, ServerEvent::CloseForward.code(), 0)]
        );
        assert!(!conn.close_actively(), "the owner marks it");
        assert!(!end(serv, 99, 0), "no session");
    }

    #[test]
    fn end_closes_once_with_the_callback() {
        let (mut live, _clients) = accepted();
        live.config_mut().mode_ = crate::Mode::Base;
        let serv = live.server();
        live.state().callbacks.set(Callback::Close(closing));
        let one = session(&live, 1);
        assert!(end(serv, 1, CLOSE_ACTIVELY));
        assert!(closed(one));
        assert_eq!(heard(), [(4, 1, -1, 0, 0)], "the server closed it");
        assert!(!end(serv, 1, 0), "gone");

        // Closed but not yet released: a second close stops unless forced or reset.
        let two = session(&live, 2);
        two.closed().store(1, Ordering::Relaxed);
        two.set_close_worker_claimed(true);
        assert!(!end(serv, 2, 0), "already closed");
        assert!(end(serv, 2, CLOSE_RESET), "reset closes now");
        assert!(closed(two));
        assert_eq!(heard(), [], "the callback ran once");
        assert_eq!(calls(), []);
    }

    #[test]
    fn end_queues_the_close_behind_output() {
        let (mut live, _clients) = accepted();
        live.config_mut().mode_ = crate::Mode::Base;
        let (serv, conn) = (live.server(), session(&live, 1));
        queue(conn, b"kept");
        assert!(end(serv, 1, 0));
        assert!(conn.close_queued() && conn.is_active(), "queued");
        conn.set_closing(true);
        assert!(!end(serv, 1, 0), "closing");
        conn.set_closing(false);
        conn.closed().store(0, Ordering::Relaxed);
        conn.set_close_force(true);
        conn.active().store(false, Ordering::Relaxed);
        assert!(!end(serv, 1, 0), "no connection");
        conn.active().store(true, Ordering::Relaxed);
        conn.free_socket(|| {});
        assert!(!end(serv, 1, 0), "no socket");
    }

    #[test]
    fn finish_sends_here_or_forwards() {
        use std::io::Read;
        let (live, [mut client, _]) = accepted();
        let serv = live.server();
        session(&live, 1);
        let data = SendData::new(send(1, ServerEvent::SendData, 3).info, b"abc");
        assert!(finish(serv, &data), "sent here");
        let mut got = [0; 3];
        client.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"abc");
        live.state().session(1).unwrap().set_reactor_bits(1);
        assert!(finish(serv, &data), "forwarded");
        assert!(
            !finish(serv, &send(1, ServerEvent::Close, 0)),
            "unknown event"
        );
        assert_eq!(calls(), [Call::Forward(1, ServerEvent::SendData.code(), 0)]);
    }

    /// onClose sees its connection closing through the session lookup
    /// `$server->exist()` and `close()` use, and writes through its own
    /// reference to the slot; the caller's write after it is still valid.
    #[test]
    fn on_close_reaches_the_record_by_session() {
        let (live, _clients) = accepted();
        let conn = session(&live, 1);
        thread_local! {
            static SEEN: core::cell::Cell<Option<(i64, i16, bool)>> = const { core::cell::Cell::new(None) };
        }
        live.server()
            .set_callback(crate::callbacks::Callback::Close(|serv, info| {
                let conn = serv.by_session(1).unwrap();
                SEEN.set(Some((info.fd, info.reactor_id, conn.closing())));
                conn.set_close_errno(104);
            }));
        assert!(end(live.server(), 1, CLOSE_ACTIVELY));
        assert_eq!(SEEN.get(), Some((1, -1, true)), "closing during onClose");
        assert_eq!((conn.closing(), conn.close_errno()), (false, 104));
    }
}
