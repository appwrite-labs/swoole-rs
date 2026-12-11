//! Registration, object state and method handlers for `Swoole\Process`.
use crate::{
    host::{self, Callable},
    report::{INVALID_PARAMS, cli, errno, fatal, notice, set_last_error, sys},
    signal::signal,
    worker::{self, Slot as WorkerSlot, WorkerView},
};
use std::{
    cell::{Cell, OnceCell},
    ffi::{CStr, c_int, c_long},
    rc::Rc,
    sync::atomic::{AtomicU32, Ordering},
};
use swoole_rs_corebase::ossupport::QueueRecord;
use swoole_rs_corebase::process::worker_record::{Worker, WorkerRecord};
use swoole_rs_corebase::tls::socket_pair::{CLOSE_MASTER, CLOSE_WORKER};
use swoole_rs_corebase::{CCast, constants::SW_MSGMAX};
use swoole_rs_phpstubs::process;
use swoole_rs_zend::{
    Call, Class, Custom, CustomClass, E_ERROR, E_WARNING, Minit, Owned, Value, ZString, handlers,
    message,
    sys::{IS_NULL, ZEND_ACC_PRIVATE, ZEND_ACC_PUBLIC},
};
use swoole_rs_zend::{method_table, sys as z};

/// What a method asks of the executor with only its call in hand: the function
/// takes a [`Php`](swoole_rs_zend::Php), so only a thread that runs PHP reaches
/// the shim, whose declaration stays private to this module.
mod leased {
    unsafe extern "C" {
        /// `ftok(zend_get_executed_filename(), 1)`: it reads this thread's
        /// executor for the file whose code runs and stats that file. Runs no
        /// PHP code.
        safe fn swr_zend_process_ftok() -> libc::key_t;
    }

    /// The System V key of the file whose code is running; -1 for none.
    pub(super) fn executed_file_key(_php: swoole_rs_zend::Php<'_>) -> libc::key_t {
        swr_zend_process_ftok()
    }
}

/// `Swoole\Process::IPC_NOWAIT` (`MSGQUEUE_NOWAIT`).
const IPC_NOWAIT: i64 = 1 << 8;
const MSGQUEUE_ORIENT: i64 = 1;
const MSGQUEUE_BALANCE: i64 = swoole_rs_corebase::process::worker_record::MSGQUEUE_BALANCE as i64;
const PIPE_TYPE_STREAM: i64 = 1;
const PIPE_TYPE_DGRAM: i64 = 2;

static PROCESS: CustomClass<Process> = CustomClass::new();

/// `round_process_id`: the id of the next process made outside a server worker.
static ROUND_ID: AtomicU32 = AtomicU32::new(0);

/// The PHP process object's worker, exported socket, and configuration.
/// Its worker slot retains the worker record. A process from `Pool::getProcess`
/// also keeps the pool alive while it borrows the pool's queue or pipe.
#[derive(Default)]
struct Process {
    /// Caches the first successful `exportSocket` result and drops before the worker.
    socket: OnceCell<Owned>,
    worker: WorkerSlot,
    /// Whether its pipe type is `PIPE_TYPE_STREAM`, all `exportSocket` asks of it.
    stream_pipe: Cell<bool>,
    enable_coroutine: Cell<bool>,
    blocking: Cell<bool>,
    /// The pool whose queue or pipe the worker borrows, dropped after the worker.
    pool: OnceCell<Rc<crate::pool::Pool>>,
}

impl Custom for Process {
    fn class() -> &'static CustomClass<Self> {
        &PROCESS
    }
    fn new() -> Self {
        Self::default()
    }
}

/// `Swoole\Process`.
#[must_use]
pub fn process_class() -> &'static Class {
    &PROCESS
}

/// `$this`, which every instance method runs on.
fn this<'c>(call: &'c Call<'_>) -> Option<&'c Process> {
    call.custom()
}

/// `php_swoole_process_get_and_check_worker`: fatal without a constructed worker.
/// None once the error returns (no fatal-error hook is installed).
fn checked(process: Option<&Process>) -> Option<Worker<'_>> {
    let worker = process.and_then(|process| process.worker.get());
    if worker.is_none() {
        host::unconstructed();
    }
    worker
}

/// The worker of a Process object (none before its constructor ran).
pub(crate) fn worker_of(object: &Value) -> Option<Worker<'_>> {
    object.custom::<Process>()?.worker.get()
}

/// A process borrowed from a pool inherits its coroutine mode. Pool Unix sockets are datagrams.
pub(crate) fn set_pool_worker(object: &Value, worker: WorkerRecord, enable_coroutine: bool) {
    if let Some(process) = object.custom::<Process>()
        && process.worker.set(worker)
    {
        configure(process, enable_coroutine, false);
    }
}

/// A Process from `Pool::getProcess` keeps `pool`, whose queue or pipe its worker borrows.
pub(crate) fn keep_pool(object: &Value, pool: Rc<crate::pool::Pool>) {
    if let Some(process) = object.custom::<Process>() {
        _ = process.pool.set(pool);
    }
}

/// A live worker's queue, or null.
fn queue_of(worker: Worker<'_>) -> *mut QueueRecord {
    worker.queue().cast()
}

