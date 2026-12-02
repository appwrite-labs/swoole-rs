//! A native `Server`'s Rust-owned records, read straight from its pointer by
//! the crates that bind it (phpserver), without a native call.
//!
//! A `Server *` is `object.rs`'s record, which starts `{ state, config, tables }`, and a `ListenPort *` is the box of the port's settings.
//! `ServerGS` is `shared::ServerShared`.
use crate::Mode;
use crate::port_config::PortConfig;
use crate::records::Lookup;
use crate::{Connection, ServerConfig, ServerCounters, ServerState};
use core::ffi::{c_int, c_long, c_void};
use core::marker::PhantomData;
use core::sync::atomic::{AtomicU32, Ordering};
use std::ffi::CString;
use std::sync::Arc;
use swoole_rs_corebase::process::process_pool::{PoolRecord, PoolRef};
use swoole_rs_corebase::process::server_workers::{ServerWorkers, swr_v1_process_server_worker};
use swoole_rs_corebase::process::worker_record::{Worker, WorkerRecord};
use swoole_rs_corebase::reactor::{Heap, Socket};
use swoole_rs_corebase::tls::socket_pair::SocketPair;
use swoole_rs_corebase::worker_registry::WorkerRegistry;

/// Copied connection metadata; no connection or socket borrow crosses into PHP.
pub struct ClientInfo {
    pub uid: u32,
    pub worker_id: c_int,
    pub websocket_status: Option<swoole_rs_corebase::WebSocketStatus>,
    pub ssl_client_cert: Option<Vec<u8>>,
    pub server_port: Option<c_int>,
    pub server_fd: c_int,
    pub socket_fd: c_int,
    pub socket_type: c_int,
    pub address: swoole_rs_corebase::net_types::SocketAddress,
    pub reactor_id: u8,
    pub connect_time: f64,
    pub last_recv_time: f64,
    pub last_send_time: f64,
    pub last_dispatch_time: f64,
    pub close_errno: u16,
    pub recv_queued_bytes: u32,
    pub send_queued_bytes: u32,
}

/// The head of every `Server`: Rust alone reads it, through [`ServerObject`]'s first
/// field, so only that object fixes its place, not its own layout.
pub(crate) struct Fields {
    state: *const ServerState,
}

/// A `Server *`: the head C++ and [`Server`] read.
/// It owns the state it names, which it frees when it drops, so a borrowed object
/// is a live server ([`Server::of_object`]).
// `repr(C)`: read through a pointer to its leading fields (`Fields`).
#[repr(C)]
pub(crate) struct ServerObject {
    head: Fields,
    tables: *mut crate::ServerTables,
    /// The state `head` names, freed with the object.
    state: Arc<ServerState>,
}

impl ServerObject {
    /// The object over `state`, which it owns from now on.
    pub(crate) fn new(state: Box<ServerState>) -> Self {
        let tables = state.tables();
        let state = Arc::<ServerState>::from(state);
        Self {
            head: Fields {
                state: Arc::as_ptr(&state),
            },
            tables,
            state,
        }
    }
}

#[cfg(test)]
impl Fields {
    /// A head over `state`, as a server's own: a test's server. It keeps the
    /// `Rc`'s own pointer, as [`ServerObject::new`] keeps the `Arc`'s.
    pub(crate) fn of(state: &std::rc::Rc<ServerState>) -> Self {
        Self {
            state: std::rc::Rc::as_ptr(state),
        }
    }
}

/// A live `Server`, borrowed for `'a`. [`Server::from_raw`] is the one unsafe
/// step; the reads it then allows are safe, and only the methods that hand out
/// `&mut` to state other threads share, or take another raw pointer, stay unsafe.
#[derive(Clone, Copy)]
pub struct Server<'a> {
    raw: *mut c_void,
    live: PhantomData<&'a Fields>,
}

/// The global hooks of a server: those whose callbacks take the server alone, and
/// the worker hooks, whose take `{ server, worker id }`.
#[derive(Clone, Copy)]
pub enum ServerHook {
    BeforeStart,
    BeforeShutdown,
    AfterShutdown,
    BeforeCreate,
    AfterCreate,
    /// Worker `id`'s start.
    BeforeWorkerStart(u32),
    /// Worker `id`'s stop.
    BeforeWorkerStop(u32),
}

impl<'a> Server<'a> {
    /// `if (swoole_isset_hook(hook)) swoole_call_hook(hook, arg)`, `arg` the server or,
    /// for a worker hook, `Worker_global_hook`'s `{ server, worker id }`.
    pub fn call_hook(self, hook: ServerHook) {
        use swoole_rs_corebase::HookType;
        let (kind, worker) = match hook {
            ServerHook::BeforeStart => (HookType::BEFORE_SERVER_START, None),
            ServerHook::BeforeShutdown => (HookType::BEFORE_SERVER_SHUTDOWN, None),
            ServerHook::AfterShutdown => (HookType::AFTER_SERVER_SHUTDOWN, None),
            ServerHook::BeforeCreate => (HookType::BEFORE_SERVER_CREATE, None),
            ServerHook::AfterCreate => (HookType::AFTER_SERVER_CREATE, None),
            ServerHook::BeforeWorkerStart(id) => (HookType::BEFORE_WORKER_START, Some(id)),
            ServerHook::BeforeWorkerStop(id) => (HookType::BEFORE_WORKER_STOP, Some(id)),
        };
        if !swoole_rs_corebase::swoole_isset_hook(kind) {
            return;
        }
        let mut args: [*mut c_void; 2] = [self.raw, core::ptr::null_mut()];
        let arg = match worker {
            None => self.raw,
            Some(id) => {
                args[1] = core::ptr::without_provenance_mut(id as usize);
                args.as_mut_ptr().cast()
            }
        };
        // SAFETY: the server hooks' callbacks take the server, which is live, and the
        // worker hooks' `{ server, worker id }`, which lives for the call.
        unsafe { swoole_rs_corebase::swoole_call_hook(kind, arg) };
    }

