//! Server connections, sessions and lookup tables owned and operated by Rust.
use core::cell::Cell;
use core::ffi::{c_int, c_void};
use core::sync::atomic::{
    AtomicBool, AtomicI32, AtomicI64, AtomicU8, AtomicU16, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};
use swoole_rs_corebase::constants::SocketTypeCode;
use swoole_rs_corebase::net_types::SocketAddress;
use swoole_rs_corebase::process::worker_record::WorkerRecord;
use swoole_rs_corebase::reactor::{Heap, OwnedSocket, Socket};
use swoole_rs_corebase::{CellExt, WebSocketStatus};

use crate::reactor_ops::ThreadRecord;
use crate::table::Table;

/// An event worker's task result slot: its whole `EventData`, as words.
pub(crate) type ResultWords =
    [AtomicU32; swoole_rs_corebase::constants::SW_IPC_MAX_SIZE as usize / 4];

/// A shared session-table slot; reactor bits preserve the native reserved bits.
/// Closing and reusing a slot overlaps lookups on other threads, so every field
/// is atomic. The descriptor publishes the identity and reactor bits; verified
/// lookups still validate the connection's identity and active state.
pub struct SessionRecord {
    pub id: AtomicI64,
    pub fd: AtomicI32,
    pub reactor_bits: AtomicU32,
}

// The status was a `#[repr(u8)]` enum in a `Cell`; its atomic keeps the record's layout.
const _: () = assert!(
    size_of::<AtomicU8>() == size_of::<WebSocketStatus>()
        && align_of::<AtomicU8>() == align_of::<WebSocketStatus>(),
    "the WebSocket status keeps its byte"
);

/// `ConnectionRecord::worker_held`'s word: the low 32 bits of the session it
/// counts for, then the count. A slot's session ids differ in those bits unless
/// 2^32 accepts of the server came between them, while one worker still held a
/// charge: a stream would have to outlive four billion connections.
struct WorkerHeld;

impl WorkerHeld {
    /// A reset slot's: session 0, nothing held.
    const EMPTY: u64 = 0;

    /// The low 32 bits of `session_id`, which name it in the word.
    fn tag(session_id: libc::c_long) -> u64 {
        session_id.cast_unsigned() & u64::from(u32::MAX)
    }

    fn pack(session_id: libc::c_long, count: u32) -> u64 {
        (Self::tag(session_id) << 32) | u64::from(count)
    }

    /// The count, whichever session it is for.
    fn count(packed: u64) -> u32 {
        u32::try_from(packed & u64::from(u32::MAX)).unwrap_or(u32::MAX)
    }

    /// The count, if `packed` is `session_id`'s.
    fn of(packed: u64, session_id: libc::c_long) -> Option<u32> {
        (packed >> 32 == Self::tag(session_id)).then(|| Self::count(packed))
    }
}

/// The first request to close a session, independent of later transport policy.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CloseReason {
    Application = 1,
    SocketEvent,
    PeerEof,
    IoError,
    ProtocolError,
    IdleTimeout,
    ServerError,
    WorkerShutdown,
}

/// A connection-table slot's record.
#[derive(Default)]
pub struct ConnectionRecord {
    /// Read by every reactor thread (`is_valid_connection` over the fd range).
    pub active: AtomicBool,
    pub socket_type: Cell<SocketTypeCode>,
    pub fd: Cell<c_int>,
    pub worker_id: AtomicI32,
    /// The event worker that accepted the close notification, identified across restarts.
    close_worker: Cell<Option<(u16, c_int)>>,
    /// The process that started the close callback. A replacement may consume the original message.
    close_callback_pid: AtomicI32,
    /// Positive session while onConnect is unclaimed, negative once delivery is claimed or a close starts. A
    /// stale event cannot claim a successor, even across a descriptor reuse.
    connect_callback: AtomicI64,
    /// One-based index in the owning reactor's pending close list.
    close_wait_index: Cell<usize>,
    close_worker_claimed: Cell<bool>,
    pub session_id: AtomicI64,
    pub ssl: AtomicBool,
    pub ssl_ready: AtomicBool,
    pub overflow: Cell<bool>,
    pub high_watermark: Cell<bool>,
    pub http_upgrade: Cell<bool>,
    pub http2_stream: AtomicBool,
    pub websocket_compression: Cell<bool>,
    close_reason: AtomicU8,
    pub close_actively: AtomicBool,
    pub close_queued: Cell<bool>,
    pub closing: AtomicBool,
    pub close_reset: Cell<bool>,
    pub peer_closed: AtomicBool,
    pub protect: AtomicBool,
    pub close_notify: Cell<bool>,
    pub close_force: AtomicBool,
    pub reactor_id: Cell<u8>,
    pub close_errno: AtomicU16,
    /// Explicit receive pause, independent of the queued-byte throttle timer.
    recv_paused: Cell<bool>,
    recv_shutdown: Cell<bool>,
    pub recv_queued_bytes: AtomicU32,
    /// What the connection's workers hold for it (its HTTP/2 streams, their header
    /// and body state), charged by the worker that holds them and refunded as they
    /// go: in the shared table, so the reactor's admissions count it too (#5704).
    /// Packed with the session it counts for ([`WorkerHeld`]): a charge or refund
    /// for another session changes nothing.
    worker_held: AtomicU64,
    pub send_queued_bytes: AtomicU32,
    pub waiting_time: Cell<u16>,
    pub local_port: Cell<u16>,
    pub local_addr_index: Cell<u16>,
    pub timer: Cell<Option<swoole_rs_corebase::timer_key::Held>>,
    pub info: Cell<SocketAddress>,
    /// Null, a listening slot's port ([`ServerState::hold_port`]) as its plain
    /// address, or a pipe end's pipe with [`NOT_PORT`] set. Private: only this
    /// module's typed setters write it.
    object: Cell<*mut c_void>,
    /// The session socket, which the connection owns from `add` until its close takes
    /// it out and frees it: empty before and after, and on a listening slot. Only the
    /// process that accepted it (the master, or a base worker) reads or takes it.
    socket: Cell<Option<Heap<'static>>>,
    pub connect_time: Cell<f64>,
    pub last_recv_time: AtomicU64,
    pub last_send_time: AtomicU64,
    pub last_dispatch_time: AtomicU64,
    pub uid: AtomicU32,
    /// The `WebSocketStatus` code, which every process sharing the table moves by
    /// compare-and-swap ([`ConnectionRecord::advance`]).
    pub websocket_status: AtomicU8,
    /// The WebSocket message being reassembled: a box only the connection's reactor
    /// makes, takes and frees.
    pub(crate) websocket_buffer:
        Cell<Option<Box<swoole_rs_corebase::buffer::string::StringBuffer>>>,
    pub lock: AtomicU32,
    pub closed: AtomicU32,
    pub server_fd: Cell<c_int>,
}

impl Drop for ConnectionRecord {
    fn drop(&mut self) {
        debug_assert!(
            self.socket.get_mut().is_none(),
            "a session socket outlived its connection"
        );
    }
}

impl ConnectionRecord {
    #[cfg(test)]
    fn connect_callback_claimed(&self) -> bool {
        self.connect_callback.load(Acquire) < 0
    }

    /// A close attempt permanently rules out a later connect event for this session,
    /// including when queueing the close command must be retried.
    fn prevent_connect(&self, session: libc::c_long) {
        _ = self
            .connect_callback
            .compare_exchange(session, -session, AcqRel, Acquire);
    }

    /// Claim this session's connect callback without borrowing mutable slot fields.
    fn claim_connect(&self, session: libc::c_long) -> bool {
        session > 0
            && self.active.load(Acquire)
            && self.closed.load(Acquire) == 0
            && self
                .connect_callback
                .compare_exchange(session, -session, AcqRel, Acquire)
                .is_ok()
    }