/// `f` over a live worker's queue, or `None` when it has none.
fn with_queue<R>(worker: Worker<'_>, f: impl FnOnce(&QueueRecord) -> R) -> Option<R> {
    // SAFETY: null, or a queue its Process object owns or its pool does, which the
    // Process keeps: it lives until `freeQueue` or the Process's drop, neither of
    // which runs during `f`.
    unsafe { queue_of(worker).as_ref() }.map(f)
}

fn view(worker: Worker<'_>) -> WorkerView {
    worker::view(worker)
}

// `swoole_set_process_name()` (php_swoole.cc), which `Process::name()` aliases.
use swoole_rs_phpswoole::zif_swoole_set_process_name;

method_table! {
    static METHODS = [
        c"__construct" => zim_swoole_process___construct, &process::arginfo_class_Swoole_Process___construct, z::ZEND_ACC_PUBLIC;
        c"__destruct" => zim_swoole_process___destruct, &process::arginfo_class_Swoole_Process___destruct, z::ZEND_ACC_PUBLIC;
        c"wait" => zim_swoole_process_wait, &process::arginfo_class_Swoole_Process_wait, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"signal" => zim_swoole_process_signal, &process::arginfo_class_Swoole_Process_signal, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"alarm" => zim_swoole_process_alarm, &process::arginfo_class_Swoole_Process_alarm, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"kill" => zim_swoole_process_kill, &process::arginfo_class_Swoole_Process_kill, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"daemon" => zim_swoole_process_daemon, &process::arginfo_class_Swoole_Process_daemon, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        c"setAffinity" => crate::affinity::zim_swoole_process_setAffinity, &process::arginfo_class_Swoole_Process_setAffinity, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        c"getAffinity" => crate::affinity::zim_swoole_process_getAffinity, &process::arginfo_class_Swoole_Process_getAffinity, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"setPriority" => zim_swoole_process_setPriority, &process::arginfo_class_Swoole_Process_setPriority, z::ZEND_ACC_PUBLIC;
        c"getPriority" => zim_swoole_process_getPriority, &process::arginfo_class_Swoole_Process_getPriority, z::ZEND_ACC_PUBLIC;
        c"set" => zim_swoole_process_set, &process::arginfo_class_Swoole_Process_set, z::ZEND_ACC_PUBLIC;
        c"setTimeout" => zim_swoole_process_setTimeout, &process::arginfo_class_Swoole_Process_setTimeout, z::ZEND_ACC_PUBLIC;
        c"setBlocking" => zim_swoole_process_setBlocking, &process::arginfo_class_Swoole_Process_setBlocking, z::ZEND_ACC_PUBLIC;
        c"useQueue" => zim_swoole_process_useQueue, &process::arginfo_class_Swoole_Process_useQueue, z::ZEND_ACC_PUBLIC;
        c"statQueue" => zim_swoole_process_statQueue, &process::arginfo_class_Swoole_Process_statQueue, z::ZEND_ACC_PUBLIC;
        c"freeQueue" => zim_swoole_process_freeQueue, &process::arginfo_class_Swoole_Process_freeQueue, z::ZEND_ACC_PUBLIC;
        c"start" => zim_swoole_process_start, &process::arginfo_class_Swoole_Process_start, z::ZEND_ACC_PUBLIC;
        c"write" => zim_swoole_process_write, &process::arginfo_class_Swoole_Process_write, z::ZEND_ACC_PUBLIC;
        c"close" => zim_swoole_process_close, &process::arginfo_class_Swoole_Process_close, z::ZEND_ACC_PUBLIC;
        c"read" => zim_swoole_process_read, &process::arginfo_class_Swoole_Process_read, z::ZEND_ACC_PUBLIC;
        c"push" => zim_swoole_process_push, &process::arginfo_class_Swoole_Process_push, z::ZEND_ACC_PUBLIC;
        c"pop" => zim_swoole_process_pop, &process::arginfo_class_Swoole_Process_pop, z::ZEND_ACC_PUBLIC;
        c"exit" => zim_swoole_process_exit, &process::arginfo_class_Swoole_Process_exit, z::ZEND_ACC_PUBLIC;
        c"exec" => zim_swoole_process_exec, &process::arginfo_class_Swoole_Process_exec, z::ZEND_ACC_PUBLIC;
        c"exportSocket" => zim_swoole_process_exportSocket, &process::arginfo_class_Swoole_Process_exportSocket, z::ZEND_ACC_PUBLIC;
        c"name" => zif_swoole_set_process_name, &process::arginfo_class_Swoole_Process_name, 0;
    ];
}

/// `php_swoole_process_minit`: register `Swoole\Process`, its constants and
/// properties, and (when pcntl is absent) the signal constants.
pub fn php_swoole_process_minit(minit: &Minit) {
    minit.register_object::<Process>(c"Swoole\\Process", METHODS.table(), 0);
    for (name, value) in [
        (c"IPC_NOWAIT", IPC_NOWAIT),
        (c"PIPE_MASTER", i64::from(CLOSE_MASTER)),
        (c"PIPE_WORKER", i64::from(CLOSE_WORKER)),
        (c"PIPE_READ", worker::CLOSE_READ),
        (c"PIPE_WRITE", worker::CLOSE_WRITE),
        (c"PIPE_TYPE_NONE", 0),
        (c"PIPE_TYPE_STREAM", PIPE_TYPE_STREAM),
        (c"PIPE_TYPE_DGRAM", PIPE_TYPE_DGRAM),
    ] {
        minit.class_constant_long(&PROCESS, name, value);
    }
    for name in [c"pipe", c"msgQueueId", c"msgQueueKey", c"pid", c"id"] {
        minit.property_null(&PROCESS, name, ZEND_ACC_PUBLIC);
    }
    minit.property_null(&PROCESS, c"callback", ZEND_ACC_PRIVATE);
    if !swoole_rs_zend::module_loaded(c"pcntl") {
        for (name, value) in signal_constants() {
            minit.long_constant(name, value);
        }
    }
    minit.long_constant(c"SWOOLE_MSGQUEUE_ORIENT", MSGQUEUE_ORIENT);
    minit.long_constant(c"SWOOLE_MSGQUEUE_BALANCE", MSGQUEUE_BALANCE);
}

