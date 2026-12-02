//! `Swoole\Process\Pool`: registration, objects, methods and the pool's event
//! callbacks, over `corebase::process`'s `ProcessPool` (`PoolRecord`).
use crate::{
    host::{self, Callable},
    process::set_worker_of,
    report::{INVALID_PARAMS, OPERATION_NOT_SUPPORT, cli, errno, fatal, notice, set_last_error},
};
use process::process_pool::IpcMode;
use process::process_pool::{Hooks, MessageFn, PoolRef, RecvData, WorkerFn};
use process::worker_record::{Worker, WorkerRecord, WorkerStatus, WorkerType};
use process::{
    methods,
    process_pool::{PoolRecord, Protocol, max_package_size, packet_limit},
    signal::swoole_signal_isset,
    worker_record,
};
use std::{
    cell::{Cell, OnceCell, UnsafeCell},
    ffi::{CString, c_int, c_void},
    ptr,
    rc::Rc,
    sync::atomic::{AtomicPtr, Ordering},
};
use swoole_rs_corebase::process::signal_upstream::Handler as SignalHandler;
use swoole_rs_corebase::{CCast, CellExt};
use swoole_rs_corebase::{ossupport::QueueRecord, process};
use swoole_rs_phpstubs::process_pool;
use swoole_rs_zend::{
    Call, Class, Custom, CustomClass, E_ERROR, E_WARNING, Minit, Owned, Value, ZString, handlers,
    message, sys::ZEND_ACC_PUBLIC,
};
use swoole_rs_zend::{method_table, sys as z};

/// `SW_EVENT_DATA_OBJ_PTR`.
const EVENT_DATA_OBJ_PTR: u8 =
    swoole_rs_corebase::constants::EventDataFlag::SW_EVENT_DATA_OBJ_PTR.bits();

static POOL: CustomClass<PoolObject> = CustomClass::new();
/// `current_pool` and `current_worker`.
static CURRENT: AtomicPtr<PoolRecord> = AtomicPtr::new(ptr::null_mut());
static CURRENT_WORKER: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
/// What `CURRENT` holds once the pool it named was destroyed while published:
/// no record's address, and never read through.
const GONE: *mut PoolRecord = ptr::dangling_mut();

/// Swoole\\Exception.
fn exception() -> &'static Class {
    swoole_rs_phpswoole::exception()
}

thread_local! {
    /// The object whose `start` runs on this thread, copied without a reference
    /// (upstream's `sw_zval_dup` into `pool->ptr`): the call keeps it alive, and
    /// every pool hook runs beneath it on its thread, a worker's in the child it
    /// forked. Undefined otherwise.
    static OWNER: Cell<Option<swoole_rs_zend::Weak<PoolObject>>> = const { Cell::new(None) };
    static IN_PHP_SERVER_LOOP: Cell<bool> = const { Cell::new(false) };
}

/// The pool a Pool object owns, reached in place: the pool's workers keep the
/// record's address.
pub(crate) struct Pool {
    record: UnsafeCell<PoolRecord>,
    /// `create` succeeded, so dropping this destroys the pool.
    created: Cell<bool>,
}

impl Pool {
    /// `ProcessPool::create` in a zeroed pool; on failure, none, with `errno`
    /// set. It is shared so that handing it to its object moves no claim to the
    /// record, as moving a `Box` would.
    fn create(worker_num: u32, key: c_int, ipc: c_int, async_: bool) -> Option<Rc<Self>> {
        let pool = Rc::new(Self {
            record: UnsafeCell::new(PoolRecord::empty()),
            created: Cell::new(false),
        });
        if !methods::create(
            swoole_rs_server::process_pool_native(),
            pool.handle(),
            worker_num,
            key,
            ipc,
        ) {
            return None;
        }
        pool.created.set(true);
        pool.handle().set_is_async(async_);
        Some(pool)
    }

    /// The pool, to run pool operations on.
    fn handle(&self) -> PoolRef<'_> {
        PoolRef::from(&self.record)
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // A `start` that failed, or a worker's, leaves this record published
        // as `current_pool`. It stays published, as upstream's stays set (so a
        // new Pool is still refused), but as [`GONE`], which [`current`] never
        // hands out.
        _ = CURRENT.compare_exchange(self.record.get(), GONE, Ordering::AcqRel, Ordering::Acquire);
        if self.created.get() {
            methods::destroy(swoole_rs_server::process_pool_native(), self.handle());
        }
    }
}

/// `SwooleWG.worker`'s status, and its request count once idle again.
fn worker_busy(busy: bool) {
    process::worker_globals::with_current(|worker| {
        if busy {
            worker.set_status(WorkerStatus::Busy);
        } else {
            worker.add_request_count();
            worker.set_status(WorkerStatus::Idle);
        }
    });
}

