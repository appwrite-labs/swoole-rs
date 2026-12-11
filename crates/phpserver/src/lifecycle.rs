//! `Swoole\Server`'s object state and lifecycle: what upstream's
//! `ServerProperty` held (the Port objects, user processes, server callbacks and
//! command callables), the object's creation and release, `__construct`,
//! `start()` with `register_callback` and `on_before_start`, `addProcess`,
//! `addCommand` and `command`.
use crate::{
    callable::Callable,
    server::{SERVER, fatal, running, server},
    settings::{Stop, invalid_setting},
};
use std::{
    cell::{Cell, OnceCell},
    collections::{HashMap, VecDeque},
    ffi::{CStr, CString, c_int, c_void},
    ptr,
    rc::{Rc, Weak},
    sync::atomic::Ordering,
};
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::CellExt;
use swoole_rs_corebase::timer::Deadline;
use swoole_rs_phpcoroutines::{Coroutine, Waiter};
use swoole_rs_server::{
    server_methods, swr_v1_server_add_command, swr_v1_server_command, swr_v1_server_command_forget,
    view,
};
use swoole_rs_zend::host::callable::{Callable as Kept, Slots, SlotsRef};
use swoole_rs_zend::{
    ArrayMut, Call, Class, Custom, CustomClass, E_ERROR, E_WARNING, Message, Owned, Value, ZString,
    bailout, message, report,
};

/// What [`fact`] answers of a server.
#[derive(Clone, Copy)]
enum Fact {
    Started,
    Shutdown,
    WorkerThread,
    Master,
    ThreadMode,
    Reactor,
    EnableCoroutine,
    SendYield,
    HasOnClose,
    UnsafeEvents,
    HashDispatch,
}

/// The callback groups [`put`] installs on a server.
#[derive(Clone, Copy)]
pub(crate) enum Install {
    Control,
    Task,
    PipeMessage,
    BufferEmpty,
    Close,
    Receive,
    RedisReceive,
    UserWorkerStart,
    Allocators,
    AdminCommands,
}

/// A port's `open_*_protocol` switches.
#[derive(Clone, Copy, Default)]
struct Protocols {
    http: bool,
    websocket: bool,
    http2: bool,
    redis: bool,
}

/// Only HTTP.
const HTTP: Protocols = Protocols {
    http: true,
    websocket: false,
    http2: false,
    redis: false,
};

/// `Server::Command::REACTOR_THREAD`.
const COMMAND_REACTOR_THREAD: i64 = 1 << 2;
/// The server's own callbacks (`php_swoole_server_callback_type`), in slot order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum ServerCallback {
    Start,
    BeforeShutdown,
    Shutdown,
    WorkerStart,
    WorkerStop,
    BeforeReload,
    AfterReload,
    Task,
    Finish,
    WorkerExit,
    WorkerError,
    ManagerStart,
    ManagerStop,
    PipeMessage,
}
const CALLBACKS: usize = ServerCallback::PipeMessage as usize + 1;
pub(crate) use swoole_rs_ports::PortCallback;
/// Error codes.
const SW_ERROR_INVALID_PARAMS: c_int = swoole_rs_error::ErrorCode::SW_ERROR_INVALID_PARAMS as c_int;
const SW_ERROR_PHP_RUNTIME_NOTICE: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_PHP_RUNTIME_NOTICE as c_int;
const SW_ERROR_OPERATION_NOT_SUPPORT: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_OPERATION_NOT_SUPPORT as c_int;
const SW_ERROR_SERVER_UNRELATED_THREAD: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_SERVER_UNRELATED_THREAD as c_int;
/// What kind of Server an object is, its most derived class.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Server,
    Http,
    WebSocket,
    Redis,
}

/// What `start()` checks of a `ListenPort`.
struct PortFacts<'a> {
    port: view::Port<'a>,
    protocols: Protocols,
    dgram: bool,
    stream: bool,
    ssl: bool,
    ssl_verify_without_ca: bool,
}

/// What the Server and Port objects show of a `ListenPort`.
struct PortInfo {
    host: Vec<u8>,
    port: i64,
    kind: i64,
    fd: i64,
    ssl: bool,
}

impl PortInfo {
    fn of(port: view::Port<'_>) -> Self {
        let config = port.config();
        Self {
            host: config.host_bytes().to_vec(),
            port: config.port.get().into(),
            kind: config.r#type.into(),
            fd: port.fd().into(),
            ssl: config.ssl,
        }
    }
}

// crates/server's `new Server(mode)`, `delete serv` and the admin commands;
// `Swoole\Process` (crates/phpprocess) and its object's `Worker`, an `E_ERROR` for an
// unconstructed one; and a copy of `sw_error`.
use swoole_rs_error::last_error_message;
use swoole_rs_phpprocess::retained_worker;
use swoole_rs_server::{Mode, SharedServer, admin_register};

/// What kind of Server `object` is.
fn kind(object: ServerObject<'_>) -> Kind {
    let value = object.value();
    let http = swoole_rs_phpswoole::families().map(|families| &families.http);
    if value.instance_of(&crate::server::REDIS_SERVER) {
        Kind::Redis
    } else if http.is_some_and(|http| value.instance_of((http.websocket_class)())) {
        Kind::WebSocket
    } else if http.is_some_and(|http| value.instance_of((http.server_class)())) {
        Kind::Http
    } else {
        Kind::Server
    }
}

/// `serv->start()` inside `zend_try`: the server runs PHP's callbacks, and one
/// may bail out.
fn start_server(serv: view::Server<'_>) -> Result<bool, bailout::Bailout> {
    let mut started = false;
    swoole_rs_phpprocess::with_php_server_loop(|| {
        swoole_rs_zend::contain_with(|| started = server_methods::start(serv))
    })?;
    Ok(started)
}

/// Why `addProcess` added no worker.
enum AddFailed {
    /// An unconstructed process raised its error, which is deferred.
    Bailed,
    /// A thread that is not a user worker.
    UnrelatedThread,
    /// The server's `add_worker` refused it.
    Refused,
}

/// `addProcess`'s worker: its id.
fn add_worker(serv: view::Server<'_>, process: &Value) -> Result<i64, AddFailed> {
    if fact(serv, Fact::WorkerThread) {
        if crate::server::worker_type() != Some(crate::server::WorkerType::User) {
            return Err(AddFailed::UnrelatedThread);
        }
        let id = swoole_rs_corebase::process::methods::swoole_get_worker_id();
        if let Some(worker) = serv.worker_record(id.c_cast::<u16>()) {
            worker.set_redirect_stdin(false);
            worker.set_redirect_stdout(false);
            worker.set_redirect_stderr(false);
        }
        let config = serv.config();
        return Ok(i64::from(id)
            - i64::from(config.worker_num.get())
            - i64::from(config.task_worker_num.get()));
    }
    let worker = retained_worker(process).ok_or(AddFailed::Bailed)?;
    swoole_rs_server::worker_methods::add_worker(serv, worker)
        .map(i64::from)
        .ok_or(AddFailed::Refused)
}

/// `send_yield`'s coroutines waiting on one session, each in its own wait.
type Queue = VecDeque<Rc<Waiter>>;