/// The 31 signal constants and friends upstream registers without pcntl, in its order.
fn signal_constants() -> Vec<(&'static CStr, i64)> {
    let mut constants = vec![
        (c"SIGHUP", libc::SIGHUP),
        (c"SIGINT", libc::SIGINT),
        (c"SIGQUIT", libc::SIGQUIT),
        (c"SIGILL", libc::SIGILL),
        (c"SIGTRAP", libc::SIGTRAP),
        (c"SIGABRT", libc::SIGABRT),
        (c"SIGBUS", libc::SIGBUS),
        (c"SIGFPE", libc::SIGFPE),
        (c"SIGKILL", libc::SIGKILL),
        (c"SIGUSR1", libc::SIGUSR1),
        (c"SIGSEGV", libc::SIGSEGV),
        (c"SIGUSR2", libc::SIGUSR2),
        (c"SIGPIPE", libc::SIGPIPE),
        (c"SIGALRM", libc::SIGALRM),
        (c"SIGTERM", libc::SIGTERM),
    ];
    #[cfg(any(target_os = "linux", target_os = "android"))]
    constants.push((c"SIGSTKFLT", libc::SIGSTKFLT));
    constants.extend([
        (c"SIGCHLD", libc::SIGCHLD),
        (c"SIGCONT", libc::SIGCONT),
        (c"SIGSTOP", libc::SIGSTOP),
        (c"SIGTSTP", libc::SIGTSTP),
        (c"SIGTTIN", libc::SIGTTIN),
        (c"SIGTTOU", libc::SIGTTOU),
        (c"SIGURG", libc::SIGURG),
        (c"SIGXCPU", libc::SIGXCPU),
        (c"SIGXFSZ", libc::SIGXFSZ),
        (c"SIGVTALRM", libc::SIGVTALRM),
        (c"SIGPROF", libc::SIGPROF),
        (c"SIGWINCH", libc::SIGWINCH),
        (c"SIGIO", libc::SIGIO),
    ]);
    #[cfg(any(target_os = "linux", target_os = "android"))]
    constants.push((c"SIGPWR", libc::SIGPWR));
    constants.push((c"SIGSYS", libc::SIGSYS));
    let mut all: Vec<(&'static CStr, i64)> = constants
        .into_iter()
        .map(|(name, value)| (name, i64::from(value)))
        .collect();
    all.extend([
        (c"SIG_IGN", crate::signal::SIG_IGN),
        (c"PRIO_PROCESS", i64::from(libc::PRIO_PROCESS)),
        (c"PRIO_PGRP", i64::from(libc::PRIO_PGRP)),
        (c"PRIO_USER", i64::from(libc::PRIO_USER)),
    ]);
    all
}

/// `php_swoole_process_get_and_check_worker`: the worker of a Process object, which
/// the object keeps for as long as it lives; none, with the error raised, before
/// its constructor ran.
pub fn checked_worker(object: &Value) -> Option<Worker<'_>> {
    checked(object.custom())
}

/// Retain a constructed Process's native worker, pipe and queue for a server.
pub fn retained_worker(object: &Value) -> Option<swoole_rs_server::process_worker::ProcessWorker> {
    let process = object.custom::<Process>();
    checked(process)?;
    process?.worker.retain()
}

/// `php_swoole_process_set_worker`'s flags, once the object has its worker.
fn configure(process: &Process, enable_coroutine: bool, stream_pipe: bool) {
    process.stream_pipe.set(stream_pipe);
    process.enable_coroutine.set(enable_coroutine);
    process.blocking.set(true);
}

/// `php_swoole_process_start`: in the child, run the callback, then bail out
/// as `exit` would. Escapes stay pending for the outer native boundary.
/// `worker` is the Process object `this`'s.
pub fn start_worker(worker: Worker<'_>, this: &Value) {
    start_child(worker, this);
}