/// The message's payload as a string: the bus's packet itself when it holds one.
fn message_data(message: &mut RecvData<'_>) -> Owned {
    let length = message.payload().len();
    let moved = (length != 0 && message.info().flags & EVENT_DATA_OBJ_PTR != 0)
        .then(|| message.take_packet())
        .flatten();
    let string = if let Some(mut buffer) = moved {
        buffer.truncate(length);
        swoole_rs_phpswoole::received_string(buffer)
    } else {
        ZString::new(message.payload())
    };
    Owned::string(string)
}

/// One event's callable. Dispatch clones it out before calling PHP, so the
/// callback can replace it (`on()`) without freeing the callable that runs.
/// Only a clone or a check runs while it is taken out.
#[derive(Default)]
struct Handler(Cell<Option<Rc<Callable>>>);

impl Handler {
    fn get(&self) -> Option<Rc<Callable>> {
        self.0.with_taken(|callable| callable.clone())
    }

    fn is_set(&self) -> bool {
        self.0.with_taken(|callable| callable.is_some())
    }

    /// Store `callable`, handing back the one it replaces for the caller to drop.
    fn replace(&self, callable: Option<Callable>) -> Option<Rc<Callable>> {
        self.0.replace(callable.map(Rc::new))
    }
}

/// `struct ProcessPoolObject`: the pool, its six callables and two flags. PHP
/// code a callback runs can call the object's methods, so every field is a cell
/// and the object is only ever borrowed shared.
#[derive(Default)]
struct PoolObject {
    pool: OnceCell<Rc<Pool>>,
    on_start: Handler,
    on_shutdown: Handler,
    on_worker_start: Handler,
    on_worker_stop: Handler,
    on_worker_exit: Handler,
    on_message: Handler,
    enable_coroutine: Cell<bool>,
    enable_message_bus: Cell<bool>,
}

impl Custom for PoolObject {
    fn class() -> &'static CustomClass<Self> {
        &POOL
    }
    fn new() -> Self {
        Self::default()
    }
}

impl Drop for PoolObject {
    fn drop(&mut self) {
        drop(self.pool.take());
        for handler in [
            &self.on_worker_start,
            &self.on_message,
            &self.on_worker_stop,
            &self.on_start,
            &self.on_worker_exit,
            &self.on_shutdown,
        ] {
            drop(handler.replace(None));
        }
    }
}

/// `$this`, which every instance method runs on.
fn this<'c>(call: &'c Call<'_>) -> Option<&'c PoolObject> {
    call.custom()
}

/// `process_pool_get_and_check_pool`: the object's pool, which lives as long as
/// the object; none, after the fatal error, before its constructor made one.
fn checked(object: Option<&PoolObject>) -> Option<PoolRef<'_>> {
    let pool = object.and_then(|object| object.pool.get());
    if pool.is_none() {
        host::unconstructed();
    }
    pool.map(|pool| pool.handle())
}

/// `current_pool`: the pool running in this process, if any.
fn current<'a>() -> Option<PoolRef<'a>> {
    let pool = CURRENT.load(Ordering::Acquire);
    // SAFETY: null or `GONE`, which give none, or the record of a live `Pool`:
    // `start` and a worker's start publish one, `start` clears it when it
    // returns, and `Pool`'s drop replaces it with `GONE` before the record goes.
    // The methods that read it run no PHP code that could free that pool's
    // object while they hold the handle.
    (!pool.is_null() && pool != GONE).then(|| unsafe { PoolRef::new(pool) })
}

method_table! {
    static METHODS = [
        c"__construct" => zim_swoole_process_pool___construct, &process_pool::arginfo_class_Swoole_Process_Pool___construct, z::ZEND_ACC_PUBLIC;
        c"__destruct" => zim_swoole_process_pool___destruct, &process_pool::arginfo_class_Swoole_Process_Pool___destruct, z::ZEND_ACC_PUBLIC;
        c"set" => zim_swoole_process_pool_set, &process_pool::arginfo_class_Swoole_Process_Pool_set, z::ZEND_ACC_PUBLIC;
        c"on" => zim_swoole_process_pool_on, &process_pool::arginfo_class_Swoole_Process_Pool_on, z::ZEND_ACC_PUBLIC;
        c"getProcess" => zim_swoole_process_pool_getProcess, &process_pool::arginfo_class_Swoole_Process_Pool_getProcess, z::ZEND_ACC_PUBLIC;
        c"listen" => zim_swoole_process_pool_listen, &process_pool::arginfo_class_Swoole_Process_Pool_listen, z::ZEND_ACC_PUBLIC;
        c"write" => zim_swoole_process_pool_write, &process_pool::arginfo_class_Swoole_Process_Pool_write, z::ZEND_ACC_PUBLIC;
        c"sendMessage" => zim_swoole_process_pool_sendMessage, &process_pool::arginfo_class_Swoole_Process_Pool_sendMessage, z::ZEND_ACC_PUBLIC;
        c"detach" => zim_swoole_process_pool_detach, &process_pool::arginfo_class_Swoole_Process_Pool_detach, z::ZEND_ACC_PUBLIC;
        c"start" => zim_swoole_process_pool_start, &process_pool::arginfo_class_Swoole_Process_Pool_start, z::ZEND_ACC_PUBLIC;
        c"stop" => zim_swoole_process_pool_stop, &process_pool::arginfo_class_Swoole_Process_Pool_stop, z::ZEND_ACC_PUBLIC;
        c"shutdown" => zim_swoole_process_pool_shutdown, &process_pool::arginfo_class_Swoole_Process_Pool_shutdown, z::ZEND_ACC_PUBLIC;
    ];
}