/// A session's [`Queue`], shared by its waiters and whoever wakes them; taken
/// out and put back with nothing in between that yields or runs PHP code.
pub(crate) type Waiters = Rc<Cell<Queue>>;

/// `send_coroutine_map`: `send_yield`'s waiting coroutines by session.
type SendWaiters = HashMap<i64, Waiters>;

/// The server-level callbacks' slots, each taken out and put back on its own.
type Callbacks = [Cell<Option<Callable>>; CALLBACKS];

/// Every slot empty.
const fn no_callbacks() -> Callbacks {
    [const { Cell::new(None) }; CALLBACKS]
}

/// What the cycle collector is told the object holds (`server_get_gc`): the
/// server-level callbacks; the Port objects, each held by a reference of its own;
/// `addProcess`'s processes, copies holding a reference; and `addCommand`'s
/// callables. User worker `id` runs the process at `id - worker_num -
/// task_worker_num`: the server numbers the workers it adds in order and refuses
/// every add once it is created, so a failed add's copy comes after all of theirs.
/// The dispatch slot owns its callable; the server config only keeps a reader.
type Holds = (
    Callbacks,
    Cell<Vec<Owned>>,
    Cell<Vec<Owned>>,
    (Cell<Vec<Callable>>, Cell<Option<Slots<1>>>),
);

/// Nothing held: a constant, so that no step of building it can unwind and drop
/// the rest, which would link Zend's destructors into tests that have no PHP.
const fn holds_nothing() -> Holds {
    const {
        (
            no_callbacks(),
            Cell::new(Vec::new()),
            Cell::new(Vec::new()),
            (Cell::new(Vec::new()), Cell::new(None)),
        )
    }
}

/// What else upstream's `ServerProperty` held.
#[derive(Default)]
pub(crate) struct Property {
    send_waiters: SendWaiters,
    /// Pending tasks' callbacks and waiting coroutines.
    tasks: crate::task::Pending,
}

/// Fact `id` of `serv`: from its records, or the PHP layer's for what only it knows.
fn fact(serv: view::Server<'_>, id: Fact) -> bool {
    let c = serv.config();
    match id {
        Fact::WorkerThread => serv.is_worker_thread(),
        Fact::Started => serv.is_started(),
        Fact::Shutdown => serv.counters().shutdown.load(Ordering::Relaxed),
        Fact::Master => crate::server::worker_type() == Some(crate::server::WorkerType::Master),
        Fact::ThreadMode => c.mode_ == Mode::Thread,
        Fact::EnableCoroutine => c.enable_coroutine.get(),
        Fact::SendYield => c.send_yield.get(),
        Fact::HasOnClose => serv.has_callback(swoole_rs_server::callbacks::CallbackKind::Close),
        Fact::UnsafeEvents => c.dispatch_mode.get().is_hash() || c.enable_unsafe_event.get(),
        Fact::HashDispatch => c.dispatch_mode.get().is_hash(),
        Fact::Reactor => !swoole_rs_corebase::reactor::thread_reactor().is_null(),
    }
}

fn install_http(object: ServerObject<'_>, ports_configured: bool) {
    if let Some(families) = swoole_rs_phpswoole::families() {
        (families.http.install_callbacks)(object.value(), ports_configured);
    }
}

fn put(serv: view::Server<'_>, which: Install) {
    match which {
        Install::Allocators => crate::dispatch::use_zend_strings(serv),
        Install::AdminCommands => admin_register(serv, php_memory),
        _ => crate::dispatch::install(serv, which),
    }
}

/// `zend_memory_usage(true)`, the admin commands' PHP memory figure.
extern "C" fn php_memory() -> usize {
    swoole_rs_zend::memory_usage(true)
}

/// What a Server object embeds: its share in its server, none until `__construct`
/// binds one, what upstream's `ServerProperty` held, and the `init_arguments`
/// setting, null until `set()` gives one. Methods, and PHP code they run, share
/// it, so each field is a cell taken out and put back around one access, with
/// nothing in between that yields or runs PHP code.
pub(crate) struct ServerData {
    serv: OnceCell<SharedServer>,
    /// Boxed, so a take moves a pointer and leaves `None`, not a default
    /// `Property`.
    property: Cell<Option<Box<Property>>>,
    /// Each callback in a slot of its own, so that every event's lookup moves
    /// one; each list taken out and put back as the property is.
    held: Holds,
    init_arguments: Cell<Owned>,
    /// What `instance::set_server_object` marked the object with when it became
    /// its thread's running one; 0 for an object that never was.
    mark: Cell<u64>,
}

impl Custom for ServerData {
    /// `server_get_gc`.
    const HELD: Option<fn(&Self) -> &dyn swoole_rs_zend::Held> = Some(|data| &data.held);

    fn class() -> &'static CustomClass<Self> {
        &SERVER
    }

    /// An unbound server.
    fn new() -> Self {
        Self {
            serv: OnceCell::new(),
            property: Cell::new(Some(Box::default())),
            held: holds_nothing(),
            init_arguments: Cell::new(Owned::null()),
            mark: Cell::new(0),
        }
    }
    const DESTRUCTS: bool = true;

    /// Once the object's last reference went, its releases run here, while it
    /// is still live: PHP code they run (a user process's destructor, say) can
    /// reach the object through a `Connection\Iterator`, as upstream's can. An
    /// object destructed at shutdown while something still holds it keeps what
    /// it has until it is freed.
    fn destruct(&self, last: bool) {
        if last {
            self.release();
        }
    }

    /// `php_swoole_server_free_object`'s releases, when [`Custom::destruct`] left
    /// them (it is skipped for an object PHP never destructs), before Zend
    /// releases the object's properties. The object is no longer the running one,
    /// so the callbacks this runs find none.
    fn free(&self, _: swoole_rs_zend::FreeProperties<'_>) {
        crate::instance::forget(self.mark.get());
        self.release();
    }
}

/// A Server object and its data, for as long as the value holding it is borrowed.
#[derive(Clone, Copy)]
pub(crate) struct ServerObject<'a> {
    value: &'a Value,
    data: &'a ServerData,
}

impl<'a> ServerObject<'a> {
    /// A Server method's `$this`: the Server class's methods run on its objects.
    /// Anything else is an `E_ERROR`, which does not return; the frames own nothing.
    pub(crate) fn this(call: &'a Call) -> Self {
        call.this_value().and_then(Self::of).unwrap_or_else(|| {
            crate::server::invalid(crate::server::this_class(call));
            // The `E_ERROR` bailed out of this frame.
            swoole_rs_corebase::fatal("E_ERROR returned")
        })
    }

    /// The running server's object (`php_swoole_server_zval_ptr`) with a
    /// reference of its own, for [`ServerObject::of`]; none before one is bound
    /// and once it is being freed.
    pub(crate) fn running() -> Option<Owned> {
        crate::instance::server_object()
    }

    /// `f` over the running server's object, if the weak handle still resolves.
    /// The held reference keeps its Rust data live throughout the callback.
    pub(crate) fn with_running<R>(f: impl FnOnce(ServerObject<'_>) -> R) -> Option<R> {
        let object = Self::running()?;
        let result = f(ServerObject::of(&object)?);
        // These callbacks only read or update Rust data; no PHP code can drop
        // the reference that was live when the weak handle resolved.
        object.delref();
        Some(result)
    }

    /// The Server object `value` holds, if it is one.
    pub(crate) fn of(value: &'a Value) -> Option<Self> {
        let data = value.custom()?;
        Some(Self { value, data })
    }

    /// The value holding the object.
    pub(crate) fn value(self) -> &'a Value {
        self.value
    }