    /// [`Connection::pending_bytes`].
    #[inline]
    fn pending_bytes(&self) -> usize {
        self.recv_queued_bytes.load(Relaxed) as usize
            + WorkerHeld::count(self.worker_held.load(Relaxed)) as usize
    }

    /// [`Connection::open_session`].
    #[inline]
    fn open_session(&self, session_id: libc::c_long) {
        self.session_id.store(session_id, Relaxed);
        self.connect_callback.store(session_id, Release);
        self.worker_held
            .store(WorkerHeld::pack(session_id, 0), Relaxed);
    }

    /// [`Connection::charge_worker`]. Relaxed: the count publishes no other memory,
    /// and each change is one atomic step, so it stays exact; a concurrent charge seen
    /// late errs by at most that charge.
    #[inline]
    fn charge_worker(
        &self,
        session_id: libc::c_long,
        budget: swoole_rs_corebase::buffer::Budget,
        more: usize,
    ) -> bool {
        let Ok(more) = u32::try_from(more) else {
            return false;
        };
        let queued = self.recv_queued_bytes.load(Relaxed) as usize;
        self.worker_held
            .try_update(Relaxed, Relaxed, |packed| {
                let held = WorkerHeld::of(packed, session_id)?;
                budget
                    .admits(held as usize + queued, more as usize)
                    .then(|| Some(WorkerHeld::pack(session_id, held.checked_add(more)?)))
                    .flatten()
            })
            .is_ok()
    }

    /// [`Connection::refund_worker`].
    #[inline]
    fn refund_worker(&self, session_id: libc::c_long, less: usize) {
        let less = u32::try_from(less).unwrap_or(u32::MAX);
        _ = self.worker_held.try_update(Relaxed, Relaxed, |packed| {
            let held = WorkerHeld::of(packed, session_id)?;
            Some(WorkerHeld::pack(session_id, held.saturating_sub(less)))
        });
    }

    /// Whether the slot holds a connection (`active`), whose fields `add` published.
    #[must_use]
    #[inline]
    pub fn is_active(&self) -> bool {
        self.active.load(Acquire)
    }

    /// Upstream's `memset` of the slot from `socket_type` up to `closed`: every field
    /// but `active`, `closed`, `lock` and `server_fd` back to its zero value.
    fn clear(&self) {
        debug_assert!(
            self.socket.get().is_none(),
            "only an empty socket slot can be reset"
        );
        self.socket_type.set(SocketTypeCode::default());
        self.fd.set(0);
        self.worker_id.store(0, Relaxed);
        self.close_reason.store(0, Relaxed);
        self.close_worker.set(None);
        self.close_callback_pid.store(0, Relaxed);
        self.connect_callback.store(0, Relaxed);
        self.close_wait_index.set(0);
        self.session_id.store(0, Relaxed);
        for flag in [
            &self.overflow,
            &self.high_watermark,
            &self.http_upgrade,
            &self.websocket_compression,
            &self.close_queued,
            &self.close_reset,
            &self.recv_paused,
            &self.recv_shutdown,
            &self.close_worker_claimed,
            &self.close_notify,
        ] {
            flag.set(false);
        }
        for flag in [
            &self.http2_stream,
            &self.ssl,
            &self.ssl_ready,
            &self.closing,
            &self.protect,
            &self.close_force,
            &self.close_actively,
            &self.peer_closed,
        ] {
            flag.store(false, Relaxed);
        }
        self.reactor_id.set(0);
        self.close_errno.store(0, Relaxed);
        self.recv_queued_bytes.store(0, Relaxed);
        self.worker_held.store(WorkerHeld::EMPTY, Relaxed);
        self.send_queued_bytes.store(0, Relaxed);
        self.waiting_time.set(0);
        self.local_port.set(0);
        self.local_addr_index.set(0);
        self.timer.set(None);
        self.info.set(SocketAddress::default());
        self.object.set(core::ptr::null_mut());

        self.connect_time.set(0.0);
        self.uid.store(0, Relaxed);
        self.websocket_status
            .store(WebSocketStatus::None.code(), Relaxed);
        self.websocket_buffer.set(None);
        for time in [
            &self.last_recv_time,
            &self.last_send_time,
            &self.last_dispatch_time,
        ] {
            time.store(0, Relaxed);
        }
    }

    /// The stored WebSocket status.
    fn status(&self) -> WebSocketStatus {
        WebSocketStatus::from_code(self.websocket_status.load(Acquire))
    }

    /// Moves the WebSocket state from `from` (whatever it is, for `None`) to `to`, and
    /// whether it did: a handle moves only the state it was read in, which another
    /// process (a worker's `disconnect`) may have moved since.
    fn advance(&self, from: Option<WebSocketStatus>, to: WebSocketStatus) -> bool {
        let Some(from) = from else {
            self.websocket_status.store(to.code(), Release);
            return true;
        };
        self.websocket_status
            .compare_exchange(from.code(), to.code(), AcqRel, Acquire)
            .is_ok()
    }
}

/// A worker's client certificate slot: the session it was stored for, and its bytes.
type ClientCert = Option<(libc::c_long, Box<[u8]>)>;

thread_local! {
    /// The client certificates this worker stored (`OP_STORE_CLIENT_CERT`), by
    /// connection fd, each with its session. Upstream keeps a pointer and the storing
    /// worker's pid in the shared connection record; a worker-local table names only
    /// this worker's own allocations, and a later session on the fd replaces a
    /// certificate whose close went to another worker.
    static CLIENT_CERTS: Cell<Vec<ClientCert>> = const { Cell::new(Vec::new()) };
}

/// The top address bit: set on every slot object but a port.
const NOT_PORT: usize = 1 << (usize::BITS - 1);

/// A slot of a shared table, borrowed for `'a` and read and written one field at a
/// time: every field is a cell or an atomic, so two handles to one slot share it and
/// never make a `&mut` (#3554). The server's own synchronization orders the writes,
/// as it orders native code's.
#[repr(transparent)]
pub struct Slot<'a, T> {
    record: &'a T,
}

/// A connection-table slot.
pub type Connection<'a> = Slot<'a, ConnectionRecord>;
/// A worker's certificate copy is tagged with the event's original identity.
pub(crate) fn store_session_cert(fd: c_int, session: libc::c_long, cert: &[u8]) {
    let Ok(fd) = usize::try_from(fd) else { return };
    CLIENT_CERTS.with(|cell| {
        cell.with_taken(|held| {
            if held.len() <= fd {
                held.resize_with(fd + 1, || None);
            }
            if let Some(slot) = held.get_mut(fd) {
                *slot = Some((session, cert.into()));
            }
        });
    });
}

/// A session-table slot.
pub type Session<'a> = Slot<'a, SessionRecord>;

impl<T> Clone for Slot<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Slot<'_, T> {}

impl<'a, T> From<&'a T> for Slot<'a, T> {
    fn from(record: &'a T) -> Self {
        Self { record }
    }
}

impl<'a, T> From<&'a mut T> for Slot<'a, T> {
    /// The record a unique borrow keeps live for `'a`.
    fn from(record: &'a mut T) -> Self {
        Self { record }
    }
}

impl<T> Slot<'_, T> {
    /// The table's own pointer to the slot.
    #[must_use]
    pub fn as_ptr(self) -> *mut T {
        core::ptr::from_ref(self.record).cast_mut()
    }
}