/// Zend's trap and bailout, for the pool's Rust worker loops, which call PHP
/// inside the trap and return deferred escapes to their owners.
struct Bailouts;

/// Keep the server's PHP dispatch thread identifiable while the native loop runs.
pub fn with_php_server_loop<R>(body: impl FnOnce() -> R) -> R {
    let previous = IN_PHP_SERVER_LOOP.replace(true);
    let result = body();
    IN_PHP_SERVER_LOOP.set(previous);
    result
}

// Native reactor threads do not have a PHP executor.
fn pool_unwind_exit() -> bool {
    (OWNER.get().is_some() || IN_PHP_SERVER_LOOP.get())
        && swoole_rs_zend::host::unwind_exit_pending()
}

impl process::pool::Bailouts for Bailouts {
    fn contain(&self, body: &mut dyn FnMut()) -> bool {
        if let Err(bailout) = swoole_rs_zend::contain_with(body) {
            bailout.defer();
            return true;
        }
        pool_unwind_exit()
    }

    fn defer(&self) {
        if !pool_unwind_exit() {
            swoole_rs_zend::bailout::Bailout.defer();
        }
    }

    fn pending(&self) -> bool {
        swoole_rs_zend::bailout::pending() || pool_unwind_exit()
    }
}

/// `php_swoole_process_pool_minit`: register `Swoole\Process\Pool`.
/// Runs after the Process MINIT.
pub fn php_swoole_process_pool_minit(minit: &Minit) {
    process::pool::set_bailout(&Bailouts);
    minit.register_object::<PoolObject>(c"Swoole\\Process\\Pool", METHODS.table(), 0);
    for name in [c"master_pid", c"workerPid", c"workerId"] {
        minit.property_long(&POOL, name, -1, ZEND_ACC_PUBLIC);
    }
    minit.property_null(&POOL, c"workers", ZEND_ACC_PUBLIC);
    // Upstream declares the bools with -1 (true).
    for name in [c"workerRunning", c"running"] {
        minit.property_bool(&POOL, name, true, ZEND_ACC_PUBLIC);
    }
}

/// `timer_if_use_reactor()` inside a running pool: not in its master, nor in a
/// synchronous worker loop, which dispatches timers itself. `None` outside a pool.
pub(crate) fn timer_uses_reactor(master: bool) -> Option<bool> {
    current().map(|pool| !master && (pool.is_async() || !pool.has_main_loop()))
}

fn update_bool(object: &Value, name: &std::ffi::CStr, value: bool) {
    if let Some(props) = object.props(Some(&POOL)) {
        props.bool(name, value);
    }
}

fn update_long(object: &Value, name: &std::ffi::CStr, value: i64) {
    if let Some(props) = object.props(Some(&POOL)) {
        props.long(name, value);
    }
}

fn getpid() -> i64 {
    i64::from(process::os::getpid())
}

/// Call a pool callback with `$pool` (and the worker id), as upstream's
/// `zend::function::call`; warn "%s->onX handler error" on failure.
fn dispatch(
    callable: &Callable,
    object: &Value,
    worker: Option<i64>,
    coroutine: bool,
    event: &str,
) {
    let id = Owned::long(worker.unwrap_or(0));
    let args: &[&Value] = if worker.is_some() {
        &[object, &id]
    } else {
        &[object]
    };
    let called = callable.call(args, coroutine);
    if !called && !swoole_rs_zend::bailout::pending() {
        handler_error(object, event);
    }
}

/// `php_swoole_error(E_WARNING, "%s->onX handler error")`.
fn handler_error(object: &Value, event: &str) {
    notice(
        E_WARNING,
        &message!(
            "{}->{event} handler error",
            object.value_name().to_string_lossy()
        ),
    );
}

/// `process_pool_signal_handler`.
extern "C" fn on_signal(signo: c_int) {
    if let Some(pool) = current() {
        signal(pool, signo);
    }
}