    /// The bound `Server`, or none before `__construct`.
    pub(crate) fn server(self) -> Option<view::Server<'a>> {
        self.data.serv.get().map(SharedServer::view)
    }

    /// [`ServerObject::server`] of a Server method's `$this`, which the call holds.
    pub(crate) fn this_server<'c>(call: &'c Call<'_>) -> Option<view::Server<'c>> {
        call.custom::<ServerData>()?
            .serv
            .get()
            .map(SharedServer::view)
    }

    /// [`ServerObject::server`] of the Server object `value` holds, if it is one.
    pub(crate) fn server_of(value: &'a Value) -> Option<view::Server<'a>> {
        Self::of(value)?.server()
    }

    /// A share in the bound `Server`, for an object that names it.
    pub(crate) fn share(self) -> Option<SharedServer> {
        self.data.serv.get().cloned()
    }

    pub(crate) fn set_mark(self, mark: u64) {
        self.data.mark.set(mark);
    }

    /// `__construct` binds the object to its server, once.
    fn set_serv(self, serv: SharedServer) {
        self.data.serv.get_or_init(|| serv);
    }

    /// The dispatch callable's sole owning slot and the previous callable, which
    /// the caller releases after publishing the new slot reader.
    pub(crate) fn own_dispatch(self, callable: Callable) -> (Rc<SlotsRef<1>>, Option<Callable>) {
        self.data.held.3.1.with_taken(|slots| {
            let slots = slots.get_or_insert_with(Slots::default);
            let previous = slots.replace(0, Some(callable));
            (slots.share(), previous)
        })
    }

    /// Keep the old callable through `set()` so its destructor sees committed settings.
    pub(crate) fn dispatch_func(self) -> Option<Callable> {
        self.data
            .held
            .3
            .1
            .with_taken(|slots| slots.as_ref()?.share().get(0))
    }

    /// `init_arguments`, with a reference of its own; null without one.
    pub(crate) fn init_arguments(self) -> Owned {
        let kept = self.data.init_arguments.replace(Owned::null());
        let copy = kept.copy();
        self.data.init_arguments.set(kept);
        copy
    }

    /// Keep `value` as `init_arguments`; the one it replaces is released once
    /// the new one is in, since releasing it can run PHP code.
    pub(crate) fn set_init_arguments(self, value: &Value) {
        drop(self.data.init_arguments.replace(value.copy()));
    }

    /// `f` over the property; `f` calls nothing that reaches the object.
    fn property<R>(self, f: impl FnOnce(&mut Property) -> R) -> R {
        self.data.property(f)
    }

    /// `get_callback(kind)`: the callable, a reference the call holds, or none.
    fn callback(self, kind: ServerCallback) -> Option<Callable> {
        let slot = self.data.callbacks().get(kind as usize)?;
        slot.with_taken(|callable| callable.clone())
    }

    /// `on()`'s server-level callback: `value` resolved, which can run PHP code, in
    /// slot `kind` (nothing when it is not callable), whether it is, and the callable
    /// the slot held. The caller drops that once the property names `value` too: its
    /// destructor may call `on()` again. None once resolving bailed out.
    pub(crate) fn replace_callback(
        self,
        kind: ServerCallback,
        value: &Value,
    ) -> Option<(bool, Option<Callable>)> {
        let slot = self.data.callbacks().get(kind as usize)?;
        let callable = crate::callable::create(value);
        if bailout::pending() {
            return None;
        }
        Some((callable.is_some(), slot.replace(callable)))
    }

    /// The Port object at `index` (`property->ports.at(index)`), with a
    /// reference of its own; undefined for none.
    pub(crate) fn port(self, index: usize) -> Owned {
        let port = |ports: &mut Vec<Owned>| ports.get(index).map(|port| port.copy());
        self.data.ports().with_taken(port).unwrap_or_default()
    }

    /// The Port objects, each with a reference of its own.
    fn ports(self) -> Vec<Owned> {
        let copies = |ports: &mut Vec<Owned>| ports.iter().map(|port| port.copy()).collect();
        self.data.ports().with_taken(copies)
    }

    /// The user process at `index`, with a reference of its own.
    pub(crate) fn user_process(self, index: usize) -> Option<Owned> {
        let process = |all: &mut Vec<Owned>| all.get(index).map(|process| process.copy());
        self.data.processes().with_taken(process)
    }
}

/// `server_object->get_callback(kind)`: the callable, a reference the call holds, or none.
pub(crate) fn callback(kind: ServerCallback) -> Option<Callable> {
    ServerObject::with_running(|object| object.callback(kind)).flatten()
}

/// Whether this thread releases the callables stored on the native server and its
/// ports. A thread-mode worker thread's Server and Port objects sit over the one
/// server the master configured and frees, so only the master empties those slots:
/// a worker thread never writes them while others read them.
pub(crate) fn owns_shared() -> bool {
    swoole_rs_corebase::thread_kind() != swoole_rs_server::THREAD_WORKER
}

impl ServerData {
    /// The server-level callbacks' slots.
    fn callbacks(&self) -> &Callbacks {
        &self.held.0
    }

    /// The Port objects, taken out and put back around each access.
    fn ports(&self) -> &Cell<Vec<Owned>> {
        &self.held.1
    }

    /// `addProcess`'s processes, taken out and put back around each access.
    fn processes(&self) -> &Cell<Vec<Owned>> {
        &self.held.2
    }

    /// `f` over the property, taken out and put back: `f` neither yields nor
    /// runs PHP code, and what it removes is released after it is put back.
    fn property<R>(&self, f: impl FnOnce(&mut Property) -> R) -> R {
        self.property
            .with_taken(|slot| f(slot.get_or_insert_with(Box::default)))
    }

    /// `php_swoole_server_free_object`'s releases: the `dispatch_func` callable,
    /// the callbacks, the user processes, the ports' links and the commands.
    /// Each goes out of the object before it drops, since its destructor can
    /// run PHP code that reaches the object (a `Connection\Iterator` calls the
    /// server's methods). Nothing the second time.
    fn release(&self) {
        let Some(server) = self.serv.get().map(SharedServer::view) else {
            return;
        };
        if owns_shared() {
            // Freed on the one thread that owns the config's slots.
            drop(server.config().private_data_3.replace(None));
            drop(self.held.3.1.take());
        }
        let (callbacks, ports, processes, (commands, _dispatch)) = &self.held;
        drop(callbacks.each_ref().map(Cell::take));
        // `sw_zval_free`: each copy's reference goes.
        drop(processes.take());
        for port in ports.take() {
            crate::port::release(&port);
        }
        drop(commands.take());
    }
}