/// A getter and a setter for a cell or atomic field, or a reference to an atomic.
macro_rules! field {
    (@[$($vis:tt)*] $get:ident = $field:ident, $set:ident: $ty:ty) => {
        #[must_use]
        #[inline]
        $($vis)* fn $get(self) -> $ty {
            self.record.$field.get()
        }

        #[inline]
        $($vis)* fn $set(self, value: $ty) {
            self.record.$field.set(value);
        }
    };
    (private $field:ident, $set:ident: $ty:ty) => {
        field!(@[] $field = $field, $set: $ty);
    };
    ($field:ident, $set:ident: $ty:ty) => {
        field!(@[pub] $field = $field, $set: $ty);
    };
    (atomic $field:ident, $set:ident: $ty:ty, $load:ident, $store:ident) => {
        #[must_use]
        #[inline]
        pub fn $field(self) -> $ty {
            self.record.$field.load($load)
        }

        #[inline]
        pub fn $set(self, value: $ty) {
            self.record.$field.store(value, $store);
        }
    };
    (float $field:ident, $set:ident) => {
        #[must_use]
        #[inline]
        pub fn $field(self) -> f64 {
            f64::from_bits(self.record.$field.load(Relaxed))
        }

        #[inline]
        pub fn $set(self, value: f64) {
            self.record.$field.store(value.to_bits(), Relaxed);
        }
    };
    (atomic $field:ident: $ty:ty) => {
        #[must_use]
        #[inline]
        pub fn $field(self) -> &'a $ty {
            &self.record.$field
        }
    };
}

/// A connection's place in the WebSocket upgrade ([`Connection::websocket`]).
pub enum WebSocket<'a> {
    /// No upgrade (`STATUS_NONE`).
    Http,
    /// An upgrade request parsed, its handshake not begun (`STATUS_CONNECTION`).
    Requested(Requested<'a>),
    /// Its handshake running, until the response goes (`STATUS_HANDSHAKE`): what it
    /// receives is still read as HTTP.
    Handshaking(Handshaking<'a>),
    /// The 101 sent: what it receives is frames (`STATUS_ACTIVE`).
    Open(Open<'a>),
    /// `disconnect` sent its close frame (`STATUS_CLOSING`); a frame read before it
    /// was marked may still be in flight.
    Closing(Closing<'a>),
    /// Its handshake was answered with another status (`STATUS_HANDSHAKE_FAILED`).
    Failed,
}

/// A connection whose upgrade request was parsed: it can only begin its handshake.
pub struct Requested<'a>(&'a ConnectionRecord);

/// A connection whose handshake is running: it can only complete or fail it.
pub struct Handshaking<'a>(&'a ConnectionRecord);

/// A connection `disconnect` is closing: the peer's close frame answers it.
pub struct Closing<'a>(&'a ConnectionRecord);

impl Closing<'_> {
    /// The peer answered the close frame.
    pub fn answered(self) {
        self.0
            .advance(Some(WebSocketStatus::Closing), WebSocketStatus::None);
    }
}

/// An open WebSocket connection: the only one with frames.
#[derive(Clone, Copy)]
pub struct Open<'a>(&'a ConnectionRecord);

impl<'a> Requested<'a> {
    /// `onHandshake`, or the default handshake, begins; `None` if the connection
    /// moved on first, whose response then opens nothing.
    #[expect(
        clippy::must_use_candidate,
        reason = "a transition, made for its effect"
    )]
    pub fn handshake(self) -> Option<Handshaking<'a>> {
        let won = self.0.advance(
            Some(WebSocketStatus::Connection),
            WebSocketStatus::Handshake,
        );
        won.then_some(Handshaking(self.0))
    }
}

impl<'a> Handshaking<'a> {
    /// The 101 goes next: the client may send frames as soon as it is on the wire, so
    /// they are read from here on (upstream 7bd6134c4).
    /// `None` if a `disconnect` moved it first.
    #[expect(
        clippy::must_use_candidate,
        reason = "a transition, made for its effect"
    )]
    pub fn open(self) -> Option<Open<'a>> {
        let won = self
            .0
            .advance(Some(WebSocketStatus::Handshake), WebSocketStatus::Active);
        won.then_some(Open(self.0))
    }

    /// The handshake was answered with another status.
    pub fn fail(self) {
        self.0.advance(
            Some(WebSocketStatus::Handshake),
            WebSocketStatus::HandshakeFailed,
        );
    }
}

impl Open<'_> {
    /// The fragmented message being reassembled, taken out while a frame works on it.
    #[must_use]
    pub fn take_fragment(self) -> Option<Box<swoole_rs_corebase::buffer::string::StringBuffer>> {
        self.0.websocket_buffer.take()
    }

    /// The connection reassembles `buffer`, which must hold none (one it held is
    /// freed).
    pub fn keep_fragment(self, buffer: Box<swoole_rs_corebase::buffer::string::StringBuffer>) {
        if let Some(mut held) = self.0.websocket_buffer.replace(Some(buffer)) {
            held.dispose();
        }
    }
}

impl Session<'_> {
    field!(atomic id, set_id: libc::c_long, Relaxed, Relaxed);
    field!(atomic fd, set_fd: c_int, Acquire, Release);
    field!(atomic reactor_bits, set_reactor_bits: u32, Relaxed, Relaxed);
}

/// A read on `own` frees its HTTP request (dispatched, or its connection closed):
/// the charge comes off `own`, the read's own socket, which a callback closing the
/// connection can't hand to a successor the way it hands the slot.
#[inline]
pub fn free_http_request(
    own: swoole_rs_corebase::reactor::Socket<'_>,
    request: Option<Box<swoole_rs_http::HttpRequest>>,
) {
    swoole_rs_http::request_free(request);
    own.edit(swoole_rs_corebase::reactor::SocketFields::release_request);
}

/// Pins a connection generation while copying metadata or changing worker state.
pub(crate) struct SlotGuard<'a>(&'a AtomicU32);

impl Drop for SlotGuard<'_> {
    fn drop(&mut self) {
        self.0.store(0, Release);
    }
}