/// `ProcessPool::signal` in this process's worker (or null).
fn signal(pool: PoolRef<'_>, signo: c_int) {
    methods::signal(
        swoole_rs_server::process_pool_native(),
        pool,
        signo,
        CURRENT_WORKER.load(Ordering::Acquire).cast(),
    );
}

/// The object a pool callback belongs to ([`OWNER`], copied into `slot`), and
/// its data.
fn owner(slot: &mut Owned) -> Option<(&Value, &PoolObject)> {
    *slot = OWNER.get()?.get()?;
    let object = &**slot;
    Some((object, object.custom()?))
}

fn on_worker_start(pool: PoolRef<'_>, worker: Worker<'_>) {
    let mut slot = Owned::default();
    let Some((object, this)) = owner(&mut slot) else {
        return;
    };
    host::reset_worker_type();
    if swoole_rs_zend::bailout::pending() {
        slot.delref();
        return;
    }
    CURRENT.store(pool.raw(), Ordering::Release);
    CURRENT_WORKER.store(worker.raw().cast(), Ordering::Release);
    let id = i64::from(worker.id());
    update_bool(object, c"running", true);
    update_bool(object, c"workerRunning", true);
    update_long(object, c"workerPid", getpid());
    update_long(object, c"workerId", id);
    methods::set_worker_type(WorkerType::Event);
    swoole_rs_corebase::swr_v1_core_set_enable_coroutine(this.enable_coroutine.get());
    if let Some(callable) = this.on_worker_start.get() {
        let coroutine = this.enable_coroutine.get();
        dispatch(&callable, object, Some(id), coroutine, "onWorkerStart");
    }
    if swoole_rs_zend::bailout::pending() {
        slot.delref();
        return;
    }
    let term = this.on_message.is_set() || this.enable_coroutine.get();
    worker_signals(term);
    slot.delref();
}

/// The worker's handler for SIGTERM (when `term`), SIGWINCH and SIGRTMIN, where
/// none is set.
fn worker_signals(term: bool) {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let rtmin = Some(libc::SIGRTMIN());
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    let rtmin = None;
    let signals = [term.then_some(libc::SIGTERM), Some(libc::SIGWINCH), rtmin];
    for signo in signals.into_iter().flatten() {
        if !swoole_signal_isset(signo) {
            _ = host::signal_swap(signo, SignalHandler::new(on_signal), false);
        }
    }
}

fn on_message(_: PoolRef<'_>, message: &mut RecvData<'_>) {
    let mut slot = Owned::default();
    let Some((object, this)) = owner(&mut slot) else {
        return;
    };
    let data = message_data(message);
    worker_busy(true);
    // The onMessage callable `start()` required.
    let callable = this.on_message.get();
    let coroutine = this.enable_coroutine.get();
    let called = callable
        .as_ref()
        .is_some_and(|callable| callable.call(&[object, &data], coroutine));
    drop(callable);
    let bailed = swoole_rs_zend::bailout::pending();
    if !called && !bailed {
        handler_error(object, "onMessage");
    }
    if !bailed {
        worker_busy(false);
    }
    drop(data);
    slot.delref();
}

fn worker_stopped(worker: Worker<'_>, exit: bool) {
    let mut slot = Owned::default();
    let Some((object, this)) = owner(&mut slot) else {
        return;
    };
    update_bool(object, c"running", false);
    update_bool(object, c"workerRunning", false);
    let (handler, event) = if exit {
        (&this.on_worker_exit, "onWorkerExit")
    } else {
        (&this.on_worker_stop, "onWorkerStop")
    };
    if let Some(callable) = handler.get() {
        let id = i64::from(worker.id());
        dispatch(&callable, object, Some(id), false, event);
    }
}

fn on_worker_stop(_: PoolRef<'_>, worker: Worker<'_>) {
    worker_stopped(worker, false);
}

fn on_worker_exit(_: PoolRef<'_>, worker: Worker<'_>) {
    worker_stopped(worker, true);
}

fn on_start(_: PoolRef<'_>) {
    let mut slot = Owned::default();
    if let Some((object, this)) = owner(&mut slot) {
        update_long(object, c"master_pid", getpid());
        update_bool(object, c"running", true);
        methods::set_worker_type(WorkerType::Master);
        swoole_rs_corebase::swr_v1_core_set_enable_coroutine(false);
        if let Some(callable) = this.on_start.get() {
            dispatch(&callable, object, None, false, "onStart");
        }
    }
    slot.delref();
}

fn on_shutdown(_: PoolRef<'_>) {
    let mut slot = Owned::default();
    if let Some((object, this)) = owner(&mut slot) {
        update_bool(object, c"running", false);
        update_bool(object, c"workerRunning", false);
        if let Some(callable) = this.on_shutdown.get() {
            dispatch(&callable, object, None, false, "onShutdown");
        }
    }
    slot.delref();
}