impl Drop for ServerData {
    /// The rest of `php_swoole_server_free_object`, after [`Custom::free`] and
    /// before Zend releases the object's properties: the object's share in its
    /// server.
    fn drop(&mut self) {
        let Some(share) = self.serv.take() else {
            return;
        };
        let server = share.view();
        if fact(server, Fact::Master) || server.config().factory_.get().is_null() {
            crate::thread::free_setting(server);
            // Its shutdown callbacks run now, as they did before the delete. The
            // server is deleted with its last share: when Zend releases this
            // object's ports and iterator, unless PHP still holds a Port, an
            // iterator or a task that names it.
            server_methods::destroy_running(server);
        } else if owns_shared() {
            kept().push(share);
        }
        // A worker thread's share in the master's server just goes.
    }
}

/// Created servers still owned by another process when their PHP object is freed.
fn kept() -> std::sync::MutexGuard<'static, Vec<SharedServer>> {
    static KEPT: std::sync::Mutex<Vec<SharedServer>> = std::sync::Mutex::new(Vec::new());
    KEPT.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// MSHUTDOWN: the servers whose objects went in a process that isn't their master, and
/// the server and event worker pool a bailed-out single worker left, are deleted with
/// their last share now that no object names them. A started server some other process
/// runs stays to the exit, as upstream's.
pub extern "C" fn php_swoole_server_mshutdown() {
    // Taken out first, so the deletes below run without `kept`'s lock held.
    let shares = std::mem::take(&mut *kept());
    for share in shares {
        if !swoole_rs_server::reactor_process::release_abandoned(share.view()) {
            #[expect(
                clippy::mem_forget,
                reason = "a started server another process runs stays to the exit"
            )]
            std::mem::forget(share);
        }
    }
}

/// Property writes on an object, under a class that sees them, while the value
/// holding the object is borrowed; nothing is written for a value that holds
/// none. Zend copies every name and value.
#[derive(Clone, Copy)]
pub(crate) struct Props<'a>(Option<swoole_rs_zend::Props<'a>>);

impl<'a> Props<'a> {
    /// A Server object, under the Server class.
    pub(crate) fn server(object: ServerObject<'a>) -> Self {
        Self(object.value.props(Some(&SERVER)))
    }

    /// The running server's object `held` holds, under the Server class.
    pub(crate) fn running(held: Option<&'a Value>) -> Self {
        Self(held.and_then(|held| held.props(Some(&SERVER))))
    }

    /// A Server object, under its own class.
    pub(crate) fn own(object: ServerObject<'a>) -> Self {
        Self(object.value.props(None).map(swoole_rs_zend::Props::own))
    }

    /// The object `value` holds, under its own class, for as long as `value` is borrowed.
    fn of_value(value: &'a Value) -> Option<Self> {
        Some(Self(Some(value.props(None)?.own())))
    }

    /// `object_init_ex(target, class)`: a new object in `target`, under its class;
    /// the handle borrows `target`, so it can't outlive the object. Zend
    /// instantiates every registered data class.
    pub(crate) fn init(target: &'a mut Owned, class: &Class) -> Self {
        *target = class.create_object();
        Self(target.props(Some(class)))
    }

    /// The same handle as crates/zend's, whose writes defer a bailout.
    fn zend(self) -> Option<swoole_rs_zend::Props<'a>> {
        self.0
    }

    pub(crate) fn long(self, name: &CStr, value: i64) {
        if let Some(props) = self.0 {
            props.long(name, value);
        }
    }

    pub(crate) fn double(self, name: &CStr, value: f64) {
        if let Some(props) = self.0 {
            props.value(name, &Owned::double(value));
        }
    }

    pub(crate) fn string(self, name: &CStr, value: &CStr) {
        if let Some(props) = self.0 {
            props.bytes(name, value.to_bytes());
        }
    }

    pub(crate) fn bytes(self, name: &CStr, value: &[u8]) {
        if let Some(props) = self.0 {
            props.bytes(name, value);
        }
    }

    pub(crate) fn bool(self, name: &CStr, value: bool) {
        if let Some(props) = self.0 {
            props.bool(name, value);
        }
    }

    /// The property takes a copy of a live value.
    pub(crate) fn set(self, name: &CStr, value: &Value) {
        if let Some(props) = self.0 {
            props.value(name, value);
        }
    }

    /// `set()`'s `php_array_merge` of `settings` into the array property `name`.
    pub(crate) fn merge(self, name: &CStr, settings: &Value) {
        if let Some(props) = self.0 {
            props.merge(name, settings);
        }
    }

    /// `host`, `port`, `type`, `sock` (with `fd`) and `ssl` from `info`.
    fn port_info(self, info: &PortInfo, fd: Option<i64>) {
        self.bytes(c"host", &info.host);
        self.long(c"port", info.port);
        self.long(c"type", info.kind);
        if let Some(fd) = fd {
            self.long(c"sock", fd);
        }
        self.bool(c"ssl", info.ssl);
    }

    /// A `Connection\Iterator` over `serv` (and `port`, or all of them) in the
    /// object's `connections` property.
    fn connections(self, serv: SharedServer, port: *mut c_void) {
        self.set(c"connections", &crate::server::new_iterator(serv, port));
    }
}

/// `php_swoole_server_add_port`: a Port object for `port`, kept by the Server
/// object and appended to `$server->ports`; undefined unless `port` is one of
/// the object's server's ports.
pub(crate) fn add_port(object: ServerObject<'_>, port: view::Port<'_>) -> Owned {
    let Some(serv) = object.share() else {
        return Owned::default();
    };
    if !serv
        .view()
        .ports()
        .iter()
        .any(|own| own.raw() == port.raw())
    {
        return Owned::default();
    }
    let zport = crate::port::new_object(serv.clone(), port);
    let kept = zport.copy();
    object.data.ports().with_taken(|ports| ports.push(kept));
    let info = PortInfo::of(port);
    if let Some(props) = Props::of_value(&zport) {
        props.port_info(&info, Some(info.fd));
    }
    let copy = zport.copy();
    // The Server object's `ports`, which its class declares.
    if let Some(props) = Props::own(object).zend() {
        props.edit_array(c"ports", |ports| ports.push(zport));
    }
    if let Some(props) = Props::of_value(&copy) {
        props.connections(serv, port.raw());
    }
    copy
}

/// `server_ctor`: bind `object` to `serv` and describe its primary port.
fn bind(call: &Call, share: &SharedServer) {
    let object = ServerObject::this(call);
    crate::instance::set_server_object(object);
    object.set_serv(share.clone());
    let serv = share.view();
    for port in serv.ports() {
        add_port(object, port);
    }
    let props = Props::server(object);
    props.connections(share.clone(), ptr::null_mut());
    props.long(c"mode", serv.config().mode_ as i64);
    if let Some(primary) = serv.port_at(0) {
        props.port_info(&PortInfo::of(primary), None);
    }
}

/// `zend_throw_exception_ex(swoole_exception_ce, code, message)`.
fn exception(call: &Call, message: &CStr, code: i64) {
    call.throw(swoole_rs_phpswoole::exception(), message, code);
}

use crate::server::set_last_error;
use crate::thread::Admission;