impl<'a> Connection<'a> {
    /// Hold only across native metadata access, never across callbacks, IPC or transport cleanup.
    #[inline]
    pub(crate) fn hold_slot(self) -> SlotGuard<'a> {
        let lock = self.lock();
        // Most owner operations find no concurrent query. Only contention needs
        // the CPU-dependent spin/backoff policy; both paths acquire the same lock.
        if lock.compare_exchange(0, 1, Acquire, Relaxed).is_err() {
            swoole_rs_corebase::utilities::swr_v1_utils_spinlock(
                Some(lock),
                u32::from(swoole_rs_corebase::swr_v1_core_cpu_num()),
                1024,
            );
        }
        SlotGuard(lock)
    }

    /// Revalidate while holding the slot lock; an optimistic lookup does not pin it.
    #[must_use]
    pub(crate) fn current_session(self, session_id: libc::c_long) -> bool {
        self.is_active() && self.session_id() == session_id
    }

    /// On the owning reactor, revalidate a receive after user code before consulting
    /// its pause state or processing more buffered input. Reuse cannot replace its
    /// generation or transport while the slot is locked.
    #[must_use]
    pub fn read_callback_live(self, session_id: libc::c_long, socket: Socket<'_>) -> bool {
        let _guard = self.hold_slot();
        self.current_session(session_id)
            && !self.close_requested()
            && !self.close_queued()
            && !self.close_reset()
            && self
                .socket()
                .is_some_and(|own| own.as_ptr() == socket.as_ptr())
    }

    /// Publish a cause for this generation. Worker and owner may arrive in either order.
    pub fn begin_close(self, reason: CloseReason) {
        _ = self
            .record
            .close_reason
            .compare_exchange(0, reason as u8, AcqRel, Acquire);
    }

    /// Apply a worker's CLOSE policy on its transport owner. Reset also discards queued output.
    pub(crate) fn apply_close_flags(self, flags: u16) {
        let flags = i32::from(flags);
        if flags & crate::factory::CLOSE_RESET != 0 {
            self.set_close_reset(true);
        }
        if flags & (crate::factory::CLOSE_ABORT | crate::factory::CLOSE_RESET) != 0 {
            self.set_close_force(true);
        }
    }

    /// Whether this cause won the first close request.
    #[must_use]
    pub fn first_close_is(self, reason: CloseReason) -> bool {
        self.record.close_reason.load(Acquire) == reason as u8
    }

    /// A close was requested, including the interval before physical release.
    #[must_use]
    pub fn close_requested(self) -> bool {
        self.closed().load(Acquire) != 0
            || self.closing()
            || self.close_actively()
            || self.close_force()
            || self.peer_closed()
    }

    /// Resets the slot for a new connection: every field but `active`, `closed`, `lock` and
    /// `server_fd` back to zero, as `Server::add_connection`'s `memset`.
    pub(crate) fn clear(self) {
        self.record.clear();
    }

    field!(socket_type, set_socket_type: SocketTypeCode);
    field!(@[pub(crate)] close_wait_index = close_wait_index, set_close_wait_index: usize);
    field!(atomic close_callback_pid: AtomicI32);
    field!(fd, set_fd: c_int);
    field!(atomic worker_id, set_worker_id: c_int, Relaxed, Relaxed);
    field!(@[pub(crate)] close_worker = close_worker, set_close_worker: Option<(u16, c_int)>);
    field!(atomic session_id, set_session_id: libc::c_long, Relaxed, Relaxed);
    field!(atomic ssl, set_ssl: bool, Relaxed, Relaxed);
    field!(atomic ssl_ready, set_ssl_ready: bool, Relaxed, Relaxed);
    field!(overflow, set_overflow: bool);
    field!(high_watermark, set_high_watermark: bool);
    field!(http_upgrade, set_http_upgrade: bool);
    field!(atomic http2_stream, set_http2_stream: bool, Relaxed, Relaxed);
    field!(websocket_compression, set_websocket_compression: bool);
    field!(atomic close_actively, set_close_actively: bool, Relaxed, Relaxed);
    field!(close_queued, set_close_queued: bool);
    field!(atomic closing, set_closing: bool, Relaxed, Relaxed);
    field!(close_reset, set_close_reset: bool);
    field!(atomic peer_closed, set_peer_closed: bool, Relaxed, Relaxed);
    field!(recv_paused, set_recv_paused: bool);
    field!(recv_shutdown, set_recv_shutdown: bool);
    field!(@[pub(crate)] close_worker_claimed = close_worker_claimed, set_close_worker_claimed: bool);
    field!(atomic protect, set_protect: bool, Relaxed, Relaxed);
    field!(close_notify, set_close_notify: bool);
    field!(atomic close_force, set_close_force: bool, Relaxed, Relaxed);
    field!(reactor_id, set_reactor_id: u8);
    field!(atomic close_errno, set_close_errno: u16, Relaxed, Relaxed);
    field!(atomic send_queued_bytes, set_send_queued_bytes: u32, Relaxed, Relaxed);
    field!(waiting_time, set_waiting_time: u16);
    field!(local_port, set_local_port: u16);
    field!(local_addr_index, set_local_addr_index: u16);
    field!(timer, set_timer: Option<swoole_rs_corebase::timer_key::Held>);
    field!(info, set_info: SocketAddress);
    field!(private object, set_object: *mut c_void);
    field!(connect_time, set_connect_time: f64);
    field!(float last_recv_time, set_last_recv_time);
    field!(float last_send_time, set_last_send_time);
    field!(float last_dispatch_time, set_last_dispatch_time);
    field!(atomic uid, set_uid: u32, Relaxed, Relaxed);

    /// The connection's socket, if it holds one.
    #[must_use]
    #[inline]
    pub fn socket(self) -> Option<Heap<'a>> {
        self.record.socket.get()
    }

    /// The empty connection slot takes ownership of the accepted socket.
    pub(crate) fn hold_socket(self, socket: OwnedSocket) {
        if self.record.socket.get().is_some() {
            swoole_rs_corebase::fatal("a connection already owns its socket");
        }
        self.record.socket.set(Some(socket.leak()));
    }

    /// `delete conn->socket`: the connection's socket, which it no longer holds, freed.
    /// The one free of a connection's socket: [`crate::conn_io::close_connection`], on
    /// the thread whose reactor runs the connection, and the DTLS accept that failed
    /// before the connection reached a reactor. `emptied` runs once the slot names no
    /// socket and before its fd is closed, which may hand the fd, and so the slot, to
    /// another thread's accept.
    pub(crate) fn free_socket(self, emptied: impl FnOnce()) {
        let socket = self.record.socket.take().map(|socket| {
            // SAFETY: what still holds a handle the slot lent, and why none is used after:
            // - the slot: from here it names nothing, so `socket()` lends no more;
            // - the reactor's registry: the free deletes the record from it first
            //   (`OwnedSocket::into_box`), and ends the process if another reactor names it;
            // - the handler running the close (its `Event::socket` and the handle it passed
            //   to `close_connection`): every caller returns, or moves to another fd, once
            //   the close returns, and the reactor's flush close is under its own contract;
            // - timers: a connection's idle and resume timers keep its fd, not its socket,
            //   and the close deletes the one the slot holds;
            // - other threads: only the connection's reactor (or base worker) closes it.
            //   Other reactor threads, the heartbeat thread and admin listings read a
            //   socket after checking `is_active`, which the close clears first; this is
            //   upstream's unsynchronized `conn->socket` read, which the types don't cover.
            unsafe { OwnedSocket::from_socket(*socket) }
        });
        emptied();
        swoole_rs_corebase::tls::upstream::socket_free(socket);
    }

    /// The WebSocket message being reassembled, taken out of the connection.
    pub(crate) fn take_websocket_buffer(
        self,
    ) -> Option<Box<swoole_rs_corebase::buffer::string::StringBuffer>> {
        self.record.websocket_buffer.take()
    }

    /// The stored WebSocket status, as `getClientInfo` reports it. Routing and
    /// dispatch read [`Self::websocket`].
    #[must_use]
    pub fn websocket_status(self) -> WebSocketStatus {
        self.record.status()
    }

    /// Where the connection is in the WebSocket upgrade, read once: a handle per
    /// state, carrying only what that state allows.
    #[must_use]
    #[inline]
    pub fn websocket(self) -> WebSocket<'a> {
        let record = self.record;
        match record.status() {
            WebSocketStatus::None => WebSocket::Http,
            WebSocketStatus::Connection => WebSocket::Requested(Requested(record)),
            WebSocketStatus::Handshake => WebSocket::Handshaking(Handshaking(record)),
            WebSocketStatus::Active => WebSocket::Open(Open(record)),
            WebSocketStatus::Closing => WebSocket::Closing(Closing(record)),
            WebSocketStatus::HandshakeFailed => WebSocket::Failed,
        }
    }

    /// An upgrade request was parsed on a WebSocket port: its handshake comes next.
    #[expect(
        clippy::must_use_candidate,
        reason = "a transition, made for its effect"
    )]
    pub fn websocket_requested(self) -> Requested<'a> {
        self.record.advance(None, WebSocketStatus::Connection);
        Requested(self.record)
    }

    /// `disconnect` sent the close frame.
    pub fn websocket_closing(self) {
        self.record.advance(None, WebSocketStatus::Closing);
    }

    #[cfg(test)]
    pub(crate) fn connect_callback_claimed(self) -> bool {
        self.record.connect_callback_claimed()
    }

    /// Prevent a late connect notification once closing has started.
    pub(crate) fn prevent_connect(self, session: libc::c_long) {
        self.record.prevent_connect(session);
    }

    /// Claim the connect event once, with the event's generation.
    pub(crate) fn claim_connect(self, session: libc::c_long) -> bool {
        self.record.claim_connect(session)
    }

    /// `OP_STORE_CLIENT_CERT`: `cert` is the connection's client certificate, which
    /// only this worker reads and frees.
    pub fn store_client_cert(self, cert: &[u8]) {
        store_session_cert(self.fd(), self.session_id(), cert);
    }

    /// `OP_FREE_CLIENT_CERT`: frees the certificate this worker stored for the
    /// connection, if any.
    pub fn free_client_cert(self) {
        self.client_cert(Option::take);
    }

    /// A late CLOSE has only its retired session id; never remove a replacement's certificate.
    pub(crate) fn free_retired_client_cert(session_id: libc::c_long) {
        CLIENT_CERTS.with(|cell| {
            cell.with_taken(|held| {
                for slot in held {
                    if slot.as_ref().is_some_and(|(id, _)| *id == session_id) {
                        *slot = None;
                        break;
                    }
                }
            });
        });
    }

    /// `f` over the certificate slot this worker keeps for the connection's fd, which
    /// holds a certificate only when it was stored for this session.
    fn client_cert<R>(self, f: impl FnOnce(&mut ClientCert) -> Option<R>) -> Option<R> {
        let fd = usize::try_from(self.fd()).ok()?;
        CLIENT_CERTS.with(|cell| {
            cell.with_taken(|held| {
                held.get_mut(fd)
                    .filter(|slot| {
                        slot.as_ref()
                            .is_some_and(|(session, _)| *session == self.session_id())
                    })
                    .and_then(f)
            })
        })
    }
    field!(server_fd, set_server_fd: c_int);

    /// `(ListenPort *) conn->object`: the port a listening slot holds
    /// ([`ServerState::hold_port`]), or `None` on any other slot.
    #[must_use]
    #[inline]
    pub fn port(self) -> Option<crate::view::Port<'a>> {
        let raw = self.object();
        if raw.addr().cast_signed() <= 0 {
            return None;
        }
        // SAFETY: a positive object is a port: everything else is null or has
        // `NOT_PORT` set, and only `hold_port` stores one, from the port list of the
        // server whose table holds the slot. The server frees its ports only with that table, so
        // the port lives as long as the slot's borrow.
        unsafe { raw.cast::<crate::port_config::PortConfig>().as_ref() }
            .map(crate::view::Port::from)
    }

    /// The HTTP request the session's socket holds (upstream's `conn->object`), no
    /// longer held, or `None`.
    #[must_use]
    #[inline]
    pub fn take_http_request(self) -> Option<Box<swoole_rs_http::HttpRequest>> {
        self.socket()?
            .edit(swoole_rs_corebase::reactor::SocketFields::take_owner)
    }

    /// The session's socket holds `request` until [`Self::take_http_request`]; without
    /// a socket, it is freed. Its footprint counts against the connection's budget
    /// until it is [released](Self::release_http_request), a read having it out too.
    #[inline]
    pub fn hold_http_request(self, request: Box<swoole_rs_http::HttpRequest>) {
        let Some(socket) = self.socket() else {
            return swoole_rs_http::request_free(Some(request));
        };
        // A session socket holds nothing else.
        let replaced = socket.edit(|socket| socket.hold_request(request));
        if let Some(Ok(old)) = replaced.map(Box::<dyn core::any::Any>::downcast) {
            swoole_rs_http::request_free(Some(old));
        }
    }

    /// The connection's HTTP request is gone, freed with the connection's own close:
    /// its budget no longer counts it. A read frees its request through
    /// [`free_http_request`] on its own socket, never through the slot.
    #[inline]
    pub fn release_http_request(self) {
        if let Some(socket) = self.socket() {
            socket.edit(swoole_rs_corebase::reactor::SocketFields::release_request);
        }
    }

    /// The end of a read on `own`: the connection keeps `request` for its next read,
    /// unless `own` left the reactor. A callback may have closed the connection and an
    /// accept given the slot to a successor; then the request is freed and its charge
    /// comes off `own`, not off whatever socket the slot holds now.
    #[inline]
    pub fn settle_http_request(
        self,
        own: swoole_rs_corebase::reactor::Socket<'_>,
        request: Box<swoole_rs_http::HttpRequest>,
    ) {
        if own.read(swoole_rs_corebase::reactor::SocketFields::has_left_reactor) {
            free_http_request(own, Some(request));
        } else {
            self.hold_http_request(request);
        }
    }

    /// What the connection holds outside its socket: the bytes dispatched to workers
    /// and not yet consumed (`recv_queued_bytes`), and what its workers hold for it.
    /// Each admission against its budget counts it beside the socket's own (#5704).
    #[inline]
    #[must_use]
    pub fn pending_bytes(self) -> usize {
        self.record.pending_bytes()
    }

    /// `session_id`'s connection from now on: its session, and nothing its workers
    /// hold for it yet. A charge or refund for an earlier session of the slot fails.
    pub fn open_session(self, session_id: libc::c_long) {
        self.record.open_session(session_id);
    }

    /// Whether `budget` admits `more` bytes a worker holds for `session_id`'s
    /// connection beside what it already holds outside its socket; if so, the charge
    /// is made, and the worker [refunds](Self::refund_worker) it when it lets them go.
    /// Only while the slot is still that session's, in the same atomic step: a close
    /// and an accept of the slot for another session in between make it fail.
    #[must_use]
    pub fn charge_worker(
        self,
        session_id: libc::c_long,
        budget: swoole_rs_corebase::buffer::Budget,
        more: usize,
    ) -> bool {
        self.record.charge_worker(session_id, budget, more)
    }

    /// A worker lets `less` bytes it charged for `session_id`'s connection go:
    /// nothing when the slot is another session's now, whose count starts from zero.
    pub fn refund_worker(self, session_id: libc::c_long, less: usize) {
        self.record.refund_worker(session_id, less);
    }

    /// `Server::store_pipe_fd`: a pipe end's slot names its pipe, which nothing reads
    /// back as a port. An address with the top bit set, which no user-space pointer
    /// has, is not kept.
    pub(crate) fn set_pipe(self, pipe: *mut c_void) {
        let kept = pipe.addr().cast_signed() >= 0;
        self.set_object(if kept {
            pipe.map_addr(|a| a | NOT_PORT)
        } else {
            core::ptr::null_mut()
        });
    }

    /// The pipe [`Self::set_pipe`] stored, for tests.
    #[cfg(test)]
    pub(crate) fn pipe(self) -> Option<*mut c_void> {
        let raw = self.object();
        (raw.addr().cast_signed() < 0).then(|| raw.map_addr(|a| a & !NOT_PORT))
    }

    /// `conn->object = nullptr`.
    pub fn clear_object(self) {
        self.set_object(core::ptr::null_mut());
    }

    field!(atomic active: AtomicBool);
    field!(atomic recv_queued_bytes: AtomicU32);
    field!(atomic lock: AtomicU32);
    field!(atomic closed: AtomicU32);

    /// Whether the slot holds a connection (`active`), whose fields `add` published.
    #[must_use]
    #[inline]
    pub fn is_active(self) -> bool {
        self.active().load(Acquire)
    }

    /// A reactor event over the connection's socket, as the reactor would deliver it.
    #[must_use]
    pub fn event(self, reactor_id: i16, fd_type: c_int) -> swoole_rs_corebase::reactor::Event {
        swoole_rs_corebase::reactor::Event::of(self.fd(), reactor_id, fd_type, self.socket())
    }

    /// `f` over the client certificate this worker stored for the connection
    /// (`OP_STORE_CLIENT_CERT`), or `None` when this worker stored none.
    pub fn with_client_cert<R>(self, f: impl FnOnce(&[u8]) -> R) -> Option<R> {
        self.client_cert(|slot| slot.as_ref().map(|(_, cert)| f(cert)))
    }
}