fn construct(call: &Call) {
    let refuse = |text: String| {
        set_last_error(OPERATION_NOT_SUPPORT);
        call.throw_error(message!("{text}").as_cstr());
        call.set_bool(false);
    };
    let Some(this_value) = call.this_value() else {
        return;
    };
    let name = this_value.value_name().to_string_lossy().into_owned();
    if !cli() {
        return refuse(format!("{name} can only be used in PHP CLI mode"));
    }
    if !swoole_rs_corebase::swr_v1_core_server().is_null() {
        return refuse("cannot create server and process pool instances simultaneously".into());
    }
    // `current_pool != nullptr`, which a destroyed pool leaves true.
    if !CURRENT.load(Ordering::Acquire).is_null() {
        return refuse(
            "A process pool instance has already been created and cannot be created again".into(),
        );
    }
    if !host::main_thread() {
        set_last_error(OPERATION_NOT_SUPPORT);
        call.throw(
            exception(),
            c"This operation is only allowed in the main thread",
            -1,
        );
        call.set_bool(false);
        return;
    }
    let parsed = call.arity(1, 4).and_then(|()| {
        Ok((
            call.long(1, 0)?,
            call.long(2, IpcMode::None.code().into())?,
            call.long(3, 0)?,
            call.bool(4, false)?,
        ))
    });
    let Ok((worker_num, ipc_type, key, coroutine)) = parsed else {
        call.set_bool(false);
        return;
    };
    let Some(pool) = this(call) else {
        return;
    };
    let fail = |text: &std::ffi::CStr| {
        call.throw(exception(), text, i64::from(crate::report::errno()));
        call.set_bool(false);
    };
    if pool.pool.get().is_some() {
        call.throw_constructed_twice();
        call.set_bool(false);
        return;
    }
    if worker_num <= 0 {
        return fail(c"the parameter $worker_num must be greater than 0");
    }
    if ipc_type == IpcMode::MsgQueue.code().into() && !QueueRecord::key_is_valid(key) {
        return fail(c"the parameter $msgqueue_key is out of range");
    }
    if coroutine && ipc_type > 0 && ipc_type != IpcMode::UnixSock.code().into() {
        call.throw_error(
            c"the parameter $ipc_type must be SWOOLE_IPC_UNIXSOCK when enable coroutine",
        );
        call.set_bool(false);
        return;
    }
    let made = Pool::create(
        worker_num.c_cast::<u32>(),
        key.c_cast::<c_int>(),
        ipc_type.c_cast::<c_int>(),
        coroutine,
    );
    let Some(made) = made else {
        return fail(c"failed to create process pool");
    };
    pool.enable_coroutine.set(coroutine);
    // Empty, as checked above; creating the pool ran no PHP code.
    _ = pool.pool.set(made);
}

fn destruct(_call: &Call) {}

fn set(call: &Call) {
    let Ok(options) = process_pool::parse_class_swoole_process_pool_set(call) else {
        call.set_bool(false);
        return;
    };
    let this = this(call);
    // Each conversion below can run PHP code, which can call this object's
    // methods: the record is borrowed per write, after its value converted.
    let Some(pool) = checked(this) else {
        return;
    };
    if !swoole_rs_phpswoole::set_global(options) {
        return;
    }
    if !swoole_rs_phpcoroutines::set_coroutine_option(options) {
        return;
    }
    swoole_rs_phpswoole::php_swoole_set_aio_option(options);
    if !swoole_rs_phpswoole::setting_ok() {
        return;
    }
    // Upstream reads these two before the conversions that may throw.
    if let Some(this) = this {
        if let Some(value) = options.get(b"enable_coroutine") {
            let enable = value.truthy();
            this.enable_coroutine.set(enable);
            pool.set_is_async(enable);
        }
        if let Some(value) = options.get(b"enable_message_bus") {
            this.enable_message_bus.set(value.truthy());
        }
    }
    if let Some(value) = options.get(b"max_package_size") {
        let Some(size) = swoole_rs_phpswoole::php_swoole_parse_to_size(value)
            .and_then(|size| swoole_rs_phpswoole::nonnegative_setting(c"max_package_size", size))
        else {
            return;
        };
        pool.set_max_packet_size(packet_limit(
            pool.use_msgqueue(),
            max_package_size(i64::from(size)),
        ));
    }
    if let Some(value) = options.get(b"max_wait_time") {
        let Some(seconds) = swoole_rs_phpswoole::setting_long(value) else {
            return;
        };
        pool.set_max_wait_time(
            u32::try_from(seconds.clamp(0, u32::MAX.into())).unwrap_or(u32::MAX),
        );
    }
}