pub(crate) fn class(object: ServerObject<'_>) -> String {
    let name = object.value().class_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn construct(call: &Call) {
    let object = ServerObject::this(call);
    if !swoole_rs_phpswoole::globals().cli.get() {
        let text = message!("{} can only be used in CLI mode", class(object));
        exception(call, text.as_cstr(), -1);
        return call.set_bool(false);
    }
    let parsed = call.arity(1, 4).and_then(|()| {
        Ok((
            call.string(1, b"")?,
            call.long(2, 0)?,
            call.long(3, Mode::Base as i64)?,
            call.long(
                4,
                i64::from(swoole_rs_corebase::constants::SocketType::SW_SOCK_TCP.raw()),
            )?,
        ))
    });
    let Ok((address, port, mode, kind)) = parsed else {
        return call.set_bool(false);
    };
    if object.server().is_some() {
        call.throw_constructed_twice();
        return call.set_bool(false);
    }
    let thread = crate::server::THREAD.load(Ordering::Relaxed);
    let Some(server_mode) = Mode::from_code(mode).filter(|&m| thread || m != Mode::Thread) else {
        set_last_error(SW_ERROR_INVALID_PARAMS);
        let text = message!("invalid $mode parameters {}", mode.c_cast::<i32>());
        call.throw_error(text.as_cstr());
        return call.set_bool(false);
    };
    match crate::thread::admit() {
        Admission::New => {}
        Admission::Worker(server) => return bind(call, &server),
        Admission::NotMainThread => {
            set_last_error(SW_ERROR_OPERATION_NOT_SUPPORT);
            exception(
                call,
                c"This operation is only allowed in the main thread",
                -2,
            );
            return call.set_bool(false);
        }
        Admission::Running => {
            set_last_error(SW_ERROR_OPERATION_NOT_SUPPORT);
            let text = message!("server is running. unable to create {}", class(object));
            exception(call, text.as_cstr(), -3);
            return call.set_bool(false);
        }
    }
    // A supported mode.
    let share = SharedServer::new(c_int::try_from(mode).unwrap_or_default());
    let server = share.view();
    server.set_callback(swoole_rs_server::callbacks::Callback::CleanupConnection(
        crate::dispatch::cleanup_connection,
    ));
    if server_mode == Mode::Base {
        server.config().reactor_num.set(1);
        server.config().worker_num.set(1);
    }
    if port == 0 && address.eq_ignore_ascii_case(b"SYSTEMD") {
        if server_methods::add_systemd_socket(server) == 0 {
            call.throw_error(c"failed to add systemd socket");
            return call.set_bool(false);
        }
    } else if {
        // The host as C reads it: up to its first NUL.
        let host = address.split(|&byte| byte == 0).next().unwrap_or_default();
        let host = CString::new(host).unwrap_or_default();
        server_methods::add_port(
            server,
            kind.c_cast::<c_int>(),
            &host,
            port.c_cast::<c_int>(),
        )
    }
    .is_none()
    {
        let code = swoole_rs_corebase::log::last_error();
        let reason = swoole_rs_phpruntime::strerror(code);
        let mut text = Message::new();
        text.push(b"failed to listen server port[");
        text.push(address);
        text.push(format!(":{port}], Error: ").as_bytes());
        text.push(reason.to_bytes());
        text.push(format!("[{code}]").as_bytes());
        exception(call, text.as_cstr(), code.into());
        return call.set_bool(false);
    }
    bind(call, &share);
}

fn add_process(call: &Call) {
    let Some(serv) = server(call) else { return };
    if !fact(serv, Fact::WorkerThread) && fact(serv, Fact::Started) {
        fatal(E_WARNING, c"server is running, cannot add process");
        return call.set_bool(false);
    }
    if call.arity(1, 1).is_err() {
        return call.set_bool(false);
    }
    let Some(process) = call
        .value(1)
        .filter(|process| process.instance_of(swoole_rs_phpprocess::process_class()))
    else {
        fatal(E_ERROR, c"object is not instanceof swoole_process");
        return call.set_bool(false);
    };
    put(serv, Install::UserWorkerStart);
    // A copy holding its own reference, as upstream.
    let copy = process.copy();
    let processes = ServerObject::this(call).data.processes();
    processes.with_taken(|processes| processes.push(copy));
    match add_worker(serv, process) {
        Err(AddFailed::Bailed) => bailout::defer(Err(bailout::Bailout)),
        Err(AddFailed::UnrelatedThread) => {
            set_last_error(SW_ERROR_SERVER_UNRELATED_THREAD);
            call.set_bool(false);
        }
        Err(AddFailed::Refused) => {
            fatal(E_WARNING, c"failed to add worker");
            call.set_bool(false);
        }
        Ok(id) => {
            // The process object, which the copy holds too.
            if let Some(props) = process.props(Some(swoole_rs_phpprocess::process_class())) {
                props.long(c"id", id);
            }
            call.set_long(id);
        }
    }
}

fn add_command(call: &Call) {
    let Some(serv) = server(call) else { return };
    if fact(serv, Fact::Started) {
        fatal(E_WARNING, c"server is running, can't add command");
        return call.set_bool(false);
    }
    let parsed = call
        .arity(3, 3)
        .and_then(|()| Ok((call.string(1, b"")?, call.long(2, 0)?)));
    let Ok((name, types)) = parsed else {
        return call.set_bool(false);
    };
    if fact(serv, Fact::ThreadMode) && types != 1 << 1 {
        crate::server::unsupported(c"only MASTER command handlers are supported in THREAD mode");
        return call.set_bool(false);
    }
    if types & COMMAND_REACTOR_THREAD != 0 {
        fatal(E_WARNING, c"only support worker/task_worker process");
        return call.set_bool(false);
    }
    let Some(callable) = call.value(3).and_then(crate::callable::create) else {
        return call.set_bool(false);
    };
    // The property keeps the callable for the server's life; the command table
    // may outlive it.
    let handle = Rc::downgrade(&callable);
    #[expect(
        clippy::arc_with_non_send_sync,
        reason = "the server's command table, like upstream's, holds PHP callables"
    )]
    let handler = std::sync::Arc::new(
        move |_: view::Server<'_>, message: &[u8], reply: &mut Vec<u8>| {
            command_run(&handle, message, reply);
        },
    );
    // Upstream's `(int) types`.
    let types = c_int::from_le_bytes(types.to_le_bytes()[..4].try_into().unwrap_or_default());
    if !swr_v1_server_add_command(serv, name, types, handler) {
        drop(callable);
        return call.set_bool(false);
    }
    let commands = &ServerObject::this(call).data.held.3.0;
    commands.with_taken(|commands| commands.push(callable));
    call.set_bool(true);
}