/// [`start_worker`] on `$this`.
fn start_child(worker: Worker<'_>, this: &Value) {
    if this.object().is_none() {
        return;
    }
    // The declared private property.
    let callable = match this.read_property(Some(&PROCESS), c"callback") {
        Ok(callback) => callback.as_deref().and_then(Callable::create),
        Err(bailout) => {
            bailout.defer();
            None
        }
    };
    let Some(callable) = callable else {
        return;
    };
    worker::child_enter(worker);
    let worker = view(worker);
    for (redirect, target) in [
        (worker.redirect_stdin, libc::STDIN_FILENO),
        (worker.redirect_stdout, libc::STDOUT_FILENO),
        (worker.redirect_stderr, libc::STDERR_FILENO),
    ] {
        // Without a pipe, `dup2(-1, …)` fails as upstream's does.
        if redirect && swoole_rs_corebase::sys::dup2(worker.pipe.unwrap_or(-1), target).is_err() {
            sys(E_WARNING, &message!("dup2() failed"));
        }
    }
    host::reset_worker_type();
    if swoole_rs_zend::bailout::pending() {
        return;
    }
    if let Some(props) = this.props(Some(&PROCESS)) {
        props.long(c"pid", i64::from(worker.pid));
        if let Some(pipe) = worker.pipe {
            props.long(c"pipe", i64::from(pipe));
        }
    }
    let coroutine = this
        .custom::<Process>()
        .is_some_and(|process| process.enable_coroutine.get());
    if swoole_rs_zend::bailout::pending() || (coroutine && !host::reactor_init()) {
        drop(callable);
        return;
    }
    // `$this` is the callable's one argument.
    let called = callable.call(&[this], coroutine);
    let bailed = swoole_rs_zend::bailout::pending();
    if !called && !bailed {
        notice(
            E_WARNING,
            &message!(
                "{}->onStart handler error",
                this.value_name().to_string_lossy()
            ),
        );
    }
    if coroutine && !bailed {
        host::event_wait();
    }
    drop(callable);
    // Equivalent to exit once the enclosing Rust frames have returned.
    swoole_rs_zend::bailout::Bailout.defer();
}

fn construct(call: &Call) {
    let parsed = call.arity(1, 4).and_then(|()| {
        call.func(1)?;
        Ok((
            call.bool(2, false)?,
            call.long(3, PIPE_TYPE_DGRAM)?,
            call.bool(4, false)?,
        ))
    });
    let Ok((redirect, mut pipe_type, enable_coroutine)) = parsed else {
        call.set_bool(false);
        return;
    };
    let Some((process, object)) = this(call).zip(call.this_value()) else {
        return;
    };
    let name = object.value_name().to_string_lossy();
    let refuse = |text| {
        call.throw_error(message!("{text}").as_cstr());
        call.set_bool(false);
    };
    if process.worker.get().is_some() {
        call.throw_constructed_twice();
        call.set_bool(false);
        return;
    }
    if !cli() {
        return refuse(format!("{name} can only be used in PHP CLI mode"));
    }
    match host::construct_guard() {
        Err(host::ConstructRefusal::Master) => {
            return refuse(format!("{name} can't be used in master process"));
        }
        Err(host::ConstructRefusal::AsyncThreads) => {
            return refuse(format!("unable to create {name} with async-io threads"));
        }
        Ok(()) => {}
    }
    drop(name);
    // Publish only after the worker's fallible pipe setup succeeds.
    let prepared = WorkerSlot::default();
    prepared.set(worker::new());
    let Some(worker) = prepared.get() else {
        return;
    };
    let mut pipe = None;
    if !worker::share(&prepared, worker) {
        if redirect {
            worker::redirect(worker);
            pipe_type = PIPE_TYPE_STREAM;
        }
        let base = host::worker_base();
        if ROUND_ID.load(Ordering::Relaxed) == 0 {
            ROUND_ID.store(base, Ordering::Relaxed);
        }
        let id = ROUND_ID.fetch_add(1, Ordering::Relaxed);
        worker::set_id(worker, id);
        if pipe_type > 0 {
            let socket_type = if pipe_type == PIPE_TYPE_STREAM {
                libc::SOCK_STREAM
            } else {
                libc::SOCK_DGRAM
            };
            let Some(fd) = prepared.open_pipe(socket_type) else {
                call.throw(
                    swoole_rs_phpswoole::exception(),
                    c"failed to create unix soccket",
                    i64::from(errno()),
                );
                call.set_bool(false);
                return;
            };
            pipe = Some(fd);
        }
    }
    let id = view(worker).id;
    if !process.worker.publish(prepared) {
        call.throw_constructed_twice();
        call.set_bool(false);
        return;
    }
    if let Some(fd) = pipe {
        call.update_property_long(Some(&PROCESS), c"pipe", i64::from(fd));
    }
    call.update_property_long(Some(&PROCESS), c"id", i64::from(id));
    if let Some((props, callback)) = object.props(Some(&PROCESS)).zip(call.value(1)) {
        props.value(c"callback", callback);
    }
    // Upstream keeps the pipe type as an `int`.
    let stream_pipe = i64::from(pipe_type.c_cast::<c_int>()) == PIPE_TYPE_STREAM;
    configure(process, enable_coroutine, stream_pipe);
}

fn destruct(_call: &Call) {}

fn wait(call: &Call) {
    let Ok(blocking) = call.arity(0, 1).and_then(|()| call.bool(1, true)) else {
        call.set_bool(false);
        return;
    };
    let mut status = 0;
    let options = if blocking { 0 } else { libc::WNOHANG };
    let Ok(Some(pid)) = swoole_rs_corebase::sys::waitpid(-1, Some(&mut status), options) else {
        call.set_bool(false);
        return;
    };
    call.set_array();
    call.add_assoc_long(c"pid", i64::from(pid));
    call.add_assoc_long(c"code", i64::from(libc::WEXITSTATUS(status)));
    call.add_assoc_long(c"signal", i64::from(libc::WTERMSIG(status)));
}

