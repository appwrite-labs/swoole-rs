//! Upstream's `http2::Session` and `http2::Stream`: one session per HTTP/2
//! connection, keyed by its session id, holding its streams, settings,
//! windows and HPACK codecs. Each stream owns its request's
//! `swoole::http::Context`, a copy of the session's settings context, released
//! with the stream.
use crate::http2::{Ctx, Handler, Hold, StreamCtx};
use std::{
    cell::Cell,
    collections::HashMap,
    hash::{BuildHasherDefault, Hasher},
    rc::Rc,
};
use swoole_rs_corebase::CellExt;
use swoole_rs_http2::{
    hpack::{Decoder, Encoder, Field, MAX_DECODED_STRING},
    sw_rs_http2_default_settings,
};
use swoole_rs_zend::bailout;

pub(crate) type Session = Rc<SessionState>;

/// What a server session holds beyond its streams, charged before it is made: the
/// session and its connection context, the header decoder's field buffers at their
/// limit, and its dynamic table with room for its entries' bookkeeping (#5704).
pub(crate) const SESSION_FOOTPRINT: usize = size_of::<SessionState>()
    + size_of::<crate::state::State>()
    + 2 * MAX_DECODED_STRING
    + 2 * 4096;
/// What a stream holds before its headers: the stream and its context, with an
/// estimate of the request and response objects and arrays the context makes.
pub(crate) const STREAM_FOOTPRINT: usize =
    size_of::<StreamState>() + size_of::<crate::state::State>() + 2048;
/// What a decoded header field costs beyond its name and value: the strings'
/// headers and its array bucket, as PHP holds them.
pub(crate) const FIELD_OVERHEAD: usize = 80;
/// What a stream charges ahead of its growth, so a request's header fields take
/// their charge from the stream's credit, not one shared-counter update each. The
/// credit counts as held: the budget sees at most this much more than allocated.
const CHARGE_BLOCK: usize = 4096;

/// A server connection's memory budget, which its worker charges for the HTTP/2
/// state it holds (#5704): the server, the session the connection was, and its
/// port's budget. A coroutine socket's session has none.
#[derive(Clone, Copy)]
pub(crate) struct Budgeted {
    conn: swoole_rs_server::Connection<'static>,
    session: i64,
    budget: swoole_rs_corebase::buffer::Budget,
}

impl Budgeted {
    /// The budget of the connection a server context answers, from its own port.
    pub(crate) fn of(mut ctx: Ctx<'_>) -> Option<Self> {
        let state = ctx.state();
        if crate::context::co_socket(state) {
            return None;
        }
        let server = crate::context::server(state);
        let conn = server.verified(state.fd)?;
        let budget = server.port_of_server_fd(conn.server_fd())?.budget();
        Some(Self {
            conn,
            session: state.fd,
            budget,
        })
    }

    /// The connection, while its slot is still the session's: one a close freed, or
    /// an accept reused for another session, answers none.
    fn conn(self) -> Option<swoole_rs_server::Connection<'static>> {
        (self.conn.session_id() == self.session && self.conn.is_active()).then_some(self.conn)
    }

    /// Whether the budget admits `more` bytes of `what` the worker is about to
    /// hold; charged if so, else logged with the connection.
    pub(crate) fn charge(self, more: usize, what: &str) -> bool {
        if self.try_charge(more) {
            return true;
        }
        self.refused(self.conn(), more, what);
        false
    }

    /// [`Self::charge`] without the log: a charge ahead of need may be refused
    /// where the need itself is not.
    fn try_charge(self, more: usize) -> bool {
        self.conn()
            .is_some_and(|conn| conn.charge_worker(self.budget, more))
    }

    /// The worker lets `less` bytes it charged go, unless the connection is gone
    /// (its record reset counts from zero again).
    fn refund(self, less: usize) {
        if less > 0
            && let Some(conn) = self.conn()
        {
            conn.refund_worker(less);
        }
    }

    #[cold]
    #[inline(never)]
    fn refused(self, conn: Option<swoole_rs_server::Connection<'_>>, more: usize, what: &str) {
        let fd = conn.map_or(-1, swoole_rs_server::Connection::fd);
        let (session, limit) = (self.session, self.budget.limit());
        swoole_rs_corebase::log::error_log(
            swoole_rs_corebase::log::LogLevel::SW_LOG_WARNING,
            swoole_rs_error::ErrorCode::SW_ERROR_PACKAGE_LENGTH_TOO_LARGE as core::ffi::c_int,
            c"http2_server_budget",
            format_args!(
                "connection#{fd} (session#{session}) {what} of {more} bytes exceeds \
                 connection_max_memory({limit})"
            ),
        );
    }
}