    /// The server at `serv`.
    ///
    /// # Safety
    /// `serv` is a live `Server` for `'a`, and the server's own synchronization
    /// keeps writers of its configuration and counters apart from the references
    /// the safe readers return.
    #[must_use]
    pub unsafe fn from_raw(serv: *mut c_void) -> Self {
        Self {
            raw: serv,
            live: PhantomData,
        }
    }

    /// `f` over the server this thread's reactor serves, or `None` when it serves
    /// none: a reactor holds its server while it runs it.
    pub fn with_reactor<R>(f: impl FnOnce(Server<'_>) -> R) -> Option<R> {
        crate::reactor_handle::Reactor::current()?.server().map(f)
    }

    /// The server `object` is, live as long as the borrow.
    pub(crate) fn of_object(object: &'a ServerObject) -> Self {
        Self {
            raw: core::ptr::from_ref(object).cast_mut().cast(),
            live: PhantomData,
        }
    }

    fn fields(self) -> &'a Fields {
        // SAFETY: the head of a live Server, per the module comment and `from_raw`'s caller.
        unsafe { &*self.raw.cast::<Fields>() }
    }

    /// `serv` itself, for the native-shaped calls that still take it.
    #[must_use]
    pub fn raw(self) -> *mut c_void {
        self.raw
    }