fn on(call: &Call) {
    let this = this(call);
    let Some((view, this)) = checked(this).zip(this) else {
        return;
    };
    if view.started() {
        fatal(
            E_WARNING,
            &message!("process pool is started. unable to register event callback function"),
        );
        call.set_bool(false);
        return;
    }
    let Ok(name) = call.arity(2, 2).and_then(|()| call.string(1, b"")) else {
        call.set_bool(false);
        return;
    };
    let Some(callback) = call.value(2) else {
        call.set_bool(false);
        return;
    };
    let slot = match name.to_ascii_lowercase().as_slice() {
        b"workerstart" => &this.on_worker_start,
        b"message" => {
            if view.ipc_mode() == IpcMode::None {
                call.throw(
                    exception(),
                    c"cannot set `onMessage` event with ipc_type=0",
                    i64::from(INVALID_PARAMS),
                );
                call.set_bool(false);
                return;
            }
            &this.on_message
        }
        b"workerstop" => &this.on_worker_stop,
        b"workerexit" => &this.on_worker_exit,
        b"start" => &this.on_start,
        b"shutdown" => &this.on_shutdown,
        _ => {
            notice(
                E_WARNING,
                &message!("unknown event type[{}]", String::from_utf8_lossy(name)),
            );
            call.set_bool(false);
            return;
        }
    };
    // `process_pool_set_callback`: the new callable first, so one that doesn't
    // resolve fails the call and leaves the event's callback as it was.
    let Some(created) = Callable::create(callback) else {
        call.set_bool(false);
        return;
    };
    // The slot lets go first: a destructor that bails out leaves it empty.
    if let Some(old) = slot.replace(None) {
        drop(old);
        if swoole_rs_zend::bailout::pending() {
            drop(created);
            return;
        }
    }
    // The old callable's destructor may have called on() for this event: this
    // call's callable replaces the one that stored, which drops.
    drop(slot.replace(Some(created)));
    call.set_bool(true);
}

fn unsupported(call: &Call, view: PoolRef<'_>) {
    fatal(
        E_WARNING,
        &message!("unsupported ipc type[{}]", view.ipc_mode().code()),
    );
    call.set_bool(false);
}

fn listen(call: &Call) {
    let Some(view) = checked(this(call)) else {
        return;
    };
    if view.started() {
        fatal(
            E_WARNING,
            &message!("process pool is started. unable to listen"),
        );
        call.set_bool(false);
        return;
    }
    let parsed = call
        .arity(1, 3)
        .and_then(|()| Ok((call.string(1, b"")?, call.long(2, 0)?, call.long(3, 2048)?)));
    let Ok((address, port, backlog)) = parsed else {
        call.set_bool(false);
        return;
    };
    if view.ipc_mode() != IpcMode::Socket {
        return unsupported(call, view);
    }
    let unix = address
        .get(..6)
        .is_some_and(|head| head.eq_ignore_ascii_case(b"unix:/"));
    // The address up to its first NUL, as C reads it; a unix path skips "unix:".
    let host = address.get(if unix { 5 } else { 0 }..).unwrap_or_default();
    let host =
        CString::new(host.split(|&byte| byte == 0).next().unwrap_or_default()).unwrap_or_default();
    let kind = if unix {
        swoole_rs_corebase::constants::SocketType::SW_SOCK_UNIX_STREAM
    } else {
        swoole_rs_corebase::constants::SocketType::SW_SOCK_TCP
    }
    .raw();
    let listened = methods::listen_socket(
        view,
        kind,
        &host,
        port.c_cast::<c_int>(),
        backlog.c_cast::<c_int>(),
    );
    if !listened {
        call.set_bool(false);
        return;
    }
    let configured = swoole_rs_server::view::pool_ipc_listener(view).is_some_and(|listener| {
        listener
            .socket()
            .edit(|record| record.set_fd_option_or_warn(0, 1))
    });
    if !configured {
        let error = errno();
        methods::close_listener(view);
        call.throw(
            exception(),
            c"failed to set socket nonblock",
            i64::from(error),
        );
    }
    call.set_bool(configured);
}

fn write(call: &Call) {
    let Ok(data) = call.arity(1, 1).and_then(|()| call.string(1, b"")) else {
        call.set_bool(false);
        return;
    };
    let Some(view) = checked(this(call)) else {
        return;
    };
    if view.ipc_mode() != IpcMode::Socket {
        return unsupported(call, view);
    }
    if data.is_empty() {
        call.set_bool(false);
        return;
    }
    let length = data.len().c_cast::<u32>() as usize;
    let written = methods::response(view, data.get(..length).unwrap_or(data));
    call.set_bool(written);
}