/// Session fds and stream ids are small native counters, never peer-chosen
/// hash keys: hash them by a multiply instead of `SipHash`.
#[derive(Default)]
pub struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0.wrapping_mul(0x9e37_79b9_7f4a_7c15)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(byte);
        }
    }

    fn write_u32(&mut self, id: u32) {
        self.0 = u64::from(id);
    }

    fn write_i64(&mut self, fd: i64) {
        self.0 = fd.cast_unsigned();
    }
}

pub type IdMap<K, V> = HashMap<K, V, BuildHasherDefault<IdHasher>>;
pub(crate) type Stream = Rc<StreamState>;
type Streams = IdMap<u32, Stream>;
type Sessions = IdMap<i64, Session>;

/// `http2::Session`. Its streams and HPACK encoder are in cells, taken out
/// and put back with nothing in between that yields or runs PHP code.
pub(crate) struct SessionState {
    fd: i64,
    writer: Option<super::writer::Writer>,
    streams: Cell<Streams>,
    /// Decodes through a shared reference, so it is never taken out or
    /// borrowed: `request_header`, which gets each field `inflater` emits,
    /// can run PHP code (`treat_data`'s `max_input_vars` warning reaches a
    /// user error handler).
    pub(crate) inflater: Decoder,
    /// The buffers `inflater` decodes fields into, out while `parse_header`
    /// parses a fragment (the decoder keeps nothing in them between a step
    /// that emits and the next). Boxed, so a take moves a pointer.
    pub(crate) field: Cell<Option<Box<Field>>>,
    /// Made on first use, sized by the peer's `SETTINGS_HEADER_TABLE_SIZE` then.
    deflater: Cell<Option<Encoder>>,
    /// `local_settings`, in `swoole::http2::Settings` order; never changed.
    local: [u32; 6],
    /// `remote_settings`, as the peer's SETTINGS frames set them.
    pub(crate) remote: [Cell<u32>; 6],
    pub(crate) remote_window_size: Cell<i64>,
    pub(crate) local_window_size: Cell<u32>,
    pub(crate) max_body_size: u32,
    pub(crate) last_stream_id: Cell<u32>,
    /// The stream whose header block awaits CONTINUATION frames (0: none),
    /// and whether that block's HEADERS frame ended the stream.
    pub(crate) header_stream_id: Cell<u32>,
    pub(crate) remaining_headers: Cell<Result<u32, u32>>,
    pub(crate) header_end_stream: Cell<bool>,
    pub(crate) shutting_down: Cell<bool>,
    pub(crate) terminating: Cell<bool>,
    /// The connection's context: frames that belong to no stream go out on it.
    default_ctx: Hold,
    handle: Handler,
    /// The connection's budget, charged [`SESSION_FOOTPRINT`] for the session before
    /// it was made, and refunded with it.
    budget: Option<Budgeted>,
    /// The last new stream the budget refused, whose header block is still
    /// decoded (the HPACK table is the connection's) with no stream to hold it.
    refused: Cell<u32>,
}

impl Drop for SessionState {
    fn drop(&mut self) {
        if let Some(budget) = self.budget {
            budget.refund(SESSION_FOOTPRINT);
        }
    }
}