    /// The server's Rust-owned state.
    pub(crate) fn state(self) -> &'a ServerState {
        // SAFETY: the state lives as long as the server.
        unsafe { &*self.fields().state }
    }

    /// `serv->ports`, in listen order.
    #[must_use]
    pub fn ports(self) -> &'a crate::state::Ports {
        &self.state().ports
    }

    /// `serv->onX = f`: the slot `callback` names now calls its fn, a Rust
    /// `extern "C"` fn taking a `ctx` it ignores and then the member's own
    /// arguments (its `Server *` is a `Server`). Only the slot's fn is replaced,
    /// atomically, and nothing is freed, so a thread that calls the slot meanwhile
    /// runs the old fn or the new one with a live context.
    pub fn set_callback(self, callback: crate::callbacks::Callback) {
        self.state().callbacks.set(callback);
    }

    /// `serv->onX != nullptr` of callback `slot`.
    #[must_use]
    pub fn has_callback(self, slot: crate::callbacks::CallbackKind) -> bool {
        self.state().callbacks.slot(slot).is_set()
    }

    /// The server's configuration.
    #[must_use]
    pub fn config(self) -> &'a ServerConfig {
        self.state().config_ref()
    }

    /// `set_allocator(allocator)` on the server's own `MessageBus`, or with
    /// `worker` on `get_worker_message_bus()`: the bus allocates its packets with
    /// `allocator` from now on.
    pub fn set_bus_allocator(self, worker: bool, allocator: swoole_rs_corebase::TrustedAllocator) {
        let state = self.state();
        if worker {
            state.with_worker_bus(|bus| bus.set_allocator(allocator));
        } else {
            state.message_bus_record().set_allocator(allocator);
        }
    }

    /// `upload_tmp_dir = dir`.
    pub fn set_upload_tmp_dir(self, dir: &[u8]) {
        self.state().set_upload_tmp_dir(dir);
    }

    /// `serv-><text> = value` for text member `kind`.
    pub fn set_text(self, kind: crate::ServerText, value: &[u8]) {
        self.state().set_text(kind, value);
    }

    /// `insert(value)` into a static handler collection.
    pub fn insert_static_string(self, collection: crate::StaticCollection, value: &[u8]) {
        crate::static_config::config(
            &self.state().static_config,
            collection,
            crate::static_config::Op::Insert(value),
        );
    }

    /// `url_rewrite_rules`: add one rule.
    ///
    /// # Errors
    ///
    /// [`swoole_rs_http::Unsupported`] for a regex upstream would run and this server
    /// can't (a backreference or lookahead), which is added and never matches.
    pub fn add_rewrite_rule(
        self,
        pattern: &[u8],
        replacement: &[u8],
    ) -> Result<(), swoole_rs_http::Unsupported> {
        crate::static_config::add_rewrite_rule(&self.state().static_config, pattern, replacement)
    }

    /// `f` over a static handler collection: whether it is set, and its values.
    pub fn static_strings<R>(
        self,
        collection: crate::StaticCollection,
        f: impl FnOnce(bool, &[Arc<[u8]>]) -> R,
    ) -> R {
        crate::static_config::strings(&self.state().static_config, collection, f)
    }

    /// `apply_rewrite_rules` on a static context: true when a rule applied.
    ///
    /// # Errors
    /// Returns the byte limit when a rewritten URL is too long to serve.
    pub fn static_rewrite(
        self,
        context: &mut swoole_rs_http::HttpStaticContext,
    ) -> Result<bool, usize> {
        crate::static_config::apply_rewrite_rules(&self.state().static_config, context)
    }

    /// `document_root`.
    #[must_use]
    pub fn document_root(self) -> std::sync::Arc<[u8]> {
        self.state().text(crate::ServerText::DocumentRoot)
    }

    /// `upload_tmp_dir.c_str()`: the directory up to its first NUL.
    #[must_use]
    pub fn upload_tmp_dir(self) -> CString {
        self.state().upload_tmp_dir()
    }

    /// `http_compression_types` lists `kind`; `None` asks whether it lists any.
    #[must_use]
    pub fn compression_type(self, kind: Option<&[u8]>) -> bool {
        use crate::static_config::{Op, config};
        let configs = &self.state().static_config;
        let op = |operation| {
            config(
                configs,
                crate::StaticCollection::CompressionTypes,
                operation,
            )
        };
        let types = op(Op::Enabled) != 0;
        match kind {
            Some(kind) if types => op(Op::Find(kind)) != op(Op::Count),
            _ => types,
        }
    }

    /// The shared counters (`serv->gs`).
    #[must_use]
    pub fn counters(self) -> &'a ServerCounters {
        &crate::shared::ServerShared::of(self).counters
    }

    /// The scan bounds of this server's connection table.
    #[must_use]
    pub fn fd_bounds(self) -> &'a crate::shared::FdBounds {
        self.state().fd_bounds(self.counters())
    }

    /// `Server::is_started()`.
    #[must_use]
    pub fn is_started(self) -> bool {
        self.counters().start.load(Ordering::Relaxed)
    }

    /// `Server::is_single_worker()`: one event worker, which the master runs itself.
    #[must_use]
    pub fn is_single_worker(self) -> bool {
        let config = self.config();
        config.worker_num.get() == 1
            && config.task_worker_num.get() == 0
            && config.max_request.get() == 0
            && self.user_worker_num() == 0
    }

    /// A single base-mode worker's server that this process ran and never
    /// destroyed: worker 0 records its pid as the master's, and `destroy` drops
    /// the factory. Its event worker pool is this process's alone.
    #[must_use]
    pub fn ran_its_single_worker_here(self) -> bool {
        let config = self.config();
        config.mode_ == Mode::Base
            && self.is_single_worker()
            && self.counters().master_pid.load(Ordering::Relaxed)
                == std::process::id().cast_signed()
            && !config.factory_.get().is_null()
    }

    /// `Server::is_worker_thread()`: thread mode, on a worker thread.
    #[must_use]
    pub fn is_worker_thread(self) -> bool {
        self.config().mode_ == Mode::Thread
            && swoole_rs_corebase::thread_kind() == crate::THREAD_WORKER
    }

    /// `Server::get_connection_num()`: the per-worker cells when there are any.
    #[must_use]
    pub fn connection_num(self) -> usize {
        self.connections(&self.counters().connection_num, self.cells())
    }

    /// The sum of a record's per-worker connection `cells`, or its one shared
    /// `total` when it has none.
    fn connections(self, total: &AtomicU32, cells: &'a [AtomicU32]) -> usize {
        if cells.is_empty() {
            return total.load(Ordering::Relaxed) as usize;
        }
        (0..self.config().worker_num.get() as usize)
            .filter_map(|id| self.cell(cells, id))
            .map(|cell| cell.load(Ordering::Relaxed) as usize)
            .fold(0, usize::wrapping_add)
    }

    /// Event worker `id`'s cell of one of the server's records' per-worker connection
    /// `cells`; `None` without cells, or past the last event worker.
    fn cell(self, cells: &'a [AtomicU32], id: usize) -> Option<&'a AtomicU32> {
        cells
            .get(id)
            .filter(|_| id < self.config().worker_num.get() as usize)
    }

    /// The server's per-worker connection counts; none when it keeps one total.
    fn cells(self) -> &'a [AtomicU32] {
        self.state().tables_ref().connection_nums.records()
    }

    /// Event worker `id`'s count of the server's connections (base mode's
    /// `gs->connection_nums[id]`), if the server counts them per worker.
    pub(crate) fn worker_connections(self, id: usize) -> Option<&'a AtomicU32> {
        self.cell(self.cells(), id)
    }

    /// Event worker `id`'s count of `port`'s connections, as [`Self::worker_connections`];
    /// `port` is one of this server's.
    pub(crate) fn port_worker_connections(
        self,
        port: Port<'a>,
        id: usize,
    ) -> Option<&'a AtomicU32> {
        self.cell(port.config().cells(), id)
    }

    /// `Server::get_connection_verify(session_id)`.
    #[must_use]
    pub fn verified(self, session_id: i64) -> Option<Connection<'a>> {
        self.state().connection(session_id, Lookup::Verified)
    }

    /// Whether the current generation is TLS-ready and has no close request.
    #[must_use]
    pub fn session_exists(self, session_id: c_long) -> bool {
        let Some(conn) = self.verified(session_id) else {
            return false;
        };
        let _guard_slot = conn.hold_slot();
        conn.current_session(session_id)
            && (!conn.ssl() || conn.ssl_ready())
            && !conn.close_requested()
    }

    /// Change heartbeat protection only while this generation is available.
    #[must_use]
    pub fn protect_session(self, session_id: c_long, value: bool) -> bool {
        let Some(conn) = self.verified(session_id) else {
            return false;
        };
        let _guard_slot = conn.hold_slot();
        if !conn.current_session(session_id)
            || (conn.ssl() && !conn.ssl_ready())
            || conn.close_requested()
        {
            return false;
        }
        conn.set_protect(value);
        true
    }

    /// Bind an unbound, TLS-ready generation; a closing generation remains bindable.
    #[must_use]
    pub fn bind_session(self, session_id: c_long, uid: u32) -> bool {
        let Some(conn) = self.verified(session_id) else {
            return false;
        };
        let _guard_slot = conn.hold_slot();
        if !conn.current_session(session_id) || (conn.ssl() && !conn.ssl_ready()) || conn.uid() != 0
        {
            return false;
        }
        conn.set_uid(uid);
        true
    }

    /// Pin the generation while copying metadata and this worker's certificate.
    #[must_use]
    pub fn client_info(self, session_id: c_long) -> Option<ClientInfo> {
        let conn = self.verified(session_id)?;
        let _guard_slot = conn.hold_slot();
        if !conn.current_session(session_id) || (conn.ssl() && !conn.ssl_ready()) {
            return None;
        }
        let port = self.port_of_server_fd(conn.server_fd());
        Some(ClientInfo {
            uid: conn.uid(),
            worker_id: conn.worker_id(),
            websocket_status: port
                .filter(|port| port.open_websocket_protocol.get())
                .map(|_| conn.websocket_status()),
            ssl_client_cert: conn.with_client_cert(<[u8]>::to_vec),
            server_port: port.map(|port| port.port.get()),
            server_fd: conn.server_fd(),
            socket_fd: conn.fd(),
            socket_type: conn.socket_type().0,
            address: conn.info(),
            reactor_id: conn.reactor_id(),
            connect_time: conn.connect_time(),
            last_recv_time: conn.last_recv_time(),
            last_send_time: conn.last_send_time(),
            last_dispatch_time: conn.last_dispatch_time(),
            close_errno: conn.close_errno(),
            recv_queued_bytes: conn.recv_queued_bytes().load(Ordering::Relaxed),
            send_queued_bytes: conn.send_queued_bytes(),
        })
    }

    /// Copy expired sessions under their slot locks, marking forced closes for the caller to dispatch.
    #[must_use]
    pub fn heartbeat(self, now: f64, close: bool) -> Vec<c_long> {
        let mut expired = Vec::new();
        for fd in self.state().connection_fds().into_iter().flatten() {
            if let Some(conn) = self.state().connection(c_long::from(fd), Lookup::Iterated) {
                let guard = conn.hold_slot();
                let session_id = conn.session_id();
                let idle = conn.current_session(session_id)
                    && !conn.close_requested()
                    && (!conn.ssl() || conn.ssl_ready())
                    && !self.healthy(now, conn);
                if idle && close {
                    conn.begin_close(crate::CloseReason::IdleTimeout);
                    conn.set_close_force(true);
                }
                drop(guard);
                if idle {
                    expired.push(session_id);
                }
            }
        }
        expired
    }

    /// Whether this is the process's running server (`SwooleG.server`): a view kept
    /// past the server's end (its object freed, or another server made since) is
    /// not, and reads nothing of it.
    #[must_use]
    pub fn running(self) -> bool {
        swoole_rs_corebase::swr_v1_core_server() == self.raw
    }

    /// The connection on `fd` while the server is [running](Self::running) and the
    /// slot is still `session_id`'s, active: none once the server is not running,
    /// once its tables are unmapped (their lookups find no slot), or once a close
    /// freed the slot or an accept gave it to another session.
    #[must_use]
    pub fn session_at_while_running(self, fd: c_int, session_id: i64) -> Option<Connection<'a>> {
        if !self.running() {
            return None;
        }
        let conn = self.state().tables_ref().connection_at(fd)?;
        (conn.is_active() && conn.session_id() == session_id).then_some(conn)
    }

    /// `Server::get_connection_by_session_id(session_id)`: the matching generation,
    /// including a closing connection whose slot has not been released.
    #[must_use]
    pub fn by_session(self, session_id: i64) -> Option<Connection<'a>> {
        self.state().connection(session_id, Lookup::BySession)
    }

    /// `session_list`'s slot for session `id`, or `None` before the list is mapped.
    #[must_use]
    pub fn session(self, id: c_long) -> Option<crate::Session<'a>> {
        self.state().session(id)
    }

    /// Copy the session and listener from the same active, ready generation.
    #[must_use]
    pub fn iterated(self, fd: c_int) -> Option<(c_long, c_int)> {
        let conn = self
            .state()
            .connection(c_long::from(fd), Lookup::Iterated)?;
        let _guard = conn.hold_slot();
        let id = conn.session_id();
        (id > 0
            && conn.current_session(id)
            && !conn.close_requested()
            && (!conn.ssl() || conn.ssl_ready()))
        .then(|| (id, conn.server_fd()))
    }

    /// Sessions following the requested cursor within one descriptor bounds snapshot.
    #[must_use]
    pub fn client_list(self, cursor: c_long, mut count: c_long) -> Option<Vec<c_long>> {
        let bounds = self.state().connection_fds()?;
        let start = if cursor == 0 {
            *bounds.start()
        } else {
            let conn = self.verified(cursor)?;
            let _guard = conn.hold_slot();
            if !conn.current_session(cursor) || (conn.ssl() && !conn.ssl_ready()) {
                return None;
            }
            conn.fd()
        };
        let mut sessions = Vec::new();
        for fd in (start..=*bounds.end()).skip(1) {
            if let Some((id, _)) = self.iterated(fd) {
                sessions.push(id);
                count = count.saturating_sub(1);
            }
            if count <= 0 {
                break;
            }
        }
        Some(sessions)
    }

    /// `Server::get_connection(fd)`.
    #[must_use]
    pub fn at(self, fd: c_int) -> Option<Connection<'a>> {
        self.state().connection(c_long::from(fd), Lookup::ByFd)
    }

    /// `field` of the connection at `key`; `None` for no slot.
    fn connection_field<T>(
        self,
        key: c_long,
        kind: Lookup,
        field: impl FnOnce(Connection<'a>) -> T,
    ) -> Option<T> {
        self.state().connection(key, kind).map(field)
    }

    /// `ListenPort::get_connection_num()` of one of the server's ports.
    #[must_use]
    pub fn port_connection_num(self, port: Port<'_>) -> usize {
        self.port_connections(port.config())
    }

    /// `ListenPort::get_connection_num()` of the port whose settings are `config`.
    pub(crate) fn port_connections(self, config: &PortConfig) -> usize {
        config
            .counters()
            .map_or(0, |gs| self.connections(&gs.connection_num, config.cells()))
    }

    /// `Server::get_max_connection()`.
    #[must_use]
    pub fn max_connection(self) -> u32 {
        self.state().tables_ref().max_connection()
    }

    /// `serv->get_task_worker_pool()`.
    #[must_use]
    pub fn task_pool(self) -> *mut PoolRecord {
        self.task_pool_ref().raw()
    }

    /// The server's task pool, to run pool operations on.
    #[must_use]
    pub fn task_pool_ref(self) -> PoolRef<'a> {
        crate::shared::ServerShared::of(self).task_pool()
    }

    /// The server's event pool, right after its task pool.
    #[must_use]
    pub fn event_pool_ref(self) -> PoolRef<'a> {
        crate::shared::ServerShared::of(self).event_pool()
    }

    /// The server's worker registry, which its configuration owns for the server's life.
    #[must_use]
    pub fn registry(self) -> &'a WorkerRegistry<crate::process_worker::ProcessWorker> {
        // A server's state gives its config the registry before any op runs.
        self.config()
            .worker_registry
            .as_deref()
            .unwrap_or_else(|| swoole_rs_corebase::fatal("a server without a worker registry"))
    }

    /// `Server::get_user_worker_num()`: the user workers added so far.
    #[must_use]
    pub fn user_worker_num(self) -> usize {
        self.registry().pending_count()
    }

    /// The server's worker arrays and counts.
    #[must_use]
    pub fn workers(self) -> ServerWorkers<'a> {
        let (config, tables) = (self.config(), self.state().tables_ref());
        // `create` maps `workers` with `worker_num` records, and the factory's start
        // `user_workers` with one per added user worker (`add_worker` refuses once the
        // factory exists).
        let array = |table: &'a crate::table::Table<WorkerRecord>, count: usize| {
            let records = table.records();
            records.get(..count).unwrap_or(records)
        };
        let (events, users) = (config.worker_num.get(), self.user_worker_num());
        ServerWorkers::new(
            (
                self.event_pool_ref(),
                array(&tables.workers, events as usize),
                events,
            ),
            (self.task_pool_ref(), config.task_worker_num.get()),
            (array(&tables.user_workers, users), users),
        )
    }

    /// `Server::get_worker(id)`: event workers, then task workers, then user
    /// workers; null past the last.
    #[must_use]
    pub fn worker(self, id: u16) -> *mut WorkerRecord {
        swr_v1_process_server_worker(&self.workers(), id)
    }

    /// [`Server::worker`]'s record, or `None` past the last.
    #[must_use]
    pub fn worker_record(self, id: u16) -> Option<Worker<'a>> {
        // An event worker once its pool holds the array, as `get` finds it, without
        // lending the other arrays: a task's reply looks its sender up so.
        if u32::from(id) < self.config().worker_num.get() {
            let pool = self.event_pool_ref();
            if !pool.workers().is_null() {
                return pool.worker(usize::from(id));
            }
        }
        self.workers().get(id)
    }

    /// The server's worker at `raw`: one of its event, task or user workers, or a
    /// user worker `add_worker` added; `None` for any other address.
    pub(crate) fn own_worker(self, raw: *const WorkerRecord) -> Option<Worker<'a>> {
        let workers = self.workers();
        let count = u64::from(workers.event_count())
            + u64::from(workers.task_count())
            + workers.user_count() as u64;
        let ids = (0..u16::try_from(count).unwrap_or(u16::MAX)).filter_map(|id| workers.get(id));
        let pending = (0..).map_while(|index| self.pending_worker(index));
        ids.chain(pending)
            .find(|worker| core::ptr::eq(worker.raw(), raw))
    }

    /// `SwooleWG.worker = worker`: this thread now runs `worker`, one of the server's
    /// own ([`Self::own_worker`]), or none. False, leaving the slot as it was, for any
    /// other record.
    pub(crate) fn enter_worker(self, worker: Option<Worker<'_>>) -> bool {
        let raw = match worker {
            None => core::ptr::null_mut(),
            Some(worker) => match self.own_worker(worker.raw()) {
                Some(own) => own.raw(),
                None => return false,
            },
        };
        // SAFETY: null, or one of the server's records: its arrays stay mapped, and an
        // added user worker live, until the server frees its workers, which it does
        // only after the loops of the workers it runs have ended.
        unsafe { swoole_rs_corebase::process::worker_globals::set_current_worker(raw) };
        true
    }

    /// Retain the native resources of a user worker for its thread's Process copy.
    #[must_use]
    pub fn user_worker_owner(self, index: usize) -> Option<crate::process_worker::ProcessWorker> {
        self.registry().pending(index).cloned()
    }

    /// The `index`th user worker `worker_methods::add_worker` added, or `None` past the
    /// last.
    pub(crate) fn pending_worker(self, index: usize) -> Option<Worker<'a>> {
        Some(self.registry().pending(index)?.get())
    }

    /// Worker `id`'s pipe socket, its master end or its worker end, or `None` while it has none.
    #[must_use]
    pub(crate) fn worker_pipe(self, id: u16, master: bool) -> Option<Heap<'a>> {
        worker_pipe(self.worker_record(id)?, master)
    }

    /// The listening socket of `serv->ports[index]`, or `None` past the last.
    #[must_use]
    pub(crate) fn port_socket_at(self, index: usize) -> Option<Heap<'a>> {
        // One of the server's live ports, whose socket it keeps open while it serves.
        self.port_at(index)?.config().listening_socket()
    }

    /// `Server::task_notify_pipe(worker_id)`, or `None`.
    #[must_use]
    pub fn task_notify_pipe(self, worker_id: u16) -> Option<&'a SocketPair> {
        self.state().task_pipe(worker_id.into())
    }

    /// The requested listener's descriptor and socket type. Session sockets and
    /// listeners of another protocol cannot be used for an explicit sendto.
    #[must_use]
    pub fn server_socket(self, fd: c_long, expected_type: c_int) -> Option<(c_int, c_int)> {
        let fd = c_int::try_from(fd).ok()?;
        let port = self.find_last_port(|config| {
            config.r#type == expected_type
                && config
                    .listening_socket()
                    .is_some_and(|socket| socket.fd() == fd)
        })?;
        port.with_socket(|socket| (socket.fd(), socket.read(|socket| socket.socket_type)))
    }

    /// The fd and `swSocketType` of the server's own datagram socket of `kind`
    /// (1 UDP, 2 UDP6, else the unix one): upstream's `udp_socket_ipv4`,
    /// `udp_socket_ipv6` or `dgram_socket`, the listener of the last port of that
    /// type added; `None` before one listens.
    #[must_use]
    pub fn dgram_socket(self, kind: u8) -> Option<(c_int, c_int)> {
        // `SW_SOCK_UDP`, `SW_SOCK_UDP6` and `SW_SOCK_UNIX_DGRAM`.
        let socket_type = match kind {
            1 => 2,
            2 => 4,
            _ => 6,
        };
        let port = self.find_last_port(|config| config.r#type == socket_type)?;
        port.with_socket(|s| (s.fd(), s.read(|s| s.socket_type)))
    }

    /// The last of `serv->ports` whose settings `wanted` accepts.
    fn find_last_port(self, wanted: impl Fn(&PortConfig) -> bool) -> Option<Port<'a>> {
        self.ports().iter().rev().find(|port| wanted(port.config()))
    }

    /// `Server::get_port_by_fd(fd)`: the `ListenPort` a connection arrived on.
    #[must_use]
    pub fn port_by_fd(self, fd: c_int) -> Option<Port<'a>> {
        let server_fd =
            self.connection_field(c_long::from(fd), Lookup::ByFd, Connection::server_fd)?;
        self.port_by_server_fd(server_fd)
    }

    /// `Server::get_port_by_server_fd(server_fd)`: the `ListenPort` listening on
    /// `server_fd`.
    #[must_use]
    pub fn port_by_server_fd(self, server_fd: c_int) -> Option<Port<'a>> {
        self.state().port_by_server_fd(server_fd)
    }

    /// The settings of the `ListenPort` listening on `server_fd`, if there is one.
    #[must_use]
    pub fn port_of_server_fd(self, server_fd: c_int) -> Option<&'a PortConfig> {
        self.port_by_server_fd(server_fd).map(Port::config)
    }

    /// The settings of the `ListenPort` connection `fd` arrived on, if there is one.
    #[must_use]
    pub fn port_of_fd(self, fd: c_int) -> Option<&'a PortConfig> {
        self.port_by_fd(fd).map(Port::config)
    }

    /// `Server::is_healthy_connection(now, conn)`: protected, never received, or
    /// received within its port's heartbeat idle time.
    #[must_use]
    pub fn healthy(self, now: f64, conn: Connection<'_>) -> bool {
        if conn.protect() || conn.last_recv_time() == 0.0 {
            return true;
        }
        // `get_port_by_session_id`.
        let Some(fd) = self.connection_field(conn.session_id(), Lookup::BySession, Connection::fd)
        else {
            return true;
        };
        let Some(port) = self.port_of_fd(fd) else {
            return true;
        };
        let idle = port.heartbeat_idle_time.get();
        idle == 0 || conn.last_recv_time() > now - f64::from(idle)
    }

    /// `serv->ports[index]`: the `ListenPort`s in listen order, `None` past the last
    /// (index 0 is `Server::get_primary_port()`).
    #[must_use]
    #[inline]
    pub fn port_at(self, index: usize) -> Option<Port<'a>> {
        self.ports().get(index)
    }

    /// `Server::get_port(port)`: the first port listening on `port` (any at 0).
    #[must_use]
    pub fn port_number(self, port: c_int) -> Option<Port<'a>> {
        self.find_port(|config| port == 0 || config.port.get() == port)
    }

    /// Look up a configured listener when a worker thread replays `Server::listen`.
    #[must_use]
    pub fn port_by_address(self, kind: c_int, host: &[u8], port: c_int) -> Option<Port<'a>> {
        let ssl = swoole_rs_corebase::constants::SocketFlag::SW_SOCK_SSL.bits();
        self.find_port(|config| {
            config.r#type == kind & !ssl
                && config.ssl == (kind & ssl != 0)
                && config.port.get() == port
                && config.host_bytes() == host
        })
    }

    /// The first of `serv->ports` whose settings `wanted` accepts.
    pub fn find_port(self, wanted: impl Fn(&PortConfig) -> bool) -> Option<Port<'a>> {
        self.ports().iter().find(|port| wanted(port.config()))
    }
}