/// Server-private shared table loans and bounds. The arena owns the underlying shared mappings.
///
/// Setup writes the tables through `&`: every field it writes is a cell (a [`Table`] is
/// one), written while the master is the server's only thread. Each [`Table`] is mapped
/// once through `&`, and only [`Self::unmap`], through `&mut`, unmaps them, so nothing
/// lent out of one outlives its mapping.
pub struct ServerTables {
    /// `max_connection` of them.
    connection_list: Table<ConnectionRecord>,
    /// `SW_SESSION_LIST_SIZE` of them.
    session_list: Table<SessionRecord>,
    /// `worker_num` of them.
    pub(crate) workers: Table<WorkerRecord>,
    /// One per added user worker.
    pub(crate) user_workers: Table<WorkerRecord>,
    /// Each event worker's result slot, which its tasks' results fill.
    pub(crate) task_results: Table<ResultWords>,
    /// Base mode's server connection counts (`gs->connection_nums`): one per worker.
    pub(crate) connection_nums: Table<AtomicU32>,
    /// How many connection slots the server has. Private: [`Self::set_max_connection`]
    /// changes it only while the list is unmapped.
    max_connection: Cell<u32>,
    /// Armed when accepting runs out of fds and cleared by its callback, at runtime.
    pub enable_accept_timer: swoole_rs_corebase::timer_key::AtomicHeld,
    pub reactor_pipe_num: Cell<u16>,
    /// `ReactorThread[]`: the array [`Self::install_reactor_threads`] gave, until
    /// [`Self::take_reactor_threads`].
    reactor_threads: core::cell::OnceCell<Box<[ThreadRecord]>>,
    /// `&Server::message_bus`, whose `MessageBus` starts with its Rust bus: the
    /// one `swr_v1_server_new` made, which the tables own.
    pub(crate) message_bus: Option<Box<crate::reactor_ops::PoolBus>>,
}