/// `http2::Stream`.
pub(crate) struct StreamState {
    /// The stream's hold on its context, let go with the stream.
    hold: StreamCtx,
    pub(crate) id: u32,
    pub(crate) remote_window_size: Cell<i64>,
    pub(crate) local_window_size: Cell<u32>,
    /// The request's header block is complete; later blocks are trailers.
    pub(crate) headers_received: Cell<bool>,
    /// The request is complete: no later frame adds to it.
    pub(crate) request_received: Cell<bool>,
    /// Cookie fields in wire order until the initial header block is complete.
    pub(crate) cookie_header: Cell<Option<Vec<u8>>>,
    /// The block named a Content-Type or Accept-Encoding, which are read
    /// back from `$header` once it is complete.
    pub(crate) negotiates: Cell<bool>,
    /// The coroutine waiting for the peer to open the window.
    pub(crate) request_cid: Cell<i64>,
    pub(crate) header_sender: Cell<Option<swoole_rs_phpcoroutines::Coroutine>>,
    waiting: swoole_rs_phpcoroutines::Waiter,
    /// The connection's budget, and what the stream has charged it: refunded when
    /// the stream goes.
    budget: Option<Budgeted>,
    charge: Charge,
}

/// What a stream has charged its connection's budget, and the part of it charged
/// ahead and not yet used.
struct Charge {
    charged: Cell<usize>,
    credit: Cell<usize>,
}

impl Charge {
    /// Whether `budget` admits `more` bytes of `what`: taken from the credit while it
    /// lasts, then charged a block ahead (or just the need, when only that fits).
    #[inline]
    fn take(&self, budget: Option<Budgeted>, more: usize, what: &str) -> bool {
        let credit = self.credit.get();
        if more <= credit {
            self.credit.set(credit - more);
            return true;
        }
        self.take_ahead(budget, more, what)
    }

    /// [`Self::take`] past the credit.
    #[cold]
    #[inline(never)]
    fn take_ahead(&self, budget: Option<Budgeted>, more: usize, what: &str) -> bool {
        let Some(budget) = budget else {
            return true;
        };
        let credit = self.credit.get();
        let need = more - credit;
        let block = need.max(CHARGE_BLOCK);
        let block = if budget.try_charge(block) {
            block
        } else if budget.charge(need, what) {
            need
        } else {
            return false;
        };
        self.charged.set(self.charged.get() + block);
        self.credit.set(credit + block - more);
        true
    }
}

impl Drop for StreamState {
    fn drop(&mut self) {
        if let Some(budget) = self.budget {
            budget.refund(self.charge.charged.get());
        }
    }
}

thread_local! {
    static SESSIONS: Cell<Sessions> = Cell::default();
}

/// `f` over the sessions, taken out and put back: nothing in `f` yields, runs
/// PHP code or releases a session.
fn with_sessions<R>(f: impl FnOnce(&mut Sessions) -> R) -> R {
    SESSIONS.with(|cell| cell.with_taken(f))
}

fn defaults() -> [u32; 6] {
    let settings = sw_rs_http2_default_settings();
    [
        settings.header_table_size,
        settings.enable_push,
        settings.max_concurrent_streams,
        settings.init_window_size,
        settings.max_frame_size,
        settings.max_header_list_size,
    ]
}

/// `swoole::http2::Settings::init_window_size`.
const INIT_WINDOW_SIZE: usize = 3;

impl SessionState {
    fn new(
        fd: i64,
        default_ctx: Hold,
        max_body_size: u32,
        handle: Handler,
        budget: Option<Budgeted>,
    ) -> Self {
        // The peer need not send every setting: start from the defaults.
        let local = defaults();
        Self {
            fd,
            writer: (default_ctx.ctx().get(super::Field::CoSocket) != 0)
                .then(super::writer::Writer::new),
            streams: Cell::default(),
            inflater: Decoder::new(MAX_DECODED_STRING),
            field: Cell::default(),
            deflater: Cell::default(),
            local,
            remote: local.map(Cell::new),
            remote_window_size: Cell::new(i64::from(swoole_rs_http2::INITIAL_CONNECTION_WINDOW)),
            local_window_size: Cell::new(swoole_rs_http2::INITIAL_CONNECTION_WINDOW),
            max_body_size,
            last_stream_id: Cell::new(0),
            header_stream_id: Cell::new(0),
            remaining_headers: Cell::new(Ok(0)),
            header_end_stream: Cell::new(false),
            shutting_down: Cell::new(false),
            terminating: Cell::new(false),
            default_ctx,
            handle,
            budget,
            refused: Cell::new(0),
        }
    }