impl ServerState {
    /// `Server::get_port_by_server_fd(server_fd)`: the `ListenPort` listening on
    /// `server_fd`.
    pub(crate) fn port_by_server_fd(&self, server_fd: c_int) -> Option<Port<'_>> {
        // A listening socket's record holds its port.
        self.connection(c_long::from(server_fd), Lookup::ByFd)?
            .port()
    }

    /// The server's port at `raw`, or `None` when `raw` is none of them: a listening
    /// socket's `object`, which, unlike its slot's, is a public field.
    pub(crate) fn listed_port(&self, raw: *mut c_void) -> Option<Port<'_>> {
        self.ports.iter().find(|port| port.raw() == raw)
    }
}

/// A live `ListenPort`, borrowed for `'a`: one of the server's [`crate::Ports`], whose
/// settings it reads. Laid out as the `ListenPort *` it names.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Port<'a>(&'a PortConfig);

impl<'a> From<&'a PortConfig> for Port<'a> {
    fn from(config: &'a PortConfig) -> Self {
        Self(config)
    }
}

impl<'a> Port<'a> {
    /// The `ListenPort *` itself, for the native-shaped calls that still take it.
    #[must_use]
    pub fn raw(self) -> *mut c_void {
        core::ptr::from_ref(self.0).cast_mut().cast()
    }

