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
/// What one array a bracketed input name nests costs, conservatively: a
/// `zend_array` (56 bytes) and its first allocation, a hashed table of 8 buckets
/// (8 × 32 bytes of buckets and 16 × 4 of hash slots), larger than a packed one.
pub(crate) const NESTED_ARRAY_FOOTPRINT: usize = 384;

/// What a Cookie field holds beyond the charge every field makes (its name, value
/// and one entry): per `;`-separated pair in `$cookie`, an entry and the arrays its
/// bracketed name nests, at most `max_nesting` (whose keys and values together are
/// at most the value's bytes), and the value again, with its `; `, in the joined
/// `$header['cookie']`.
pub(crate) fn cookie_footprint(value: &[u8], max_nesting: usize) -> usize {
    let pairs: usize = value
        .split(|&byte| byte == b';')
        .map(|pair| FIELD_OVERHEAD + nested_arrays(pair, max_nesting) * NESTED_ARRAY_FOOTPRINT)
        .sum();
    pairs + value.len() + 2
}

/// The arrays `php_register_variable_ex` makes for a cookie pair's name: one per
/// `[...]` closed in a row after a non-empty base name, at most `max` (past it,
/// PHP drops the variable).
fn nested_arrays(pair: &[u8], max: usize) -> usize {
    let name = pair.split(|&byte| byte == b'=').next().unwrap_or_default();
    let name = name.trim_ascii_start();
    let Some(open) = name.iter().position(|&byte| byte == b'[') else {
        return 0;
    };
    let (base, mut rest) = name.split_at(open);
    if base.is_empty() {
        return 0;
    }
    let mut levels = 0;
    while levels < max
        && rest.first() == Some(&b'[')
        && let Some(close) = rest.iter().position(|&byte| byte == b']')
    {
        levels += 1;
        rest = rest.get(close + 1..).unwrap_or_default();
    }
    levels
}

/// What a stream charges ahead of its growth, so a request's header fields take
/// their charge from the stream's credit, not one shared-counter update each. The
/// credit counts as held: the budget sees at most this much more than allocated.
const CHARGE_BLOCK: usize = 4096;

/// A connection's memory budget, which the HTTP/2 state it holds is charged to
/// (#5704): a server connection's, or a standalone coroutine socket's (#6022).
#[derive(Clone)]
pub(crate) struct Budgeted {
    account: Account,
    budget: swoole_rs_corebase::buffer::Budget,
}

/// Where a [`Budgeted`] connection's charges are held.
#[derive(Clone)]
enum Account {
    /// A server connection, which its worker charges: the server, the connection's fd
    /// and the session it was. The connection is looked up for each charge and
    /// refund, and only while the server is running: a stream or session that goes
    /// after the server's end touches nothing.
    Server {
        server: swoole_rs_server::view::Server<'static>,
        fd: core::ffi::c_int,
        session: i64,
    },
    /// A `Swoole\Coroutine\Http\Server` connection, socket `fd`: no server record
    /// holds its charges, so its session and streams share this count.
    Socket { fd: i64, held: Rc<Cell<usize>> },
}

impl Budgeted {
    /// Coroutine readers queue even the reset that rejects an over-budget
    /// stream. Account for one control frame before admitting any streams.
    fn session_footprint(&self) -> usize {
        match self.account {
            Account::Socket { .. } => SESSION_FOOTPRINT + super::writer::CONTROL_RESERVE,
            Account::Server { .. } => SESSION_FOOTPRINT,
        }
    }