fn use_queue(call: &Call) {
    let parsed = call.arity(0, 3).and_then(|()| {
        Ok((
            call.long(1, 0)?,
            call.long(2, MSGQUEUE_BALANCE)?,
            call.long(3, -1)?,
        ))
    });
    let Ok((mut key, mut mode, capacity)) = parsed else {
        call.set_bool(false);
        return;
    };
    let process = this(call);
    let Some(worker) = checked(process) else {
        return;
    };
    if key > 0 && !QueueRecord::key_is_valid(key) {
        fatal(
            E_WARNING,
            &message!("message queue key is out of range [{key}]"),
        );
        call.set_bool(false);
        return;
    }
    if key <= 0 {
        key = i64::from(leased::executed_file_key(call.php()));
    }
    let blocking = mode & IPC_NOWAIT == 0;
    if !blocking {
        mode &= !IPC_NOWAIT;
    }
    let mut queue = QueueRecord::new(key.c_cast::<i32>(), true, 0);
    if !queue.ready() {
        call.set_bool(false);
        return;
    }
    if !blocking {
        queue.set_blocking(false);
    }
    if let Ok(capacity) = usize::try_from(capacity)
        && capacity > 0
    {
        queue.set_capacity(capacity);
    }
    let id = queue.id();
    if let Some(process) = process {
        process.worker.own_queue(queue);
    }
    let mode = mode.c_cast::<u8>();
    worker.set_msgqueue_mode(mode);
    call.update_property_long(Some(&PROCESS), c"msgQueueId", i64::from(id));
    call.update_property_long(Some(&PROCESS), c"msgQueueKey", key);
    call.set_bool(true);
}

fn stat_queue(call: &Call) {
    let Some(worker) = checked(this(call)) else {
        return;
    };
    let Some(stat) = with_queue(worker, QueueRecord::stat) else {
        fatal(
            E_WARNING,
            &message!("no queue, can't get stats of the queue"),
        );
        call.set_bool(false);
        return;
    };
    let Some((num, bytes)) = stat else {
        call.set_bool(false);
        return;
    };
    call.set_array();
    call.add_assoc_long(c"queue_num", num.c_cast::<i64>());
    call.add_assoc_long(c"queue_bytes", bytes.c_cast::<i64>());
}

fn free_queue(call: &Call) {
    let process = this(call);
    if checked(process).is_none() {
        return;
    }
    call.set_bool(process.is_some_and(|process| process.worker.free_queue()));
}

fn kill(call: &Call) {
    let parsed = call
        .arity(1, 2)
        .and_then(|()| Ok((call.long(1, 0)?, call.long(2, i64::from(libc::SIGTERM))?)));
    let Ok((pid, sig)) = parsed else {
        call.set_bool(false);
        return;
    };
    let (Ok(pid), Ok(sig @ 0..)) = (c_int::try_from(pid), c_int::try_from(sig)) else {
        fatal(E_WARNING, &message!("invalid pid[{pid}] or signal[{sig}]"));
        call.set_bool(false);
        return;
    };
    if let Err(error) = swoole_rs_corebase::process::os::kill(pid, sig) {
        if !(sig == 0 && error.raw_os_error() == Some(libc::ESRCH)) {
            sys(E_WARNING, &message!("kill({pid}, {sig}) failed"));
        }
        call.set_bool(false);
        return;
    }
    call.set_bool(true);
}

fn alarm(call: &Call) {
    let parsed = call
        .arity(1, 2)
        .and_then(|()| Ok((call.long(1, 0)?, call.long(2, 0)?)));
    let Ok((usec, kind)) = parsed else {
        call.set_bool(false);
        return;
    };
    if !cli() {
        fatal(E_ERROR, &message!("cannot use Swoole\\Process::alarm here"));
        call.set_bool(false);
        return;
    }
    // `SwooleTG.timer != nullptr`.
    if swoole_rs_corebase::timer::swoole_timer_is_available() {
        fatal(
            E_WARNING,
            &message!("cannot use both 'timer' and 'alarm' at the same time"),
        );
        call.set_bool(false);
        return;
    }
    // Zero is a disarmed timer.
    let usec = usec.max(0);
    let interval = swoole_rs_corebase::sys::timeval(usec / 1_000_000, (usec % 1_000_000).c_cast());
    let timer = libc::itimerval {
        it_interval: interval,
        it_value: interval,
    };
    if swoole_rs_corebase::sys::setitimer(kind.c_cast::<c_int>(), &timer).is_err() {
        sys(E_WARNING, &message!("setitimer() failed"));
        call.set_bool(false);
        return;
    }
    call.set_bool(true);
}

fn start(call: &Call) {
    let Some(worker) = checked(this(call)) else {
        return;
    };
    let pid = view(worker).pid;
    if pid != 0 && swoole_rs_corebase::process::os::kill(pid, 0).is_ok() {
        fatal(E_WARNING, &message!("process has already been started"));
        call.set_bool(false);
        return;
    }
    match worker::fork(worker) {
        None => {
            sys(E_WARNING, &message!("fork() failed"));
            call.set_bool(false);
        }
        Some(pid) if pid > 0 => {
            // Upstream names Server as the scope; the property is public, so
            // the scope does not change which slot is written.
            call.update_property_long(Some(&PROCESS), c"pid", i64::from(pid));
            call.set_long(i64::from(pid));
        }
        Some(_) => {
            // The child returns here only when it could not start.
            if let Some(this) = call.this_value() {
                start_child(worker, this);
            }
            call.set_bool(false);
        }
    }
}