    /// The port's settings.
    #[must_use]
    pub fn config(self) -> &'a PortConfig {
        self.0
    }

    /// `port->protocol.package_max_length = length`.
    pub(crate) fn set_package_max_length(self, length: u32) {
        self.config()
            .protocol
            .update(|protocol| protocol.package_max_length = length);
    }
    /// `f` over the port's listening socket, or `None` before it has one (or after
    /// it closes). The socket can't outlive `f`: a port's socket closes while the port
    /// lives (`OP_PORT_CLOSE_SOCKET`), so no handle to it is kept past a read.
    pub fn with_socket<R>(self, f: impl FnOnce(Heap<'_>) -> R) -> Option<R> {
        // Live now, and the handle ends with `f`.
        self.config().listening_socket().map(f)
    }

    /// `ListenPort::get_fd()`.
    #[must_use]
    pub fn fd(self) -> c_int {
        self.with_socket(|socket| socket.fd()).unwrap_or(-1)
    }
}

pub use swoole_rs_corebase::process::worker_record::PipeEnd;

/// The `end` of `worker`'s pipe, or `None` while it has none. A pipe end's owner, its
/// pair, frees it, so a reactor may register it and a write that queues may too.
#[inline]
#[must_use]
pub fn worker_pipe_end(worker: Worker<'_>, end: PipeEnd) -> Option<Heap<'_>> {
    worker.pipe(end)
}

/// The master end (`master`) or the worker end of `worker`'s pipe, or `None` while
/// it has none.
#[inline]
#[must_use]
pub(crate) fn worker_pipe(worker: Worker<'_>, master: bool) -> Option<Heap<'_>> {
    worker_pipe_end(
        worker,
        if master {
            PipeEnd::Master
        } else {
            PipeEnd::Worker
        },
    )
}

/// A pipe end the server writes messages to: a worker's or a message bus's own record
/// of one. Their owners (the pair, the bus) free them, so a write that queues on one
/// may register it.
#[derive(Clone, Copy)]
pub(crate) struct PipeSocket<'a>(Heap<'a>);

impl<'a> PipeSocket<'a> {
    /// The master end (`master`) or the worker end of `worker`'s pipe.
    #[inline]
    pub(crate) fn of_worker(worker: Worker<'a>, master: bool) -> Option<Self> {
        worker_pipe(worker, master).map(Self)
    }

    /// `bus`'s own record of the pipe `end`, if it has one.
    #[inline]
    pub(crate) fn of_bus(bus: &'a swoole_rs_bus::MessageBus, end: PipeSocket<'_>) -> Option<Self> {
        bus.pipe(end.0.fd()).map(Self)
    }

    #[inline]
    pub(crate) fn socket(self) -> Heap<'a> {
        self.0
    }
}