/// A command handler (`Server::Command::Handler`): `callable($server, $message)`'s
/// string, or upstream's JSON errors, into `reply`. A bailout is raised last, from
/// this frame. A callable its server already released fails the call.
fn command_run(callable: &Weak<Kept>, message: &[u8], reply: &mut Vec<u8>) {
    let mut send = |text: &[u8]| reply.extend_from_slice(text);
    let Some(callable) = callable.upgrade() else {
        send(br#"{"data": "failed to call function", "code": -1}"#);
        return;
    };
    let message = [Owned::string(ZString::new(message))];
    let retval = Owned::default();
    let called = crate::dispatch::invoke(&callable, &message, Some(&retval), false);
    drop(message);
    let bailed = match called {
        Err(_) => true,
        Ok(false) => {
            set_last_error(crate::server::SW_ERROR_PHP_FATAL_ERROR);
            let warned = report(E_WARNING, c"Swoole\\Server: command handler error");
            if warned.is_ok() {
                send(br#"{"data": "failed to call function", "code": -1}"#);
            }
            warned.is_err()
        }
        Ok(true) => {
            match retval.bytes() {
                Some(text) => send(text),
                None => send(br#"{"data": "wrong return type", "code": -2}"#),
            }
            false
        }
    };
    // Released first: a bailout jumps over this frame.
    drop(retval);
    drop(callable);
    if bailed {
        bailout::Bailout.defer();
        crate::dispatch::stop_if_bailed();
    }
}

/// `command()`'s wait, which it shares with the reply's callback: the reply's
/// bytes, which become the call's return value once it resumes. Only Rust
/// memory: the server's callback table may keep the callback, and so this,
/// past the request (a master-handled command's stays until shutdown).
struct Wait {
    reply: Cell<Option<Vec<u8>>>,
    waiter: Waiter,
    replied: Cell<bool>,
}

/// The command's reply (`Server::Command::Callback`): into `reply`, then the
/// waiting coroutine resumes, if it has yielded yet. This frame owns nothing
/// that needs a drop.
fn command_done(wait: Rc<Wait>) -> impl Fn(&[u8]) {
    move |message| {
        wait.reply.replace(Some(message.to_vec()));
        wait.replied.set(true);
        bailout::defer(wait.waiter.wake());
        crate::dispatch::stop_if_bailed();
    }
}

fn command(call: &Call) {
    let Some(serv) = running(call) else { return };
    let parsed = call.arity(4, 5).and_then(|()| {
        Ok((
            call.string(1, b"")?,
            call.long(2, 0)?,
            call.long(3, 0)?,
            call.bool(5, true)?,
        ))
    });
    let Ok((name, process_id, process_type, json_decode)) = parsed else {
        return call.set_bool(false);
    };
    let Ok(process_id) = u32::try_from(process_id) else {
        fatal(
            E_WARNING,
            message!("invalid process_id[{process_id}]").as_cstr(),
        );
        return call.set_bool(false);
    };
    let encoded = match call.value(4).map(Value::json_encode) {
        Some(Ok(Some(encoded))) => encoded,
        Some(Err(bailout)) => return bailout.defer(),
        _ => return call.set_bool(false),
    };
    if let Err(bailout) = swoole_rs_phpruntime::coroutine_check() {
        return bailout.defer();
    }
    if Coroutine::current().is_none() {
        return;
    }
    let wait = Rc::new(Wait {
        reply: Cell::default(),
        waiter: Waiter::default(),
        replied: Cell::new(false),
    });
    let data = encoded.bytes();
    #[expect(
        clippy::arc_with_non_send_sync,
        reason = "the server's callback table, like upstream's, holds this coroutine's wait"
    )]
    let callback: swoole_rs_server::CommandCallback =
        std::sync::Arc::new(command_done(Rc::clone(&wait)));
    let process_type = process_type.c_cast::<c_int>();
    let sent = swr_v1_server_command(serv, process_id, process_type, name, data, callback.clone());
    drop(encoded);
    if !sent {
        return call.set_bool(false);
    }
    // `command_done` resumes it. Upstream waits forever; a reply that never comes
    // ends it at the default read timeout (`socket_read_timeout`, else 60 s), and
    // the call fails as `Server::command`'s refusals do: false, with the last error.
    // The server forgets the callback, so abandoned requests don't pile up.
    let deadline = Deadline::of_read(swoole_rs_corebase::reactor::SOCKET_DEFAULTS.read.get());
    if !wait.replied.get() && !wait.waiter.wait(deadline) {
        swr_v1_server_command_forget(serv, &callback);
        return call.set_bool(false);
    }
    let Some(reply) = wait.reply.take() else {
        return;
    };
    if json_decode {
        call.set_owned(Owned::json_decode(&reply));
    } else {
        call.set_owned(Owned::string(ZString::new(&reply)));
    }
}

/// `php_swoole_error(E_WARNING, ...)`: a notice-coded warning, shown when
/// `display_errors` is on.
pub(crate) fn runtime_warning(text: &CStr) {
    set_last_error(SW_ERROR_PHP_RUNTIME_NOTICE);
    if crate::server::display_errors() {
        bailout::defer(report(E_WARNING, text));
    }
}

fn trapped(bailed: bool) -> Result<(), Stop> {
    if bailed {
        bailout::defer(Err(bailout::Bailout));
        return Err(Stop);
    }
    Ok(())
}

/// `ServerObject::register_callback`.
fn register_callback(object: ServerObject<'_>, serv: view::Server<'_>) {
    put(serv, Install::Control);
    if object.callback(ServerCallback::Task).is_some() {
        put(serv, Install::Task);
    }
    if object.callback(ServerCallback::PipeMessage).is_some() {
        put(serv, Install::PipeMessage);
    }
    if fact(serv, Fact::SendYield) && fact(serv, Fact::UnsafeEvents) {
        put(serv, Install::BufferEmpty);
    }
}

fn port_facts(object: &Value) -> Result<PortFacts<'_>, Stop> {
    let port = crate::port::bound_port(object).ok_or(Stop)?;
    let c = port.config();
    Ok(PortFacts {
        port,
        protocols: Protocols {
            http: c.open_http_protocol.get(),
            websocket: c.open_websocket_protocol.get(),
            http2: c.open_http2_protocol.get(),
            redis: c.open_redis_protocol.get(),
        },
        dgram: crate::port_settings::is_dgram(c.r#type),
        // `Socket::is_stream(type)`: TCP, TCP6 or a Unix stream socket.
        stream: matches!(c.r#type, 1 | 3 | 5),
        ssl: c.ssl,
        ssl_verify_without_ca: c.ssl_verify_without_ca(),
    })
}

fn isset(serv: view::Server<'_>, port: view::Port<'_>, kind: PortCallback) -> bool {
    crate::instance::php_swoole_server_isset_callback(serv, Some(port), kind)
}

/// Optionally `clear_protocol()`, then turn on each protocol in `on`.
fn protocols(port: view::Port<'_>, on: Protocols, clear: bool) {
    let c = port.config();
    if clear {
        swoole_rs_ports::methods::clear_protocol(c);
    }
    c.open_http_protocol
        .set(c.open_http_protocol.get() || on.http);
    c.open_websocket_protocol
        .set(c.open_websocket_protocol.get() || on.websocket);
    c.open_http2_protocol
        .set(c.open_http2_protocol.get() || on.http2);
    c.open_redis_protocol
        .set(c.open_redis_protocol.get() || on.redis);
}

fn has_key(setting: &ArrayMut, key: &CStr) -> bool {
    setting
        .array()
        .is_some_and(|setting| setting.find(key.to_bytes()).is_some())
}

/// `ServerObject::on_before_start`.
#[expect(clippy::too_many_lines, reason = "upstream's checks, in its order")]
fn before_start(object: ServerObject<'_>, serv: view::Server<'_>) -> Result<(), Stop> {
    if !server_methods::create(serv) {
        // The calling thread's `sw_error`.
        let reason = last_error_message();
        let mut text = Message::new();
        text.push(b"failed to create the server. Error: ");
        text.push(reason.to_bytes());
        return Err(invalid_setting(text.as_cstr()));
    }
    if fact(serv, Fact::EnableCoroutine) {
        crate::settings::set_reload_async(serv);
    }
    if fact(serv, Fact::SendYield)
        && !fact(serv, Fact::HasOnClose)
        && fact(serv, Fact::UnsafeEvents)
    {
        put(serv, Install::Close);
    }
    put(serv, Install::Allocators);
    Props::own(object).long(c"master_pid", i64::from(std::process::id()));
    let kind = kind(object);
    let http_server = kind == Kind::Http || kind == Kind::WebSocket;
    let ports = object.ports();
    let mut find_http_port = false;
    // `$this`'s `setting`, which its class declares, until its last write. Only
    // fatal errors are raised meanwhile, and they run no PHP code.
    let edited = Props::own(object).zend().and_then(|props| {
        props.edit_array(c"setting", |settings| {
            let c = serv.config();
            for (key, value) in [
                (c"worker_num", c.worker_num.get()),
                (c"task_worker_num", c.task_worker_num.get()),
                (c"output_buffer_size", c.output_buffer_size.get()),
                (c"max_connection", serv.max_connection()),
            ] {
                if !has_key(settings, key) {
                    settings.insert_long(key.to_bytes(), i64::from(value));
                }
            }
            if has_key(settings, c"admin_server") {
                put(serv, Install::AdminCommands);
            }
            let Some(first) = ports.first() else {
                return Ok(false);
            };
            let primary = port_facts(first)?;
            if kind == Kind::Redis {
                settings.insert_bool(b"open_redis_protocol", true);
                settings.insert_bool(b"open_http_protocol", false);
                settings.insert_bool(b"open_mqtt_protocol", false);
                settings.insert_bool(b"open_eof_check", false);
                settings.insert_bool(b"open_length_check", false);
                let redis = Protocols {
                    redis: true,
                    ..Protocols::default()
                };
                protocols(primary.port, redis, true);
                put(serv, Install::RedisReceive);
            } else if http_server {
                if kind == Kind::WebSocket {
                    if !isset(serv, primary.port, PortCallback::Message) {
                        return Err(invalid_setting(c"require onMessage callback"));
                    }
                } else if !isset(serv, primary.port, PortCallback::Request) {
                    return Err(invalid_setting(c"require onRequest callback"));
                }
                settings.insert_bool(b"open_http_protocol", true);
                settings.insert_bool(b"open_mqtt_protocol", false);
                settings.insert_bool(b"open_eof_check", false);
                settings.insert_bool(b"open_length_check", false);
                let on = Protocols {
                    http2: primary.protocols.http2,
                    websocket: primary.protocols.websocket || kind == Kind::WebSocket,
                    ..HTTP
                };
                if on.http2 {
                    settings.insert_bool(b"open_http2_protocol", true);
                }
                if on.websocket {
                    settings.insert_bool(b"open_websocket_protocol", true);
                }
                protocols(primary.port, on, true);
                find_http_port = true;
                install_http(object, false);
            } else {
                if primary.dgram && !primary.ssl && !isset(serv, primary.port, PortCallback::Packet)
                {
                    return Err(invalid_setting(c"require onPacket callback"));
                }
                if ((primary.dgram && primary.ssl) || primary.stream)
                    && !isset(serv, primary.port, PortCallback::Receive)
                {
                    return Err(invalid_setting(c"require onReceive callback"));
                }
                put(serv, Install::Receive);
            }
            Ok(true)
        })
    });
    let Some(edited) = edited else {
        // A pending bailout reports itself; otherwise PHP code left a non-array there.
        if bailout::pending() {
            return Err(Stop);
        }
        fatal(E_ERROR, c"Swoole\\Server::$setting must be an array");
        return Err(Stop);
    };
    if !edited? {
        return Ok(());
    }
    // A reference of its own: `$port->set()` may replace the property.
    let Some(setting) = object.value().property(c"setting") else {
        return Ok(());
    };
    let setting: &Value = &setting;
    for zport in ports.iter().skip(1) {
        // The Port class declares `setting`.
        if zport
            .property(c"setting")
            .is_some_and(|value| value.is_null())
        {
            // `$port->set($setting)`, Port's own method.
            let set = zport.call_method(Some(&crate::PORT), b"set", &[setting]);
            let result = set.map_err(|bailed| {
                bailed.defer();
                Stop
            })?;
            if !swoole_rs_zend::host::exception().is_null() {
                return Err(Stop);
            }
            if !result.truthy() {
                let port = PortInfo::of(crate::port::bound_port(zport).ok_or(Stop)?);
                let text = message!(
                    "failed to set the options of port[{}:{}]",
                    String::from_utf8_lossy(&port.host),
                    port.port
                );
                return Err(invalid_setting(text.as_cstr()));
            }
            if let Some(primary) = serv.port_at(0) {
                crate::port::bound_port(zport)
                    .ok_or(Stop)?
                    .config()
                    .inherit_length_owner(primary.config());
            }
        }
    }
    for zport in &ports {
        let port = port_facts(zport)?;
        if port.dgram && !port.ssl && !isset(serv, port.port, PortCallback::Packet) {
            return Err(invalid_setting(c"require onPacket callback"));
        }
        if port.ssl_verify_without_ca {
            return Err(invalid_setting(c"server open verify peer require `ssl_client_cert_file` or `ssl_capath` or `ssl_cafile` config"));
        }
        if port.protocols.http2 && !fact(serv, Fact::HashDispatch) {
            return Err(invalid_setting(c"server dispatch mode should be FDMOD(2) or IPMOD(4) if open_http2_protocol is true"));
        }
        if port.protocols.http2
            && serv.config().http2_cancel_on_stream_reset.get()
            && !fact(serv, Fact::EnableCoroutine)
        {
            return Err(invalid_setting(
                c"'http2_cancel_on_stream_reset' requires 'enable_coroutine'",
            ));
        }
        let mut http = port.protocols.http;
        if !http && (port.protocols.websocket || port.protocols.http2) {
            protocols(port.port, HTTP, false);
            http = true;
        }
        if http {
            find_http_port = true;
            let receive = isset(serv, port.port, PortCallback::Receive);
            if port.protocols.websocket {
                if !isset(serv, port.port, PortCallback::Message) && !receive {
                    return Err(invalid_setting(c"require onMessage callback"));
                }
            } else if !isset(serv, port.port, PortCallback::Request) && !receive {
                return Err(invalid_setting(c"require onRequest callback"));
            }
            if !http_server && isset(serv, port.port, PortCallback::Request) {
                let text = message!(
                    "use {} class and open http related protocols may lead to some errors (inconsistent class type)",
                    class(object)
                );
                runtime_warning(text.as_cstr());
                if bailout::pending() {
                    return Err(Stop);
                }
            }
        } else if !port.protocols.redis
            && port.stream
            && !isset(serv, port.port, PortCallback::Receive)
        {
            return Err(invalid_setting(c"require onReceive callback"));
        }
    }
    if find_http_port {
        install_http(object, true);
    }
    if crate::server::THREAD.load(Ordering::Relaxed)
        && fact(serv, Fact::ThreadMode)
        && let Err(bailout) = crate::thread::copy_setting(setting)
    {
        bailout.defer();
        return Err(Stop);
    }
    if !swoole_rs_phpswoole::setting_ok() {
        return Err(Stop);
    }
    if !swoole_rs_phpswoole::enable_library() {
        return Ok(());
    }
    let zserv = crate::dispatch::zserv();
    let name = Owned::string(ZString::new(br"\Swoole\Server\Helper::onBeforeStart"));
    let retval = Owned::default();
    let called =
        swoole_rs_zend::host::user_call(&name, swoole_rs_zend::Zvals::one(&zserv), &retval);
    drop(retval);
    drop(name);
    trapped(called.is_err())?;
    (matches!(called, Ok(0)) && swoole_rs_phpswoole::setting_ok())
        .then_some(())
        .ok_or(Stop)
}

fn start(call: &Call) {
    let Some(serv) = server(call) else { return };
    let object = ServerObject::this(call);
    match crate::thread::worker(object, serv) {
        Some(Ok(())) => return call.set_bool(true),
        Some(Err(bailout)) => return bailout.defer(),
        None => {}
    }
    let refusal = if fact(serv, Fact::Started) {
        Some("The server is running, unable to execute {}->start()")
    } else if fact(serv, Fact::Shutdown) {
        Some("The server have been shutdown, unable to execute {}->start()")
    } else if fact(serv, Fact::Reactor) {
        Some("The event-loop has already been created, unable to start {}")
    } else {
        None
    };
    if let Some(format) = refusal {
        let text = message!("{}", format.replace("{}", &class(object)));
        fatal(E_WARNING, text.as_cstr());
        return call.set_bool(false);
    }
    bailout::defer(crate::thread::with_start(object, serv, || {
        start_prepared(call, object, serv);
    }));
}

fn start_prepared(call: &Call, object: ServerObject<'_>, serv: view::Server<'_>) {
    register_callback(object, serv);
    if before_start(object, serv).is_err() {
        return;
    }
    match start_server(serv) {
        Err(bailout) => return bailout.defer(),
        Ok(false) if swoole_rs_zend::host::unwind_exit_pending() => return,
        Ok(false) => {
            let reason = server_methods::get_startup_error_message();
            let mut text = Message::new();
            text.push(b"failed to start server. Error: ");
            text.push(reason.to_bytes());
            swoole_rs_phpswoole::invalid_setting(text.as_cstr());
            return;
        }
        _ => {}
    }
    call.set_bool(true);
}

/// `SW_ERROR_OUTPUT_SEND_YIELD`.
pub(crate) const SW_ERROR_OUTPUT_SEND_YIELD: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_OUTPUT_SEND_YIELD as c_int;

/// `php_swoole_server_send_yield`: wait in the session's queue until its
/// output buffer drains, then send; repeat while the send asks to yield again.
/// Each wait ends at `send_timeout`, or at [`Deadline::of_write`]'s default.
/// # Errors
/// A trapped bailout, for the caller to raise.
pub fn php_swoole_server_send_yield(
    server: view::Server<'_>,
    session_id: i64,
    data: &[u8],
) -> Result<bool, bailout::Bailout> {
    swoole_rs_phpruntime::coroutine_check()?;
    if Coroutine::current().is_none() || data.is_empty() {
        return Ok(false);
    }
    loop {
        let queued = ServerObject::with_running(|object| {
            object.property(|p| Rc::clone(p.send_waiters.entry(session_id).or_default()))
        });
        let Some(waiters) = queued else {
            return Ok(false);
        };
        let waiter = Rc::new(Waiter::default());
        waiters.with_taken(|queue| queue.push_back(Rc::clone(&waiter)));
        // `onBufferEmpty` or `onClose` wakes it. Upstream waits forever without a
        // `send_timeout`; a peer that never reads ends it at the default write timeout.
        let deadline = Deadline::of_write(server.config().send_timeout.get());
        if !waiter.wait_for(deadline) {
            waiters.with_taken(|queue| {
                queue.retain(|queued| !Rc::ptr_eq(queued, &waiter));
            });
            return Ok(false);
        }
        let sent = server_methods::send(server, session_id, data);
        let yielded = !sent && swoole_rs_corebase::log::last_error() == SW_ERROR_OUTPUT_SEND_YIELD;
        if yielded && fact(server, Fact::SendYield) {
            continue;
        }
        return Ok(sent);
    }
}

/// `f` over the running server's pending tasks, which runs no PHP code; over an
/// empty table when no Server object runs, where none can be pending.
pub(crate) fn with_tasks<R>(f: impl FnOnce(&mut crate::task::Pending) -> R) -> R {
    let Some(object) = ServerObject::running() else {
        return f(&mut crate::task::Pending::default());
    };
    let result = match ServerObject::of(&object) {
        Some(server) => server.property(|p| f(&mut p.tasks)),
        None => f(&mut crate::task::Pending::default()),
    };
    // `f` only updates Rust data: no PHP code dropped the reference the lookup took.
    object.delref();
    result
}

/// Take the session's waiting coroutines out of the running server to wake
/// (`onBufferEmpty` resumes each, `onClose` cancels each), none when none
/// wait.
pub(crate) fn send_waiters(session_id: i64) -> Option<Waiters> {
    ServerObject::with_running(|object| {
        // Without waiters, skip hashing the key: SipHash is most of an onClose (#2964).
        object.property(|p| {
            let waiters = &mut p.send_waiters;
            (!waiters.is_empty()).then(|| waiters.remove(&session_id))?
        })
    })
    .flatten()
}

/// Detach the next coroutine before resuming or canceling it. A cancellation that
/// cannot resume the waiter must still advance this detached shutdown queue.
pub(crate) fn drain_senders<E>(
    waiters: &Waiters,
    mut wake: impl FnMut(&Waiter) -> Result<(), E>,
) -> Result<(), E> {
    while let Some(waiter) = waiters.with_taken(Queue::pop_front) {
        wake(&waiter)?;
    }
    Ok(())
}

fn nothing(_: &Call) {}

swoole_rs_zend::handlers! {
    zim_swoole_server___construct => construct;
    zim_swoole_server___destruct => nothing;
    zim_swoole_server_addProcess => add_process;
    zim_swoole_server_addCommand => add_command;
    zim_swoole_server_start => start;
    zim_swoole_server_command => command;
}

#[cfg(test)]
mod tests {
    use super::*;

    mod send_waiters {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/modules/ports/send_waiters.rs"
        ));
    }

    #[test]
    fn property_starts_empty() {
        // Not dropped: its drop would link `Owned`'s Zend destructor, which the test
        // binary has no PHP to resolve; nothing held owns nothing to free.
        let held = std::mem::ManuallyDrop::new(holds_nothing());
        let (callbacks, ports, processes, (commands, dispatch)) = &*held;
        let empty = |list: &Cell<Vec<Owned>>| std::mem::ManuallyDrop::new(list.take()).is_empty();
        assert!(empty(ports) && empty(processes));
        assert!(std::mem::ManuallyDrop::new(commands.take()).is_empty());
        assert!(std::mem::ManuallyDrop::new(dispatch.take()).is_none());
        assert!(
            callbacks
                .iter()
                .all(|slot| std::mem::ManuallyDrop::new(slot.take()).is_none())
        );
        assert_eq!(callbacks.len(), ServerCallback::PipeMessage as usize + 1);
    }
}