fn read(call: &Call) {
    let Ok(size) = call.arity(0, 1).and_then(|()| call.long(1, 8192)) else {
        call.set_bool(false);
        return;
    };
    if size <= 0 {
        fatal(E_WARNING, &message!("size must be greater than 0"));
        return call.set_bool(false);
    }
    let process = this(call);
    let Some(worker) = checked(process) else {
        return;
    };
    if view(worker).pipe.is_none() {
        fatal(E_WARNING, &message!("no pipe, cannot read from pipe"));
        call.set_bool(false);
        return;
    }
    // Zend's allocator, as upstream's `zend_string_alloc(size)`: a size past the memory
    // limit is PHP's fatal error.
    let mut buffer = swoole_rs_zend::string::ZBuf::with_capacity(size.c_cast::<usize>());
    let blocking = blocking(process);
    if buffer
        .fill(|spare| worker::pipe_read(worker, spare, blocking))
        .is_none()
    {
        return call.set_bool(false);
    }
    call.set_zstring(buffer.into_zstring());
}

/// The object's `blocking` flag.
fn blocking(process: Option<&Process>) -> bool {
    process.is_some_and(|process| process.blocking.get())
}

fn write(call: &Call) {
    let Ok(data) = call.arity(1, 1).and_then(|()| call.string(1, b"")) else {
        call.set_bool(false);
        return;
    };
    if data.is_empty() {
        fatal(E_WARNING, &message!("the data to send is empty"));
        call.set_bool(false);
        return;
    }
    let process = this(call);
    let Some(worker) = checked(process) else {
        return;
    };
    if view(worker).pipe.is_none() {
        fatal(E_WARNING, &message!("no pipe, cannot write into pipe"));
        call.set_bool(false);
        return;
    }
    let Some(written) = worker::pipe_write(worker, data, blocking(process)) else {
        sys(E_WARNING, &message!("write() failed"));
        call.set_bool(false);
        return;
    };
    call.set_long(written.c_cast::<i64>());
}

fn export_socket(call: &Call) {
    let Some(process) = this(call) else {
        return;
    };
    let pipe = process.worker.get().and_then(|worker| view(worker).pipe);
    let Some(pipe) = pipe else {
        fatal(E_WARNING, &message!("no pipe, cannot export stream"));
        call.set_bool(false);
        return;
    };
    if process.socket.get().is_none()
        && let Some(socket) = host::dup_socket(pipe, process.stream_pipe.get())
    {
        // Making it runs no PHP, so nothing set one meanwhile.
        _ = process.socket.set(socket);
    }
    match process.socket.get() {
        // The object keeps its reference; the return value takes a new one.
        Some(socket) => call.set_owned(socket.copy()),
        None => call.set_bool(false),
    }
}

fn push(call: &Call) {
    let Ok(data) = call.arity(1, 1).and_then(|()| call.string(1, b"")) else {
        call.set_bool(false);
        return;
    };
    if data.is_empty() {
        fatal(E_WARNING, &message!("the data to push is empty"));
        call.set_bool(false);
        return;
    }
    if data.len() >= SW_MSGMAX as usize {
        fatal(E_WARNING, &message!("the data to push is too big"));
        call.set_bool(false);
        return;
    }
    let Some(worker) = checked(this(call)) else {
        return;
    };
    // `QueueNode`: the type, then the payload.
    let mut node = (c_long::from(view(worker).id) + 1).to_ne_bytes().to_vec();
    node.extend_from_slice(data);
    let Some(pushed) = with_queue(worker, |queue| queue.push(&node)) else {
        fatal(E_WARNING, &message!("no msgqueue, cannot use push()"));
        call.set_bool(false);
        return;
    };
    call.set_bool(pushed);
}

fn pop(call: &Call) {
    let Ok(size) = call
        .arity(0, 1)
        .and_then(|()| call.long(1, i64::from(SW_MSGMAX)))
    else {
        call.set_bool(false);
        return;
    };
    let size = QueueRecord::receive_size(size);
    let Some(worker) = checked(this(call)) else {
        return;
    };
    let balance = i64::from(worker.msgqueue_mode()) == MSGQUEUE_BALANCE;
    let kind: c_long = if balance {
        0
    } else {
        c_long::from(view(worker).id) + 1
    };
    // `QueueNode`: the type, then room for `size` payload bytes.
    let mut node = kind.to_ne_bytes().to_vec();
    node.resize(node.len() + size, 0);
    let Some(received) = with_queue(worker, |queue| queue.pop(&mut node)) else {
        fatal(E_WARNING, &message!("no msgqueue, cannot use pop()"));
        call.set_bool(false);
        return;
    };
    let Some(length) = received else {
        call.set_bool(false);
        return;
    };
    let data = node.get(size_of::<c_long>()..).unwrap_or_default();
    call.set_bytes(data.get(..length).unwrap_or(data));
}