    /// The budget refused new stream `id`: its header block decodes without one.
    pub(crate) fn refuse_stream(&self, id: u32) {
        self.refused.set(id);
    }

    /// Whether new stream `id` was refused by the budget.
    pub(crate) fn refused(&self, id: u32) -> bool {
        id != 0 && self.refused.get() == id
    }

    pub(super) fn writing(&self, ctx: Ctx, action: impl FnOnce() -> bool) -> bool {
        if let Some(writer) = &self.writer {
            writer.run(ctx, action)
        } else {
            action()
        }
    }

    pub(super) fn send(&self, ctx: Ctx, parts: &[&[u8]]) -> bool {
        self.writer.as_ref().map_or_else(
            || parts.iter().all(|bytes| ctx.send(bytes)),
            |writer| writer.run(ctx, || writer.send(ctx, parts)),
        )
    }

    pub(crate) fn needs_flush(&self, socket: swoole_rs_hooks::co_socket::Co) -> bool {
        self.writer.as_ref().is_some_and(|w| w.needs_flush(socket))
    }

    pub(super) fn abort_writer(&self, ctx: Ctx, frame: &[u8]) {
        if let Some(writer) = &self.writer {
            writer.abort_with_goaway(ctx, frame);
        }
    }

    pub(super) fn shutdown(&self, ctx: Ctx) {
        if let Some(writer) = &self.writer {
            writer.finish_reader(ctx);
        }
        ctx.close();
    }

    /// The session of connection `fd`.
    pub(crate) fn find(fd: i64) -> Option<Session> {
        with_sessions(|sessions| sessions.get(&fd).cloned())
    }

    /// `f` over the HPACK encoder (`None` until made), taken out and put back:
    /// nothing in `f` yields or runs PHP code.
    pub(crate) fn with_deflater<R>(&self, f: impl FnOnce(&mut Option<Encoder>) -> R) -> R {
        self.deflater.with_taken(f)
    }

    /// The connection's context: frames that belong to no stream go out on it.
    pub(crate) fn default_ctx(&self) -> Ctx<'_> {
        self.default_ctx.ctx()
    }

    /// The session a stream's context belongs to.
    pub(crate) fn of(ctx: Ctx) -> Option<Session> {
        Self::find(ctx.fd())
    }

    pub(crate) fn local(&self, field: usize) -> u32 {
        self.local.get(field).copied().unwrap_or(0)
    }

    /// `get_stream`, or `create_stream` when `create`: none when the connection's
    /// budget can't admit a new stream, charged before anything of it is made.
    pub(crate) fn stream(&self, id: u32, create: bool) -> Option<Stream> {
        if !create {
            return self.streams.with_taken(|streams| streams.get(&id).cloned());
        }
        // With a block of credit for its header fields when there is room for it.
        let (charged, credit) = match self.budget {
            // Without a budget (a coroutine socket's session), no charge ever runs out.
            None => (0, usize::MAX),
            Some(budget) if budget.try_charge(STREAM_FOOTPRINT + CHARGE_BLOCK) => {
                (STREAM_FOOTPRINT + CHARGE_BLOCK, CHARGE_BLOCK)
            }
            Some(budget) if budget.charge(STREAM_FOOTPRINT, "HTTP/2 stream") => {
                (STREAM_FOOTPRINT, 0)
            }
            Some(_) => return None,
        };
        let hold = self.default_ctx().stream_context(self.fd, id);
        let stream = Rc::new(StreamState {
            hold,
            id,
            remote_window_size: Cell::new(i64::from(self.remote[INIT_WINDOW_SIZE].get())),
            local_window_size: Cell::new(self.local[INIT_WINDOW_SIZE]),
            headers_received: Cell::new(false),
            request_received: Cell::new(false),
            cookie_header: Cell::default(),
            negotiates: Cell::new(false),
            request_cid: Cell::default(),
            header_sender: Cell::default(),
            waiting: swoole_rs_phpcoroutines::Waiter::default(),
            budget: self.budget,
            charge: Charge {
                charged: Cell::new(charged),
                credit: Cell::new(credit),
            },
        });
        let replaced = self
            .streams
            .with_taken(|streams| streams.insert(id, stream.clone()));
        drop(replaced);
        Some(stream)
    }

    /// `remove_stream`: the stream is released once nothing holds it, and a
    /// response waiting on its window resumes to find it gone.
    pub(crate) fn remove(&self, id: u32) -> bool {
        let removed = self.take_stream(id);
        removed.is_none_or(|stream| stream.wake())
    }

    pub(crate) fn take_stream(&self, id: u32) -> Option<Stream> {
        self.streams.with_taken(|streams| streams.remove(&id))
    }

    /// Keep streams alive and release the registry before waking any coroutine.
    pub(crate) fn open_streams(&self) -> Vec<Stream> {
        self.streams
            .with_taken(|streams| streams.values().cloned().collect())
    }

    pub(crate) fn stream_count(&self) -> usize {
        self.streams.with_taken(|streams| streams.len())
    }

    /// `handle(session, stream)`: onRequest; a bailout waits for `finish`.
    pub(crate) fn handle(&self, stream: &StreamState) {
        stream.hold.dispatch();
        bailout::defer((self.handle)(stream.ctx(), self.default_ctx()));
    }
}