    /// A standalone coroutine connection's budget of `limit` bytes, which its
    /// session and streams share (`connection_max_memory`).
    pub(crate) fn socket(fd: i64, budget: swoole_rs_corebase::buffer::Budget) -> Self {
        Self {
            account: Account::Socket {
                fd,
                held: Rc::default(),
            },
            budget,
        }
    }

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
            account: Account::Server {
                server,
                fd: conn.fd(),
                session: state.fd,
            },
            budget,
        })
    }

    /// A server connection, while the server runs and its slot is still the
    /// session's: one a close freed, or an accept reused for another session,
    /// answers none.
    fn conn(&self) -> Option<swoole_rs_server::Connection<'static>> {
        match &self.account {
            Account::Server {
                server,
                fd,
                session,
            } => server.session_at_while_running(*fd, *session),
            Account::Socket { .. } => None,
        }
    }

    /// Whether the budget admits `more` bytes of `what` about to be held; charged if
    /// so, else logged with the connection.
    pub(crate) fn charge(&self, more: usize, what: &str) -> bool {
        if self.try_charge(more) {
            return true;
        }
        self.refused(more, what);
        false
    }

    /// [`Self::charge`] without the log: a charge ahead of need may be refused
    /// where the need itself is not.
    fn try_charge(&self, more: usize) -> bool {
        match &self.account {
            Account::Server { session, .. } => self
                .conn()
                .is_some_and(|conn| conn.charge_worker(*session, self.budget, more)),
            Account::Socket { held, .. } => {
                let fits = self.budget.admits(held.get(), more);
                if fits {
                    held.set(held.get() + more);
                }
                fits
            }
        }
    }

    /// `less` bytes charged go, unless the server connection is gone (its record
    /// reset counts from zero again).
    fn refund(&self, less: usize) {
        if less == 0 {
            return;
        }
        match &self.account {
            Account::Server { session, .. } => {
                if let Some(conn) = self.conn() {
                    conn.refund_worker(*session, less);
                }
            }
            Account::Socket { held, .. } => held.set(held.get().saturating_sub(less)),
        }
    }

    #[cold]
    #[inline(never)]
    fn refused(&self, more: usize, what: &str) {
        let (fd, session) = match &self.account {
            Account::Server { session, .. } => (
                self.conn().map_or(-1, swoole_rs_server::Connection::fd),
                *session,
            ),
            Account::Socket { fd, .. } => (core::ffi::c_int::try_from(*fd).unwrap_or(-1), *fd),
        };
        let limit = self.budget.limit();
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

/// A session's share of its connection's budget, which the session and its streams
/// hold: what streams that went had charged is kept as a spare, up to one stream's
/// charge ([`SPARE`]), for the next stream to take without touching the connection.
/// The spare counts as held: the budget sees at most [`SPARE`] more per session than
/// is allocated, never less, and the spare is refunded when the last holder goes.
pub(crate) struct Pool {
    budget: Budgeted,
    spare: Spare,
}

/// The most a [`Pool`] keeps charged for streams to come: one stream and its block.
const SPARE: usize = STREAM_FOOTPRINT + CHARGE_BLOCK;

impl Pool {
    pub(super) fn new(budget: Budgeted) -> Self {
        Self {
            budget,
            spare: Spare::default(),
        }
    }

    /// Whether `more` bytes fit: taken from the spare when it holds them, else
    /// charged to the connection.
    #[inline]
    fn take(&self, more: usize) -> bool {
        self.spare.take(more, |more| self.budget.try_charge(more))
    }

    /// [`Self::take`], logging a refusal as `what`.
    pub(super) fn charge(&self, more: usize, what: &str) -> bool {
        self.spare.take(more, |more| self.budget.charge(more, what))
    }

    /// `less` bytes a stream had charged come back to the spare; past [`SPARE`],
    /// the rest is refunded to the connection.
    #[inline]
    fn give_back(&self, less: usize) {
        self.spare
            .give_back(less, |surplus| self.budget.refund(surplus));
    }

    /// The session's own charge goes with it.
    pub(super) fn refund(&self, less: usize) {
        self.budget.refund(less);
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.budget.refund(self.spare.held());
    }
}

/// What a [`Pool`] holds charged for no stream, at most [`SPARE`].
#[derive(Default)]
struct Spare(Cell<usize>);

impl Spare {
    /// Whether `more` bytes fit: from the spare when it holds them, else all of the
    /// spare and the rest as `charge` says. A refusal leaves the spare as it was.
    #[inline]
    fn take(&self, more: usize, charge: impl FnOnce(usize) -> bool) -> bool {
        let spare = self.0.get();
        if more <= spare {
            self.0.set(spare - more);
            return true;
        }
        self.take_short(spare, more, charge)
    }

    /// [`Self::take`] past the spare: only what it lacks is charged.
    fn take_short(&self, spare: usize, more: usize, charge: impl FnOnce(usize) -> bool) -> bool {
        if !charge(more - spare) {
            return false;
        }
        self.0.set(0);
        true
    }

    /// `less` bytes come back; past [`SPARE`], the rest goes to `refund`.
    #[inline]
    fn give_back(&self, less: usize, refund: impl FnOnce(usize)) {
        let spare = self.0.get() + less;
        if spare <= SPARE {
            self.0.set(spare);
        } else {
            self.overflow(spare, refund);
        }
    }

    #[cold]
    #[inline(never)]
    fn overflow(&self, spare: usize, refund: impl FnOnce(usize)) {
        self.0.set(SPARE);
        refund(spare - SPARE);
    }

    fn held(&self) -> usize {
        self.0.get()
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
    /// Keeps encoded blocks in order across async server output-buffer waits.
    pub(super) header_turn: swoole_rs_phpcoroutines::channel::Channel<()>,
    /// Made on first use, with a lifetime cap independent of the first SETTINGS.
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
    /// The connection's budget, charged the session footprint before
    /// it was made, and refunded with it; its streams share it.
    budget: Option<Rc<Pool>>,
    /// The last new stream the budget refused, whose header block is still
    /// decoded (the HPACK table is the connection's) with no stream to hold it.
    refused: Cell<u32>,
}

impl Drop for SessionState {
    fn drop(&mut self) {
        if let Some(pool) = &self.budget {
            pool.refund(pool.budget.session_footprint());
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
    /// The session's share of the connection's budget, and what the stream has
    /// charged it: given back when the stream goes.
    budget: Option<Rc<Pool>>,
    charge: Charge,
}

/// What a stream has charged its connection's budget, and the part of it charged
/// ahead and not yet used.
struct Charge {
    charged: Cell<usize>,
    credit: Cell<usize>,
}

impl Charge {
    /// Whether `more` bytes of growth come out of the credit, which then spends them.
    #[inline]
    fn spend(&self, more: usize) -> bool {
        let credit = self.credit.get();
        if more > credit {
            return false;
        }
        self.credit.set(credit - more);
        true
    }

    /// Whether `more` bytes of growth fit: taken from the credit while it lasts,
    /// then charged a block ahead with `ahead` (or just the need with `need`, when
    /// only that fits).
    #[cfg(test)]
    fn take(
        &self,
        more: usize,
        ahead: impl FnOnce(usize) -> bool,
        need: impl FnOnce(usize) -> bool,
    ) -> bool {
        self.spend(more) || self.take_ahead(more, ahead, need)
    }

    /// Charging past the credit: a block ahead with `ahead`, or just the need with
    /// `need` when only that fits.
    fn take_ahead(
        &self,
        more: usize,
        ahead: impl FnOnce(usize) -> bool,
        need: impl FnOnce(usize) -> bool,
    ) -> bool {
        let credit = self.credit.get();
        let short = more - credit;
        let block = short.max(CHARGE_BLOCK);
        let block = if ahead(block) {
            block
        } else if need(short) {
            short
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
        if let Some(pool) = &self.budget {
            pool.give_back(self.charge.charged.get());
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

fn settings_array(settings: swoole_rs_http2::Http2Settings) -> [u32; 6] {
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
        let budget = budget.map(|budget| Rc::new(Pool::new(budget)));
        Self {
            fd,
            writer: (default_ctx.ctx().get(super::Field::CoSocket) != 0)
                .then(|| super::writer::Writer::new(budget.clone())),
            streams: Cell::default(),
            inflater: Decoder::new(MAX_DECODED_STRING),
            field: Cell::default(),
            deflater: Cell::default(),
            header_turn: swoole_rs_phpcoroutines::channel::Channel::new(),
            local: settings_array(sw_rs_http2_default_settings()),
            remote: settings_array(swoole_rs_http2::INITIAL_PEER_SETTINGS).map(Cell::new),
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

    /// Whether new stream `id` was refused by the budget, while its header block is
    /// still being decoded.
    pub(crate) fn refused(&self, id: u32) -> bool {
        id != 0 && self.refused.get() == id
    }

    /// The header block in progress ended: a refused stream's exemption ends with it,
    /// so a later HEADERS frame on that stream is handled as on any closed stream.
    pub(crate) fn end_header_block(&self) {
        self.refused.set(0);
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
        let (charged, credit) = match self.budget.as_deref() {
            // Without a budget (a coroutine socket's session), no charge ever runs out.
            None => (0, usize::MAX),
            Some(pool) if pool.take(STREAM_FOOTPRINT + CHARGE_BLOCK) => {
                (STREAM_FOOTPRINT + CHARGE_BLOCK, CHARGE_BLOCK)
            }
            Some(pool) if pool.charge(STREAM_FOOTPRINT, "HTTP/2 stream") => (STREAM_FOOTPRINT, 0),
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
            budget: self.budget.clone(),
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
        self.charge.spend(more) || self.charge_ahead(more, what)
    }

    /// [`Self::charge`] past the stream's credit.
    #[cold]
    #[inline(never)]
    fn charge_ahead(&self, more: usize, what: &str) -> bool {
        let pool = self.budget.as_deref();
        self.charge.take_ahead(
            more,
            |block| pool.is_none_or(|pool| pool.take(block)),
            |short| pool.is_none_or(|pool| pool.charge(short, what)),
        )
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
/// A connection with a `budget` is charged the session footprint first.
///
/// # Errors
/// `default_ctx` back, to refuse the connection on, when its budget can't admit it.
pub(crate) fn session_new(
    fd: i64,
    default_ctx: Hold,
    max_body_size: u32,
    handle: Handler,
    budget: Option<Budgeted>,
) -> Result<Session, Hold> {
    if let Some(session) = SessionState::find(fd) {
        return Ok(session);
    }
    if let Some(budget) = &budget
        && !budget.charge(budget.session_footprint(), "HTTP/2 session")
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
    session.terminating.set(true);
    if let Some(turn) = session.header_turn.release() {
        bailout::defer(turn.close().map(|_| ()));
    }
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

    /// A stream's growth takes the credit it charged ahead first, then charges the
    /// connection a block ahead, or only what it needs when only that fits.
    #[test]
    fn a_stream_charges_ahead_and_spends_its_credit() {
        // The connection's budget: what is charged, against a limit.
        let (held, limit) = (Cell::new(0), CHARGE_BLOCK + 110);
        let admit = |more: usize| {
            let fits = held.get() + more <= limit;
            if fits {
                held.set(held.get() + more);
            }
            fits
        };
        let charge = Charge {
            charged: Cell::new(0),
            credit: Cell::new(0),
        };
        assert!(charge.take(10, admit, admit), "a block ahead");
        assert_eq!(
            (charge.charged.get(), charge.credit.get()),
            (CHARGE_BLOCK, CHARGE_BLOCK - 10)
        );
        assert_eq!(held.get(), CHARGE_BLOCK, "the block counts as held");
        assert!(charge.take(100, admit, admit), "from the credit");
        assert_eq!(held.get(), CHARGE_BLOCK, "nothing more charged");
        assert!(
            charge.take(CHARGE_BLOCK, admit, admit),
            "past the credit, only the need fits"
        );
        assert_eq!(held.get(), CHARGE_BLOCK + 110);
        assert_eq!(charge.credit.get(), 0);
        assert!(!charge.take(1, admit, admit), "past the budget");
        assert_eq!(charge.charged.get(), CHARGE_BLOCK + 110, "what is refunded");
    }

    /// A stream's charge comes back to the session's spare, which the next stream
    /// takes without charging the connection; past one stream's charge the rest is
    /// refunded.
    #[test]
    fn a_session_keeps_one_streams_charge_for_the_next() {
        let spare = Spare::default();
        let mut charged = 0;
        let mut refunded = 0;
        assert!(spare.take(SPARE, |more| {
            charged += more;
            true
        }));
        assert_eq!(
            (charged, spare.held()),
            (SPARE, 0),
            "the first stream is charged"
        );
        spare.give_back(SPARE, |less| refunded += less);
        assert_eq!((refunded, spare.held()), (0, SPARE), "kept for the next");
        assert!(spare.take(SPARE, |_| unreachable!("taken from the spare")));
        assert_eq!(spare.held(), 0);
        spare.give_back(SPARE, |less| refunded += less);
        spare.give_back(100, |less| refunded += less);
        assert_eq!(
            (refunded, spare.held()),
            (100, SPARE),
            "past one stream, refunded"
        );
        assert!(
            !spare.take(SPARE + 1, |_| false),
            "past the spare, the budget decides"
        );
        assert_eq!(spare.held(), SPARE, "a refusal takes nothing");
    }

    /// A take past the spare uses all of it and charges the connection only what it
    /// lacks; when even that is refused, the spare is left as it was.
    #[test]
    fn a_take_past_the_spare_charges_only_what_it_lacks() {
        let spare = Spare::default();
        spare.give_back(100, |_| unreachable!("within one stream's charge"));
        let mut asked = Vec::new();
        assert!(spare.take(150, |more| {
            asked.push(more);
            more <= 50
        }));
        assert_eq!(
            (asked.as_slice(), spare.held()),
            (&[50][..], 0),
            "the spare and 50"
        );
        spare.give_back(100, |_| unreachable!("within one stream's charge"));
        assert!(!spare.take(150, |more| {
            asked.push(more);
            more < 50
        }));
        assert_eq!(
            (asked.as_slice(), spare.held()),
            (&[50, 50][..], 100),
            "refused, kept"
        );
    }

    /// A compact Cookie of many pairs is charged what its `$cookie` entries and
    /// joined copy hold, beyond the one entry every field is charged.
    #[test]
    fn a_cookie_is_charged_at_its_expanded_size() {
        let cookie = b"a=1;b=2;c=3;d=4;e=5;f=6;g=7;h=8";
        assert_eq!(
            cookie_footprint(cookie, 64),
            8 * FIELD_OVERHEAD + cookie.len() + 2,
            "eight entries and the joined copy"
        );
        assert_eq!(
            cookie_footprint(b"a=1", 64),
            FIELD_OVERHEAD + 3 + 2,
            "one pair"
        );
    }

    /// A bracketed cookie name is charged an array per level it nests, up to the
    /// nesting level, past which PHP builds nothing deeper.
    #[test]
    fn a_cookie_is_charged_for_the_arrays_its_name_nests() {
        let cookie = b"a[b][c][d]=1";
        let flat = FIELD_OVERHEAD + cookie.len() + 2;
        assert_eq!(
            cookie_footprint(cookie, 64),
            flat + 3 * NESTED_ARRAY_FOOTPRINT
        );
        assert_eq!(
            cookie_footprint(cookie, 2),
            flat + 2 * NESTED_ARRAY_FOOTPRINT,
            "capped"
        );
        assert_eq!(cookie_footprint(cookie, 0), flat, "nests nothing");
        for (name, levels) in [
            (&b" x[1]=v"[..], 1),
            (b"[a]=v", 0),
            (b"a[b=v", 0),
            (b"a[b]c[d]=v", 1),
            (b"a[]=v", 1),
            (b"a=[b][c]", 0),
        ] {
            assert_eq!(nested_arrays(name, 64), levels, "{}", name.escape_ascii());
        }
    }

    #[test]
    fn a_session_starts_from_the_default_settings() {
        // header_table_size, enable_push, max_concurrent_streams,
        // init_window_size, max_frame_size, max_header_list_size.
        let local = settings_array(sw_rs_http2_default_settings());
        assert_eq!(local, [4096, 0, 128, 65535, 16384, u32::MAX]);
        assert_eq!(local[INIT_WINDOW_SIZE], 65535);
        let peer = settings_array(swoole_rs_http2::INITIAL_PEER_SETTINGS);
        assert_eq!(peer, [4096, 1, u32::MAX, 65535, 16384, u32::MAX]);
    }
}