fn exec(call: &Call) {
    let parsed = call
        .arity(2, 2)
        .and_then(|()| Ok((call.path(1, b"")?, call.array_ref(2)?)));
    let Ok((file, args)) = parsed else {
        call.set_bool(false);
        return;
    };
    if file.is_empty() {
        fatal(E_WARNING, &message!("exec file name is empty"));
        call.set_bool(false);
        return;
    }
    let file = ZString::new(file);
    let mut strings = Vec::with_capacity(args.count() as usize);
    for (_, value) in args.entries() {
        let Some(string) = value.try_string() else {
            return;
        };
        if string.bytes().contains(&0) {
            swoole_rs_zend::value_error(c"Argument #2 ($args) must not contain any null bytes");
            return;
        }
        strings.push(string);
    }
    let path = file.c_str();
    let argv: Vec<_> = std::iter::once(Some(path.into()))
        .chain(strings.iter().map(|string| Some(string.c_str().into())))
        .chain(std::iter::once(None))
        .collect();
    // Only a failure returns.
    swoole_rs_corebase::sys::execv(path, &argv);
    sys(
        E_WARNING,
        &message!("execv({}) failed", String::from_utf8_lossy(file.bytes())),
    );
    call.set_bool(false);
}

fn daemon(call: &Call) {
    let parsed = call.arity(0, 3).and_then(|()| {
        Ok((
            call.bool(1, true)?,
            call.bool(2, true)?,
            call.value(3).map(|_| call.array_ref(3)).transpose()?,
        ))
    });
    let Ok((nochdir, noclose, pipes)) = parsed else {
        call.set_bool(false);
        return;
    };
    if let Some(pipes) = pipes {
        for ((_, value), fd) in pipes.entries().zip(0..=2) {
            if value.kind() != IS_NULL
                && let Some(from) = host::convert_to_fd(value)
            {
                worker::dup(from, fd);
            }
        }
    }
    call.set_bool(
        swoole_rs_corebase::swoole_daemon(c_int::from(nochdir), c_int::from(noclose)).is_ok(),
    );
}

fn exit(call: &Call) {
    let Ok(code) = call.arity(0, 1).and_then(|()| call.long(1, 0)) else {
        call.set_bool(false);
        return;
    };
    let Some(worker) = checked(this(call)) else {
        return;
    };
    if swoole_rs_corebase::process::os::getpid() != view(worker).pid {
        fatal(E_WARNING, &message!("not current process"));
        call.set_bool(false);
        return;
    }
    let code = if (0..=255).contains(&code) {
        code
    } else {
        fatal(
            E_WARNING,
            &message!("exit ret_code range is [>0 and <255] "),
        );
        1
    };
    // The event loop's teardown.
    if swoole_rs_corebase::reactor::event_api::swoole_event_is_available() {
        swoole_rs_corebase::reactor::swoole_event_free();
    }
    std::process::exit(c_int::try_from(code).unwrap_or_default())
}

fn close(call: &Call) {
    let Ok(which) = call.arity(0, 1).and_then(|()| call.long(1, 0)) else {
        call.set_bool(false);
        return;
    };
    let Some(worker) = checked(this(call)) else {
        return;
    };
    let view = view(worker);
    if view.pipe.is_none() {
        fatal(E_WARNING, &message!("no pipe, cannot close the pipe"));
        call.set_bool(false);
        return;
    }
    if !view.pipe_object {
        fatal(E_WARNING, &message!("cannot close the pipe"));
        call.set_bool(false);
        return;
    }
    if !this(call).is_some_and(|process| worker::pipe_close(&process.worker, worker, which)) {
        sys(E_WARNING, &message!("close() failed"));
        call.set_bool(false);
        return;
    }
    call.set_bool(true);
}

fn set(call: &Call) {
    let Ok(options) = process::parse_class_swoole_process_set(call) else {
        call.set_bool(false);
        return;
    };
    let process = this(call);
    // Nothing runs past the fatal error.
    if checked(process).is_none() {
        return;
    }
    if let Some(process) = process
        && let Some(value) = options.find(b"enable_coroutine")
        && value.kind() != IS_NULL
    {
        process.enable_coroutine.set(value.truthy());
    }
}

fn set_timeout(call: &Call) {
    let Ok(seconds) = call.arity(1, 1).and_then(|()| call.double(1, 0.0)) else {
        call.set_bool(false);
        return;
    };
    let Some(worker) = checked(this(call)) else {
        return;
    };
    if view(worker).pipe.is_none() {
        fatal(E_WARNING, &message!("no pipe, cannot setTimeout the pipe"));
        call.set_bool(false);
        return;
    }
    call.set_bool(worker::pipe_timeout(worker, seconds));
}

fn set_blocking(call: &Call) {
    let Ok(blocking) = call.arity(1, 1).and_then(|()| call.bool(1, false)) else {
        call.set_bool(false);
        return;
    };
    let Some(process) = this(call) else {
        return;
    };
    let Some(worker) = process
        .worker
        .get()
        .filter(|worker| view(*worker).pipe.is_some())
    else {
        fatal(E_WARNING, &message!("no pipe, cannot setBlocking the pipe"));
        call.set_bool(false);
        return;
    };
    process.blocking.set(blocking);
    call.set_bool(worker::pipe_blocking(worker, blocking));
}

/// `SW_CHECK_PRIORITY_WHO`: a null `$who` means this process for
/// `PRIO_PROCESS`; otherwise it is an error.
fn priority_who(call: &Call, which: i64, who: Option<i64>) -> Option<i64> {
    if let Some(who) = who {
        return Some(who);
    }
    if which == i64::from(libc::PRIO_PROCESS) {
        return Some(i64::from(view(checked(this(call))?).pid));
    }
    fatal(E_WARNING, &message!("$who parameter must not be null"));
    set_last_error(INVALID_PARAMS);
    call.set_bool(false);
    None
}