fn send_message(call: &Call) {
    let Some(view) = checked(this(call)) else {
        return;
    };
    if !view.started() {
        fatal(E_WARNING, &message!("process pool is not started."));
        call.set_bool(false);
        return;
    }
    if view.ipc_mode() != IpcMode::UnixSock {
        fatal(
            E_WARNING,
            &message!(
                "unsupported ipc type[{}], sendMessage requires SWOOLE_IPC_UNIXSOCK",
                view.ipc_mode().code()
            ),
        );
        return call.set_bool(false);
    }
    let parsed = call
        .arity(2, 2)
        .and_then(|()| Ok((call.string(1, b"")?, call.long(2, 0)?)));
    let Ok((data, worker)) = parsed else {
        call.set_bool(false);
        return;
    };
    let first = i64::from(view.start_id());
    if !(first..first + i64::from(view.worker_num())).contains(&worker) {
        fatal(E_WARNING, &message!("invalid worker_id[{worker}]"));
        return call.set_bool(false);
    }
    let sent = methods::send_message(
        swoole_rs_server::process_pool_native(),
        view,
        worker.c_cast::<u32>(),
        data,
    );
    call.set_bool(sent);
}

/// The signals `start()` takes over while the pool runs.
fn pool_signals() -> [c_int; 6] {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let rtmin = libc::SIGRTMIN();
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    let rtmin = 0;
    [
        libc::SIGTERM,
        libc::SIGUSR1,
        libc::SIGUSR2,
        libc::SIGIO,
        libc::SIGWINCH,
        rtmin,
    ]
}

fn start(call: &Call) {
    let this = this(call);
    let Some((this, pool)) = this.zip(this.and_then(|this| this.pool.get())) else {
        host::unconstructed();
        return;
    };
    let view = pool.handle();
    if view.started() {
        fatal(E_WARNING, &message!("process pool is started"));
        call.set_bool(false);
        return;
    }
    if !this.on_worker_start.is_set() && !this.on_message.is_set() {
        if view.is_async() {
            fatal(E_ERROR, &message!("require 'onWorkerStart' callback"));
            call.set_bool(false);
            return;
        } else if view.ipc_mode() != IpcMode::None {
            fatal(E_ERROR, &message!("require 'onMessage' callback"));
            call.set_bool(false);
            return;
        }
    }
    if this.on_worker_exit.is_set() && !this.enable_coroutine.get() {
        call.throw(
            exception(),
            c"cannot set `onWorkerExit` without enable_coroutine",
            i64::from(INVALID_PARAMS),
        );
        call.set_bool(false);
        return;
    }
    if !protocol(view, this.enable_message_bus.get()) {
        call.set_bool(false);
        return;
    }
    // The reactor must be cleaned up before registering signals.
    swoole_rs_corebase::reactor::swoole_event_free();
    let master_pid = getpid();
    // Keep the caller’s dispositions saved until the pool and its timers finish.
    let _signals = swoole_rs_corebase::process::signal_upstream::SignalGuard::install(
        pool_signals(),
        SignalHandler::new(on_signal),
    );
    CURRENT.store(view.raw(), Ordering::Release);
    let with_message = this.on_message.is_set();
    if !with_message {
        view.clear_main_loop();
    }
    let with_exit = this.enable_coroutine.get() && this.on_worker_exit.is_set();
    let message: MessageFn = on_message;
    let exit: WorkerFn = on_worker_exit;
    let hooks = Hooks {
        on_message: with_message.then_some(message),
        on_start: Some(on_start),
        on_shutdown: Some(on_shutdown),
        on_worker_start: Some(on_worker_start),
        on_worker_stop: Some(on_worker_stop),
        on_worker_exit: with_exit.then_some(exit),
        ..Hooks::default()
    };
    view.install(&hooks);
    OWNER.set(call.this_value().and_then(swoole_rs_zend::Weak::of));
    let started = methods::start(swoole_rs_server::process_pool_native(), view);
    if started {
        methods::wait(swoole_rs_server::process_pool_native(), view);
    }
    OWNER.set(None);
    CURRENT.store(ptr::null_mut(), Ordering::Release);
    if getpid() != master_pid {
        return;
    }
    if started
        && !swoole_rs_zend::bailout::pending()
        && swoole_rs_corebase::timer::thread_timer_detached()
    {
        swoole_rs_corebase::timer::swoole_timer_free();
    }
    if !started && !swoole_rs_zend::bailout::pending() {
        call.set_bool(false);
    }
}