impl ServerTables {
    /// `max_connection`: how many connection slots the server has, or will have.
    #[must_use]
    pub fn max_connection(&self) -> u32 {
        self.max_connection.get()
    }

    /// `max_connection = value`, while the connection list is unmapped: whether it
    /// changed.
    pub(crate) fn set_max_connection(&self, value: u32) -> bool {
        let unmapped = !self.connections_mapped();
        if unmapped {
            self.max_connection.set(value);
        }
        unmapped
    }

    /// Whether a factory has mapped the connection list.
    pub(crate) fn connections_mapped(&self) -> bool {
        !self.connection_list.is_null()
    }

    /// Whether `Server::create` has mapped the session list.
    pub(crate) fn sessions_mapped(&self) -> bool {
        !self.session_list.is_null()
    }

    /// `connection_list = list`: a factory's `max_connection` zeroed records. A list
    /// already mapped stays, as its slots may be lent, and `list` is unmapped.
    pub(crate) fn map_connections(&self, mut list: Table<ConnectionRecord>) {
        list.truncate(self.max_connection() as usize);
        self.connection_list.fill(list);
    }

    /// `session_list = list`: `SW_SESSION_LIST_SIZE` zeroed records, as
    /// [`Self::map_connections`].
    pub(crate) fn map_sessions(&self, list: Table<SessionRecord>) {
        self.session_list.fill(list);
    }

    /// `session_list`'s `SharedMemory::protect(flags)`.
    pub(crate) fn protect_sessions(&self, flags: c_int) -> std::io::Result<()> {
        self.session_list.protect(flags)
    }

    /// `sw_shm_free` of each table: exclusive access means nothing lent out of one is
    /// still borrowed.
    pub(crate) fn unmap(&mut self) {
        self.connection_list.free();
        self.session_list.free();
        self.workers.free();
        self.user_workers.free();
        self.task_results.free();
        self.connection_nums.free();
    }

    /// The connection slots, `max_connection` of them (as many as every factory maps),
    /// or none before they're mapped. Index it with `get`, so every fd lookup is
    /// bounded by the table's own length.
    pub(crate) fn connections(&self) -> &[ConnectionRecord] {
        self.connection_list.records()
    }

    /// The slot of `fd`, or `None` when `fd` is outside the table.
    pub(crate) fn connection_at(&self, fd: c_int) -> Option<Connection<'_>> {
        Some(self.connections().get(usize::try_from(fd).ok()?)?.into())
    }

    /// Resets `fd`'s slot for reuse: every field but `active`, `closed`, `lock` and
    /// `server_fd` back to zero, as upstream's `memset` up to `closed`.
    pub(crate) fn reset_connection(&self, fd: c_int) {
        if let Some(conn) = self.connection_at(fd) {
            conn.clear();
        }
    }

    /// Session slot `index` (below `SW_SESSION_LIST_SIZE`), or none before the table is
    /// mapped (or past a unit test's smaller table).
    pub(crate) fn session_slot(&self, index: usize) -> Option<&SessionRecord> {
        self.session_list.records().get(index)
    }
}

impl ServerTables {
    /// `reactor_threads = threads`: the tables keep the array until
    /// [`Self::take_reactor_threads`]. A factory makes one per create, which its
    /// destroy takes, so a second is a bug, which aborts.
    pub(crate) fn install_reactor_threads(&self, threads: Box<[ThreadRecord]>) {
        if u16::try_from(threads.len()).is_err() {
            swoole_rs_corebase::fatal("more reactor threads than a reactor id counts");
        }
        if self.reactor_threads.set(threads).is_err() {
            swoole_rs_corebase::fatal("a server's reactor threads made twice");
        }
    }

    /// `delete[] reactor_threads`'s array, to drop: the tables forget it. Exclusive
    /// access means no record lent by [`Self::reactor_thread`] is still borrowed.
    pub(crate) fn take_reactor_threads(&mut self) -> Option<Box<[ThreadRecord]>> {
        self.reactor_threads.take()
    }

    /// `serv->get_thread(id)`: reactor thread `id`'s record, or `None` past the last
    /// or before a factory made them.
    pub(crate) fn reactor_thread(&self, id: usize) -> Option<&ThreadRecord> {
        self.reactor_threads.get()?.get(id)
    }
}

impl Default for ServerTables {
    fn default() -> Self {
        Self {
            connection_list: Table::empty(),
            session_list: Table::empty(),
            workers: Table::empty(),
            user_workers: Table::empty(),
            task_results: Table::empty(),
            connection_nums: Table::empty(),
            max_connection: Cell::new(0),
            enable_accept_timer: swoole_rs_corebase::timer_key::AtomicHeld::new(),
            reactor_pipe_num: Cell::new(0),
            reactor_threads: core::cell::OnceCell::new(),
            message_bus: None,
        }
    }
}

/// Which of upstream's `get_connection*` finds a connection slot for a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lookup {
    /// `get_connection(fd)`: the fd's slot, active or not.
    ByFd,
    /// `get_connection_by_session_id(id)`: the matching generation, even while closing.
    BySession,
    /// `get_connection_verify_no_ssl(id)`: the session's active slot.
    Verified,
    /// `get_connection_verify(id)`: as [`Lookup::Verified`], and TLS-ready.
    VerifiedTls,
    /// `get_connection_for_iterator(fd)`: an open, TLS-ready slot.
    Iterated,
}