impl StreamState {
    pub(crate) fn ctx(&self) -> Ctx<'_> {
        self.hold.ctx()
    }

    /// Whether the connection's budget admits `more` bytes of `what` the stream is
    /// about to hold; charged to the stream if so, until it goes.
    #[inline]
    pub(crate) fn charge(&self, more: usize, what: &str) -> bool {
        self.charge.take(self.budget, more, what)
    }

    /// Suspend the current coroutine until `wake` or `deadline`: false when it
    /// timed out or was canceled, with the last error saying which.
    pub(crate) fn wait(&self, deadline: swoole_rs_corebase::timer::Deadline) -> bool {
        self.waiting.wait_for(deadline)
    }

    pub(crate) fn wake(&self) -> bool {
        // The receiving frame owns its stream and response data. Catch the
        // resumed coroutine's bailout here, before it crosses those owners.
        let resumed = self.waiting.wake();
        let ok = resumed.is_ok();
        bailout::defer(resumed);
        ok
    }
}

/// Create a connection's session once, retaining its context and request handler.
/// A server connection's budget is charged [`SESSION_FOOTPRINT`] first.
///
/// # Errors
/// `default_ctx` back, to refuse the connection on, when its budget can't admit it.
pub(crate) fn session_new(
    fd: i64,
    default_ctx: Hold,
    max_body_size: u32,
    handle: Handler,
) -> Result<Session, Hold> {
    if let Some(session) = SessionState::find(fd) {
        return Ok(session);
    }
    let budget = Budgeted::of(default_ctx.ctx());
    if let Some(budget) = budget
        && !budget.charge(SESSION_FOOTPRINT, "HTTP/2 session")
    {
        return Err(default_ctx);
    }
    let session = Rc::new(SessionState::new(
        fd,
        default_ctx,
        max_body_size,
        handle,
        budget,
    ));
    with_sessions(|sessions| sessions.insert(fd, session.clone()));
    Ok(session)
}

/// `swoole_http2_server_session_free`: forget connection `fd`'s session,
/// removing its streams; each is released once nothing holds it.
pub(crate) fn session_free(fd: i64) {
    let Some(session) = with_sessions(|sessions| sessions.remove(&fd)) else {
        return;
    };
    if let Some(writer) = &session.writer {
        writer.close();
    }
    loop {
        let next = session
            .streams
            .with_taken(|streams| streams.keys().next().copied());
        let Some(id) = next else { break };
        if !session.remove(id) {
            return;
        }
    }
}