/// The listening socket of `pool`'s stream IPC, or `None` without one.
#[must_use]
pub fn pool_ipc_listener(
    pool: PoolRef<'_>,
) -> Option<std::rc::Rc<swoole_rs_corebase::reactor::OwnedSocket>> {
    pool.ipc_listener()?.downcast().ok()
}

/// `sock->set_nonblock()`.
pub(crate) fn set_nonblock(sock: Socket<'_>) {
    let _ = sock.edit(|sock| sock.set_fd_option_or_warn(1, -1));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a single base-mode worker's own, undestroyed server has an event pool
    /// MSHUTDOWN may destroy: not another process's, a destroyed one, a process-mode
    /// one, or one with a manager or a task worker. Unit tests link no
    /// `swr_v1_server_new`, so the test lends the server its shared record.
    #[test]
    fn only_a_single_base_worker_that_ran_here_and_was_not_destroyed_counts() {
        let mut server = crate::TestServer::new();
        let config = server.config_mut();
        config.gs = crate::table::Table::calloc(1);
        config.mode_ = Mode::Base;
        config.worker_num.set(1);
        let mut factory = 0u8;
        config.factory_.set((&raw mut factory).cast());
        let serv = server.serv();
        let config = serv.config();
        let own = std::process::id().cast_signed();
        serv.counters().master_pid.store(own, Ordering::Relaxed);
        assert!(serv.ran_its_single_worker_here());
        serv.counters().master_pid.store(own + 1, Ordering::Relaxed);
        assert!(!serv.ran_its_single_worker_here(), "another process's");
        serv.counters().master_pid.store(own, Ordering::Relaxed);
        config.factory_.set(core::ptr::null_mut());
        assert!(!serv.ran_its_single_worker_here(), "destroyed");
        config.factory_.set((&raw mut factory).cast());
        server.config_mut().mode_ = Mode::Process;
        assert!(!server.serv().ran_its_single_worker_here(), "process mode");
        server.config_mut().mode_ = Mode::Base;
        let serv = server.serv();
        let config = serv.config();
        config.worker_num.set(2);
        assert!(
            !serv.ran_its_single_worker_here(),
            "a manager and two workers"
        );
        config.worker_num.set(1);
        config.task_worker_num.set(1);
        assert!(!serv.ran_its_single_worker_here(), "a task worker");
        config.task_worker_num.set(0);
        config.factory_.set(core::ptr::null_mut());
        server.config_mut().gs.free();
    }

    /// A port counts its connections in the per-worker cells when it has them, one
    /// per event worker, and in its one shared count otherwise.
    #[test]
    fn port_counts_use_the_shared_worker_cells_when_present() {
        use crate::PortCounters;
        let server = crate::TestServer::new();
        let serv = server.serv();
        let mut port = PortConfig::boxed(0);
        assert_eq!(serv.port_connections(&port), 0, "no counters yet");
        port.gs.fill(crate::table::Table::calloc(1));
        let counters: &PortCounters = port.counters().unwrap();
        counters.connection_num.store(99, Ordering::Relaxed);
        serv.config().worker_num.set(2);
        assert_eq!(serv.port_connections(&port), 99);
        port.connection_nums.fill(crate::table::Table::calloc(2));
        port.cells()[0].store(3, Ordering::Relaxed);
        port.cells()[1].store(5, Ordering::Relaxed);
        assert_eq!(serv.port_connections(&port), 8);
        serv.config().worker_num.set(0);
        assert_eq!(serv.port_connections(&port), 0);
        port.connection_nums.free();
        port.gs.free();
    }

    /// A worker hook gets `{ server, worker id }`; a server hook, the server.
    #[test]
    fn worker_hooks_get_the_server_and_the_workers_id() {
        use std::sync::Mutex;
        use swoole_rs_corebase::{HookType, swoole_add_hook};
        // Other tests' servers may run these hooks too: each call notes its server.
        static SEEN: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
        unsafe extern "C" fn worker(arg: *mut c_void) {
            // SAFETY: a worker hook's `{ server, worker id }`.
            let [serv, id] = unsafe { arg.cast::<[*mut c_void; 2]>().read() };
            SEEN.lock().unwrap().push((serv.addr(), id.addr()));
        }
        unsafe extern "C" fn server(arg: *mut c_void) {
            SEEN.lock().unwrap().push((arg.addr(), usize::MAX));
        }
        swoole_add_hook(HookType::BEFORE_WORKER_START, worker, 1);
        swoole_add_hook(HookType::BEFORE_WORKER_STOP, worker, 1);
        swoole_add_hook(HookType::AFTER_SERVER_CREATE, server, 1);
        let test = crate::TestServer::new();
        let serv = test.serv();
        serv.call_hook(ServerHook::BeforeWorkerStart(3));
        serv.call_hook(ServerHook::BeforeWorkerStop(4));
        serv.call_hook(ServerHook::AfterCreate);
        let raw = serv.raw().addr();
        let seen: Vec<_> = SEEN
            .lock()
            .unwrap()
            .iter()
            .filter(|&&(serv, _)| serv == raw)
            .map(|&(_, id)| id)
            .collect();
        assert_eq!(seen, [3, 4, usize::MAX]);
    }
}