fn set_priority(call: &Call) {
    let parsed = call
        .arity(2, 3)
        .and_then(|()| Ok((call.long(1, 0)?, call.long(2, 0)?, call.long_or_null(3)?)));
    let Ok((which, priority, who)) = parsed else {
        call.set_bool(false);
        return;
    };
    let Some(who) = priority_who(call, which, who) else {
        return;
    };
    let who = who.c_cast::<libc::id_t>();
    if swoole_rs_corebase::sys::setpriority(
        which.c_cast::<c_int>(),
        who,
        priority.c_cast::<c_int>(),
    )
    .is_err()
    {
        set_last_error(errno());
        call.set_bool(false);
        return;
    }
    call.set_bool(true);
}

fn get_priority(call: &Call) {
    let parsed = call
        .arity(1, 2)
        .and_then(|()| Ok((call.long(1, 0)?, call.long_or_null(2)?)));
    let Ok((which, who)) = parsed else {
        call.set_bool(false);
        return;
    };
    let Some(who) = priority_who(call, which, who) else {
        return;
    };
    match swoole_rs_corebase::sys::getpriority(which.c_cast::<c_int>(), who.c_cast::<libc::id_t>())
    {
        Ok(priority) => call.set_long(i64::from(priority)),
        Err(error) => {
            set_last_error(error.raw_os_error().unwrap_or(0));
            call.set_bool(false);
        }
    }
}

handlers! {
    zim_swoole_process___construct => construct;
    zim_swoole_process___destruct => destruct;
    zim_swoole_process_wait => wait;
    zim_swoole_process_signal => signal;
    zim_swoole_process_alarm => alarm;
    zim_swoole_process_kill => kill;
    zim_swoole_process_daemon => daemon;
    zim_swoole_process_setPriority => set_priority;
    zim_swoole_process_getPriority => get_priority;
    zim_swoole_process_set => set;
    zim_swoole_process_setTimeout => set_timeout;
    zim_swoole_process_setBlocking => set_blocking;
    zim_swoole_process_useQueue => use_queue;
    zim_swoole_process_statQueue => stat_queue;
    zim_swoole_process_freeQueue => free_queue;
    zim_swoole_process_start => start;
    zim_swoole_process_write => write;
    zim_swoole_process_close => close;
    zim_swoole_process_read => read;
    zim_swoole_process_push => push;
    zim_swoole_process_pop => pop;
    zim_swoole_process_exit => exit;
    zim_swoole_process_exec => exec;
    zim_swoole_process_exportSocket => export_socket;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    // These drop a `WorkerSlot`, the part of a Process that owns its worker and
    // queue: the Process's own drop also releases its socket through PHP, which
    // unit-test binaries don't link.

    /// A Process's worker slot whose worker borrows `queue`, as one from
    /// `Pool::getProcess` does.
    fn borrowing(queue: &mut QueueRecord) -> WorkerSlot {
        let slot = WorkerSlot::default();
        assert!(slot.set(worker::new()), "a new slot takes a worker");
        worker(&slot).set_queue(ptr::from_mut(queue).cast());
        slot
    }

    /// The worker `slot` was given.
    fn worker(slot: &WorkerSlot) -> Worker<'_> {
        slot.get().expect("the slot has a worker")
    }

    #[test]
    fn a_borrowed_queue_outlives_the_process() {
        let mut queue = QueueRecord::new(libc::IPC_PRIVATE, true, 0);
        drop(borrowing(&mut queue));
        assert!(queue.stat().is_some(), "the owner's queue still exists");
    }

    #[test]
    fn free_queue_detaches_a_borrowed_queue() {
        let mut queue = QueueRecord::new(libc::IPC_PRIVATE, true, 0);
        let slot = borrowing(&mut queue);
        let worker = worker(&slot);
        assert!(slot.free_queue(), "detached");
        assert!(queue_of(worker).is_null(), "the worker no longer has it");
        assert!(!slot.free_queue(), "nothing left to free");
        drop(slot);
        assert!(queue.stat().is_some(), "the owner's queue still exists");
    }

    #[test]
    fn free_queue_destroys_an_owned_queue() {
        let slot = WorkerSlot::default();
        assert!(slot.set(worker::new()), "a new slot takes a worker");
        let worker = worker(&slot);
        let queue = QueueRecord::new(libc::IPC_PRIVATE, true, 0);
        let id = queue.id();
        slot.own_queue(queue);
        assert_eq!(
            with_queue(worker, QueueRecord::id),
            Some(id),
            "the worker points at it"
        );
        assert!(slot.free_queue(), "destroyed");
        assert!(queue_of(worker).is_null(), "and detached");
    }

    #[test]
    fn signal_constants_follow_upstream_order() {
        let names: Vec<_> = signal_constants().iter().map(|(name, _)| *name).collect();
        assert_eq!(names.first(), Some(&c"SIGHUP"), "starts with SIGHUP");
        assert_eq!(names.last(), Some(&c"PRIO_USER"), "ends with PRIO_USER");
        assert!(names.contains(&c"SIG_IGN"), "SIG_IGN is registered");
    }
}