pub(crate) fn flush_pending(socket: swoole_rs_hooks::co_socket::Co) {
    if let Some(s) = SessionState::find(i64::from(socket.sock_fd())) {
        let mut ctx = s.default_ctx();
        if crate::context::socket(ctx.state()) == Some(socket) {
            s.writing(ctx, || true);
        }
    }
}

/// Release sessions left by a worker exit while their PHP objects are still live.
pub(crate) fn release_sessions() {
    while let Some(fd) = with_sessions(|sessions| sessions.keys().next().copied()) {
        session_free(fd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A worker charges the connection through its own session's slot: past the
    /// budget nothing is charged, and once an accept gave the slot to another
    /// session, a refund leaves the successor's charges alone.
    #[test]
    fn the_budget_charges_its_own_session_only() {
        use core::sync::atomic::Ordering::Relaxed;
        let record: &'static swoole_rs_server::ConnectionRecord = Box::leak(Box::default());
        record.active.store(true, Relaxed);
        let conn = swoole_rs_server::Connection::from(record);
        conn.set_session_id(5);
        let budget = Budgeted {
            conn,
            session: 5,
            budget: swoole_rs_corebase::buffer::Budget::new(1000),
        };
        assert!(budget.charge(600, "test"), "within the budget");
        assert_eq!(conn.pending_bytes(), 600, "held for the connection");
        assert!(!budget.charge(500, "test"), "past it");
        assert_eq!(conn.pending_bytes(), 600, "nothing more charged");
        budget.refund(600);
        assert_eq!(conn.pending_bytes(), 0, "refunded");

        assert!(budget.charge(300, "test"));
        // The connection closed, and an accept gave its slot to session 9.
        conn.set_session_id(9);
        let successor = Budgeted {
            session: 9,
            ..budget
        };
        assert!(successor.charge(100, "test"));
        budget.refund(300);
        assert_eq!(
            conn.pending_bytes(),
            400,
            "the first session's refund leaves the successor's charge"
        );
        assert!(!budget.charge(1, "test"), "and it charges no more");
    }

    /// A stream's growth takes the credit it charged ahead first, then charges the
    /// connection a block ahead, or only what it needs when only that fits.
    #[test]
    fn a_stream_charges_ahead_and_spends_its_credit() {
        use core::sync::atomic::Ordering::Relaxed;
        let record: &'static swoole_rs_server::ConnectionRecord = Box::leak(Box::default());
        record.active.store(true, Relaxed);
        let conn = swoole_rs_server::Connection::from(record);
        conn.set_session_id(3);
        let budget = Some(Budgeted {
            conn,
            session: 3,
            budget: swoole_rs_corebase::buffer::Budget::new(4096 + 110),
        });
        let charge = Charge {
            charged: Cell::new(0),
            credit: Cell::new(0),
        };
        assert!(charge.take(budget, 10, "test"), "a block ahead");
        assert_eq!(
            (charge.charged.get(), charge.credit.get()),
            (CHARGE_BLOCK, CHARGE_BLOCK - 10)
        );
        assert_eq!(
            conn.pending_bytes(),
            CHARGE_BLOCK,
            "the block counts as held"
        );
        assert!(charge.take(budget, 100, "test"), "from the credit");
        assert_eq!(conn.pending_bytes(), CHARGE_BLOCK, "nothing more charged");
        assert!(
            charge.take(budget, CHARGE_BLOCK, "test"),
            "past the credit, only the need fits"
        );
        assert_eq!(conn.pending_bytes(), CHARGE_BLOCK + 110);
        assert_eq!(charge.credit.get(), 0);
        assert!(!charge.take(budget, 1, "test"), "past the budget");
        assert_eq!(charge.charged.get(), CHARGE_BLOCK + 110, "what is refunded");
    }

    #[test]
    fn a_session_starts_from_the_default_settings() {
        // header_table_size, enable_push, max_concurrent_streams,
        // init_window_size, max_frame_size, max_header_list_size.
        assert_eq!(defaults(), [4096, 0, 128, 65535, 16384, u32::MAX]);
        assert_eq!(defaults()[INIT_WINDOW_SIZE], 65535);
    }
}