/// The pool's protocol: messages over a bus whose packets are zend strings, or
/// a stream.
fn protocol(pool: PoolRef<'_>, message_bus: bool) -> bool {
    if !message_bus {
        methods::set_protocol(
            swoole_rs_server::process_pool_native(),
            pool,
            Protocol::Stream,
        );
        return true;
    }
    if !pool.has_message_bus()
        && !methods::create_message_bus(swoole_rs_server::process_pool_native(), pool)
    {
        return false;
    }
    // The pool's message bus, whose allocator its next buffer uses.
    swoole_rs_server::pool_bus_set_allocator(pool, swoole_rs_phpswoole::zend_string_allocator());
    methods::set_protocol(
        swoole_rs_server::process_pool_native(),
        pool,
        Protocol::Message,
    );
    true
}

fn detach(call: &Call) {
    call.set_bool(
        current()
            .is_some_and(|pool| methods::detach(swoole_rs_server::process_pool_native(), pool)),
    );
}

fn get_process(call: &Call) {
    let Some(view) = current() else {
        call.set_bool(false);
        return;
    };
    let Ok(mut id) = call.arity(0, 1).and_then(|()| call.long(1, -1)) else {
        call.set_bool(false);
        return;
    };
    if id >= i64::from(view.worker_num()) {
        notice(E_WARNING, &message!("invalid worker_id[{id}]"));
        call.set_bool(false);
        return;
    }
    if id < 0 {
        id = i64::from(methods::swoole_get_worker_id());
    }
    // `$this`, of the registered class.
    let Some(props) = call.props(Some(&POOL)) else {
        return;
    };
    // A Process copy borrows this pool's queue or pipe, so it keeps the pool.
    let pool = this(call)
        .and_then(|object| object.pool.get())
        .filter(|pool| ptr::eq(pool.record.get(), CURRENT.load(Ordering::Acquire)));
    // The property reads null meanwhile; creating a Process object runs no PHP code.
    props.edit_array(c"workers", |workers| {
        // Separated: a new worker is added in place.
        if workers.as_mut_ptr().is_none() {
            return;
        }
        let key = id.cast_unsigned();
        let class = crate::process::process_class();
        let existing = workers.array().and_then(|table| table.index(key));
        match existing.filter(|found| !found.is_null()) {
            None => {
                let object = class.create_object();
                let mut copy = WorkerRecord::empty();
                let index = usize::try_from(id).unwrap_or(usize::MAX);
                let pipe = worker_record::copy_for_process(view, index, &mut copy);
                if let Some(props) = object.props(Some(class)) {
                    props.long(c"id", i64::from(copy.id()));
                    props.long(c"pid", i64::from(copy.pid()));
                    if view.ipc_mode() == IpcMode::UnixSock {
                        props.long(c"pipe", pipe.map_or(-1, |pipe| i64::from(pipe.fd())));
                    }
                }
                // Upstream passes PIPE_TYPE_STREAM as enable_coroutine and async as the pipe
                // type, so an async pool's pipe reads as a stream. The Process object takes
                // the copy.
                set_worker_of(&object, copy, true, view.is_async());
                if let Some(pool) = pool {
                    crate::process::keep_pool(&object, Rc::clone(pool));
                }
                // The table takes the new object's reference.
                workers.update_index(key, object);
            }
            Some(found) => {
                if let Some(worker) = crate::process::worker_of(found) {
                    let index = usize::try_from(id).unwrap_or(usize::MAX);
                    let pid = view.worker(index).map_or(0, Worker::pid);
                    if worker.pid() != pid {
                        worker.set_pid(pid);
                        if let Some(props) = found.props(Some(class)) {
                            props.long(c"pid", i64::from(pid));
                        }
                    }
                }
            }
        }
        // The return value shares the element (`ZVAL_COPY`).
        if let Some(found) = workers.array().and_then(|table| table.index(key)) {
            call.set_owned(found.copy());
        }
    });
}

fn stop(_call: &Call) {
    if let Some(pool) = current() {
        // SIGTERM's action: stop running and stop this worker.
        signal(pool, libc::SIGTERM);
    }
}

fn shutdown(call: &Call) {
    let Some(pool) = current() else {
        call.throw(
            exception(),
            c"The process pool is not started",
            i64::from(INVALID_PARAMS),
        );
        call.set_bool(false);
        return;
    };
    call.set_bool(methods::shutdown(
        swoole_rs_server::process_pool_native(),
        pool,
    ));
}

handlers! {
    zim_swoole_process_pool___construct => construct;
    zim_swoole_process_pool___destruct => destruct;
    zim_swoole_process_pool_set => set;
    zim_swoole_process_pool_on => on;
    zim_swoole_process_pool_getProcess => get_process;
    zim_swoole_process_pool_listen => listen;
    zim_swoole_process_pool_write => write;
    zim_swoole_process_pool_sendMessage => send_message;
    zim_swoole_process_pool_detach => detach;
    zim_swoole_process_pool_start => start;
    zim_swoole_process_pool_stop => stop;
    zim_swoole_process_pool_shutdown => shutdown;
}