impl crate::ServerState {
    /// `connection_list[fd].object = ports[index]`: the listening slot of `fd` holds
    /// the server's own port `index`, the one kind of slot object [`Connection::port`]
    /// reads. The slot, or `None` when either is out of range.
    pub(crate) fn hold_port(&self, index: usize, fd: c_int) -> Option<Connection<'_>> {
        let port = self.ports.get(index)?.raw();
        if port.addr().cast_signed() < 0 {
            swoole_rs_corebase::fatal("a port above the user address range");
        }
        let slot = self.tables_ref().connection_at(fd)?;
        slot.set_object(port);
        Some(slot)
    }

    /// The session-table slot of `id`, by the original shared-table modulo rule,
    /// or `None` before the table is mapped.
    pub(crate) fn session(&self, id: libc::c_long) -> Option<Session<'_>> {
        let index = usize::try_from(id).ok()? % 1_048_576;
        Some(self.tables_ref().session_slot(index)?.into())
    }

    /// The connection slot `kind` finds for `key`.
    #[inline(always)]
    pub(crate) fn connection(&self, key: libc::c_long, kind: Lookup) -> Option<Connection<'_>> {
        let tables = self.tables_ref();
        let mut session_id = 0;
        let fd = if matches!(
            kind,
            Lookup::BySession | Lookup::Verified | Lookup::VerifiedTls
        ) {
            // Reject non-sessions before indexing; valid ids use unsigned modulo.
            if key <= 0 {
                return None;
            }
            let session = self.session(key)?;
            let fd = session.fd();
            session_id = session.id();
            fd
        } else {
            // Native's parameter is int for fd-based lookups; preserve its low bits.
            c_int::from_ne_bytes(
                u32::try_from(key.cast_unsigned() & u64::from(u32::MAX))
                    .unwrap_or_default()
                    .to_ne_bytes(),
            )
        };
        let value = tables.connection_at(fd)?;
        let found = match kind {
            Lookup::ByFd => true,
            Lookup::BySession => session_id == key && value.session_id() == key,
            _ if !value.is_active() => false,
            Lookup::Verified | Lookup::VerifiedTls
                if session_id != key || value.session_id() != key =>
            {
                false
            }
            Lookup::Iterated if value.close_requested() => false,
            Lookup::VerifiedTls | Lookup::Iterated => !value.ssl() || value.ssl_ready(),
            Lookup::Verified => true,
        };
        found.then_some(value)
    }

    /// Retire a dead base-mode worker's sessions, preserving IDs and reserved bits.
    pub(crate) fn retire_sessions(&self, worker_id: u32) {
        for id in 0..1_048_576 {
            if let Some(session) = self.session(id)
                && session.reactor_bits() & 0xff == worker_id
            {
                session.set_fd(0);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::TestServer;

    impl ServerTables {
        /// `max_connection = value` over a test's own tables, mapped or not.
        ///
        /// # Safety
        /// A mapped `connection_list` holds at least `value` records.
        pub(crate) unsafe fn set_max_connection_unchecked(&self, value: u32) {
            self.max_connection.set(value);
        }

        /// The connection list, to name a test's own records or forget them.
        pub(crate) fn connection_list_mut(&mut self) -> &mut Table<ConnectionRecord> {
            &mut self.connection_list
        }

        /// The session list, as [`Self::connection_list_mut`].
        pub(crate) fn session_list_mut(&mut self) -> &mut Table<SessionRecord> {
            &mut self.session_list
        }
    }

    pub(crate) use crate::table::tests::{naming, naming_at};

    #[test]
    fn a_sessions_socket_holds_its_http_request_between_reads() {
        let record = ConnectionRecord::default();
        let conn = Connection::from(&record);
        conn.hold_http_request(swoole_rs_http::request_new());
        assert!(conn.take_http_request().is_none(), "no socket: freed");
        let socket = Box::new(swoole_rs_corebase::reactor::SocketRecord::with_fd(-1, 0));
        conn.hold_socket(swoole_rs_corebase::reactor::OwnedSocket::new(socket));
        conn.hold_http_request(swoole_rs_http::request_new());
        conn.hold_http_request(swoole_rs_http::request_new());
        assert!(conn.take_http_request().is_some(), "the later one");
        assert!(conn.take_http_request().is_none(), "taken once");
        conn.free_socket(|| {
            assert!(conn.socket().is_none());
            conn.clear();
        });
    }

    #[test]
    fn clearing_a_slot_preserves_publication_and_its_lock() {
        let record = ConnectionRecord::default();
        let conn = Connection::from(&record);
        record.active.store(true, Relaxed);
        record.closed.store(1, Relaxed);
        conn.set_server_fd(3);
        conn.set_fd(4);
        conn.set_session_id(5);
        conn.begin_close(CloseReason::Application);
        conn.set_close_force(true);
        conn.set_last_recv_time(1.5);
        conn.set_uid(6);
        let open = conn
            .websocket_requested()
            .handshake()
            .and_then(Handshaking::open);
        assert!(open.is_some());
        record.lock.store(1, Relaxed);
        conn.clear();
        assert!(conn.is_active());
        assert_eq!(record.closed.load(Relaxed), 1);
        assert_eq!(conn.server_fd(), 3);
        assert_eq!((conn.fd(), conn.session_id(), conn.uid()), (0, 0, 0));
        assert!(!conn.close_force());
        conn.begin_close(CloseReason::PeerEof);
        assert!(conn.first_close_is(CloseReason::PeerEof));
        assert_eq!(conn.last_recv_time().to_bits(), 0);
        assert!(matches!(conn.websocket(), WebSocket::Http));
        assert_eq!(
            record.lock.load(Relaxed),
            1,
            "reuse keeps the held slot lock"
        );
    }

    #[test]
    fn a_client_cert_is_read_and_freed_only_for_its_session() {
        let record = ConnectionRecord::default();
        let conn = Connection::from(&record);
        conn.set_fd(9);
        conn.set_session_id(1);
        assert_eq!(conn.with_client_cert(<[u8]>::to_vec), None, "none stored");
        conn.store_client_cert(b"cert");
        assert_eq!(
            conn.with_client_cert(<[u8]>::to_vec).as_deref(),
            Some(&b"cert"[..])
        );
        // A later session on the fd reads nothing, and its close keeps the first's.
        conn.set_session_id(2);
        assert_eq!(
            conn.with_client_cert(<[u8]>::to_vec),
            None,
            "another session"
        );
        conn.free_client_cert();
        conn.set_session_id(1);
        assert!(conn.with_client_cert(|_| ()).is_some(), "still stored");
        conn.free_client_cert();
        assert_eq!(conn.with_client_cert(<[u8]>::to_vec), None, "freed");
        // Another thread (worker) never sees this one's.
        conn.store_client_cert(b"cert");
        let other = std::thread::spawn(|| {
            let record = ConnectionRecord::default();
            let conn = Connection::from(&record);
            conn.set_fd(9);
            conn.set_session_id(1);
            conn.with_client_cert(|_| ()).is_some()
        });
        assert_eq!(other.join().ok(), Some(false), "another worker's");
        conn.free_client_cert();
    }

    #[test]
    #[cfg_attr(miri, ignore = "a million-session table takes Miri over 15 minutes")]
    fn retirement_scans_table_edges_without_truncating_worker_identity() {
        let mut server = TestServer::new();
        let mut sessions: Vec<_> = (0..1_048_576)
            .map(|id| SessionRecord {
                id: core::sync::atomic::AtomicI64::new(id),
                fd: core::sync::atomic::AtomicI32::new(23),
                reactor_bits: core::sync::atomic::AtomicU32::new(0x5a12_3402),
            })
            .collect();
        sessions[0]
            .reactor_bits
            .store(0x5a12_3401, core::sync::atomic::Ordering::Relaxed);
        sessions[1_048_575]
            .reactor_bits
            .store(0x5a12_3401, core::sync::atomic::Ordering::Relaxed);
        *server.tables_mut().session_list_mut() = naming(&mut sessions);
        server.state().retire_sessions(257);
        assert!(sessions.iter().all(|slot| slot.fd.load(Relaxed) == 23));
        server.state().retire_sessions(1);
        for (index, slot) in sessions.iter().enumerate() {
            let edge = index == 0 || index == 1_048_575;
            assert_eq!(slot.id.load(Relaxed), i64::try_from(index).unwrap());
            assert_eq!(
                slot.reactor_bits.load(Relaxed),
                if edge { 0x5a12_3401 } else { 0x5a12_3402 }
            );
            assert_eq!(slot.fd.load(Relaxed), if edge { 0 } else { 23 });
        }
    }

    #[test]
    fn sessions_can_retire_while_another_thread_resolves_them() {
        let record = SessionRecord {
            id: AtomicI64::new(1),
            fd: AtomicI32::new(23),
            reactor_bits: AtomicU32::new(7),
        };
        let session = Session::from(&record);
        let start = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                for id in 2..10_000 {
                    session.set_fd(0);
                    session.set_id(id);
                    session.set_reactor_bits(7);
                    session.set_fd(23);
                }
                session.set_fd(0);
            });
            start.wait();
            for _ in 0..10_000 {
                assert!(matches!(session.fd(), 0 | 23));
                assert!((1..10_000).contains(&session.id()));
                assert_eq!(session.reactor_bits(), 7);
            }
        });
        assert_eq!(session.fd(), 0);
        assert_eq!(session.id(), 9_999);
    }

    #[test]
    fn sessions_validate_reused_slots_tls_and_iteration() {
        let mut server = TestServer::new();
        let mut sessions = [
            SessionRecord {
                id: core::sync::atomic::AtomicI64::new(0),
                fd: core::sync::atomic::AtomicI32::new(0),
                reactor_bits: core::sync::atomic::AtomicU32::new(0),
            },
            SessionRecord {
                id: core::sync::atomic::AtomicI64::new(1),
                fd: core::sync::atomic::AtomicI32::new(2),
                reactor_bits: core::sync::atomic::AtomicU32::new(7),
            },
        ];
        let mut connections: [ConnectionRecord; 3] = Default::default();
        connections[2].active.store(true, Relaxed);
        connections[2].session_id.store(1, Relaxed);
        let (session_at, connection_at) = (
            (&raw mut sessions).cast::<SessionRecord>(),
            (&raw mut connections).cast::<ConnectionRecord>(),
        );
        let tables = server.tables_mut();
        *tables.session_list_mut() = unsafe { naming_at(session_at, 2) };
        *tables.connection_list_mut() = unsafe { naming_at(connection_at, 3) };
        let state = server.state();
        assert!(state.session(-1_048_576).is_none());
        unsafe {
            state.tables_ref().set_max_connection_unchecked(3);
            assert_eq!(
                state
                    .session(1)
                    .map_or(core::ptr::null_mut(), Session::as_ptr),
                session_at.add(1)
            );
            let expected = connection_at.add(2);
            assert_eq!(
                state
                    .connection(1, Lookup::Verified)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr),
                expected
            );
            assert!(
                state
                    .connection(1_048_577, Lookup::Verified)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr)
                    .is_null()
            );
            assert!(
                state
                    .connection(-1, Lookup::ByFd)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr)
                    .is_null()
            );
            assert!(
                state
                    .connection(-1, Lookup::BySession)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr)
                    .is_null()
            );
            assert!(
                state
                    .connection(-1, Lookup::Verified)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr)
                    .is_null()
            );
            // fd == max_connection is one past the table.
            assert!(
                state
                    .connection(3, Lookup::ByFd)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr)
                    .is_null()
            );
            (*expected).ssl.store(true, Relaxed);
            assert!(
                state
                    .connection(1, Lookup::VerifiedTls)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr)
                    .is_null()
            );
            assert_eq!(
                state
                    .connection(1, Lookup::Verified)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr),
                expected
            );
            (*expected).ssl_ready.store(true, Relaxed);
            assert_eq!(
                state
                    .connection(1, Lookup::VerifiedTls)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr),
                expected
            );
            (*expected)
                .closed
                .store(1, core::sync::atomic::Ordering::Relaxed);
            assert!(
                state
                    .connection(2, Lookup::Iterated)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr)
                    .is_null()
            );
            (*expected)
                .closed
                .store(0, core::sync::atomic::Ordering::Relaxed);
            assert_eq!(
                state
                    .connection(2, Lookup::Iterated)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr),
                expected
            );
            (*expected).active.store(false, Relaxed);
            assert!(
                state
                    .connection(1, Lookup::Verified)
                    .map_or(core::ptr::null_mut(), Connection::as_ptr)
                    .is_null()
            );
        }
    }

    /// A list is mapped once through `&` and unmapped only through `&mut`: a second
    /// mapping leaves the first, so a slot lent from it stays usable. Mapping by
    /// replacing unmapped it under the lent slot, which then reached freed memory.
    #[test]
    fn a_lent_slot_outlives_a_second_mapping() {
        let mut tables = ServerTables::default();
        assert!(tables.set_max_connection(2));
        let connections = || Table::calloc_private(2);
        let sessions = || Table::calloc_private(2);
        tables.map_connections(connections());
        tables.map_sessions(sessions());
        let (slot, session) = (&tables.connections()[1], tables.session_slot(1).unwrap());
        tables.map_connections(connections());
        tables.map_sessions(sessions());
        slot.fd.set(7);
        session.fd.store(9, Relaxed);
        assert_eq!(tables.connections()[1].fd.get(), 7, "the first list stays");
        assert_eq!(
            tables.session_slot(1).unwrap().fd.load(Relaxed),
            9,
            "so do the sessions"
        );
        assert!(!tables.set_max_connection(3), "fixed while mapped");
        tables.unmap();
        assert!(tables.connections().is_empty(), "unmapped");
        assert!(tables.session_slot(1).is_none(), "sessions unmapped");
        assert!(tables.set_max_connection(3), "free to change again");
    }

    /// A reset keeps a slot's `active` and `closed` and zeroes what lies between, and
    /// doesn't reach outside the table.
    #[test]
    fn reset_zeroes_its_part_of_one_slot() {
        let mut server = TestServer::new();
        let mut connections: [ConnectionRecord; 3] = Default::default();
        let at = (&raw mut connections).cast::<ConnectionRecord>();
        *server.tables_mut().connection_list_mut() = unsafe { naming_at(at, 3) };
        let tables = server.state().tables_ref();
        // SAFETY: the table above holds 3 records.
        unsafe { tables.set_max_connection_unchecked(3) };
        let fill = |slot: &ConnectionRecord| {
            slot.active.store(true, Relaxed);
            slot.fd.set(7);
            slot.reactor_id.set(2);
            slot.closed.store(1, Relaxed);
        };
        let read = |index: usize| {
            // SAFETY: a record of the table, read afresh after each write.
            let slot = unsafe { &*at.add(index) };
            (
                slot.active.load(Relaxed),
                slot.fd.get(),
                slot.reactor_id.get(),
                slot.closed.load(Relaxed),
            )
        };
        for index in 0..3 {
            // SAFETY: as above.
            fill(unsafe { &*at.add(index) });
        }
        tables.reset_connection(1);
        tables.reset_connection(3);
        tables.reset_connection(-1);
        assert_eq!(read(0), (true, 7, 2, 1), "untouched");
        assert_eq!(read(1), (true, 0, 0, 1), "reset");
        assert_eq!(read(2), (true, 7, 2, 1), "untouched");
    }
}
