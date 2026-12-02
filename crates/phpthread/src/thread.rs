//! `Swoole\Thread`: the object, its OS thread and every method. The thread's
//! body (TSRM, request startup, running the script) is [`crate::run`].
use crate::{
    array::{Arguments, Array},
    host::{self, handlers},
    run,
};
use std::{
    cell::Cell,
    ffi::c_int,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicI32, Ordering},
    },
};
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::ossupport::CurrentThread;
use swoole_rs_phpstubs::thread;
use swoole_rs_zend::{
    Call, Class, Custom, CustomClass, E_WARNING, Message, Minit, OwnedArray, bailout, message,
    sys::{ZEND_ACC_FINAL, ZEND_ACC_PUBLIC, ZEND_ACC_READONLY},
};
use swoole_rs_zend::{method_table, sys as z};

static THREAD: CustomClass<PhpThread> = CustomClass::new();

/// `SW_ERROR_SYSTEM_CALL_FAIL`, `SW_ERROR_INVALID_PARAMS`.
const SYSTEM_CALL_FAIL: i64 = swoole_rs_error::ErrorCode::SW_ERROR_SYSTEM_CALL_FAIL as i64;
const INVALID_PARAMS: i64 = swoole_rs_error::ErrorCode::SW_ERROR_INVALID_PARAMS as i64;

/// What `swoole::Thread` tracks for one thread: written by the thread itself.
#[derive(Debug, Default)]
struct State {
    living: AtomicBool,
    exit_status: AtomicI32,
    result: std::sync::OnceLock<Box<[u8]>>,
}

/// Upstream's `PhpThread`.
#[derive(Default)]
struct PhpThread {
    /// The OS thread, as `std::thread` holds it.
    thread: swoole_rs_corebase::Thread,
    state: Arc<State>,
    constructed: Cell<bool>,
}

impl Custom for PhpThread {
    fn class() -> &'static CustomClass<Self> {
        &THREAD
    }
    fn new() -> Self {
        Self::default()
    }
}

impl Drop for PhpThread {
    /// The object's free: join the thread.
    fn drop(&mut self) {
        self.thread.join().unwrap_or_default();
    }
}

method_table! {
    static METHODS = [
        c"__construct" => zim_swoole_thread___construct, &thread::arginfo_class_Swoole_Thread___construct, z::ZEND_ACC_PUBLIC;
        c"isAlive" => zim_swoole_thread_isAlive, &thread::arginfo_class_Swoole_Thread_isAlive, z::ZEND_ACC_PUBLIC;
        c"join" => zim_swoole_thread_join, &thread::arginfo_class_Swoole_Thread_join, z::ZEND_ACC_PUBLIC;
        c"joinable" => zim_swoole_thread_joinable, &thread::arginfo_class_Swoole_Thread_joinable, z::ZEND_ACC_PUBLIC;
        c"getResult" => zim_swoole_thread_getResult, &thread::arginfo_class_Swoole_Thread_getResult, z::ZEND_ACC_PUBLIC;
        c"getExitStatus" => zim_swoole_thread_getExitStatus, &thread::arginfo_class_Swoole_Thread_getExitStatus, z::ZEND_ACC_PUBLIC;
        c"detach" => zim_swoole_thread_detach, &thread::arginfo_class_Swoole_Thread_detach, z::ZEND_ACC_PUBLIC;
        c"getArguments" => zim_swoole_thread_getArguments, &thread::arginfo_class_Swoole_Thread_getArguments, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"getId" => zim_swoole_thread_getId, &thread::arginfo_class_Swoole_Thread_getId, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"getInfo" => zim_swoole_thread_getInfo, &thread::arginfo_class_Swoole_Thread_getInfo, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"activeCount" => zim_swoole_thread_activeCount, &thread::arginfo_class_Swoole_Thread_activeCount, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"yield" => zim_swoole_thread_yield, &thread::arginfo_class_Swoole_Thread_yield, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"setName" => zim_swoole_thread_setName, &thread::arginfo_class_Swoole_Thread_setName, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        c"setAffinity" => thread_affinity::zim_swoole_thread_setAffinity, &thread::arginfo_class_Swoole_Thread_setAffinity, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        c"getAffinity" => thread_affinity::zim_swoole_thread_getAffinity, &thread::arginfo_class_Swoole_Thread_getAffinity, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"setPriority" => zim_swoole_thread_setPriority, &thread::arginfo_class_Swoole_Thread_setPriority, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"getPriority" => zim_swoole_thread_getPriority, &thread::arginfo_class_Swoole_Thread_getPriority, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"getNativeId" => zim_swoole_thread_getNativeId, &thread::arginfo_class_Swoole_Thread_getNativeId, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
    ];
}

/// `php_swoole_thread_minit`'s class registration, then `Swoole\Thread\Error`.
pub(crate) fn register(minit: &Minit) -> &'static Class {
    minit.register_object::<PhpThread>(c"Swoole\\Thread", METHODS.table(), ZEND_ACC_FINAL);
    minit.property_long(&THREAD, c"id", 0, ZEND_ACC_PUBLIC | ZEND_ACC_READONLY);
    // After Swoole\Thread, as upstream's order has it.
    crate::request::error_minit(minit);
    &THREAD
}

/// `__construct(string $entry, mixed ...$args)`.
fn construct(call: &Call) {
    let Ok(file) = call.arity(1, u32::MAX).and_then(|()| call.string(1, b"")) else {
        return;
    };
    // The instance methods run on our objects.
    let Some(thread) = call.custom::<PhpThread>() else {
        return;
    };
    if thread.constructed.get() {
        call.throw_constructed_twice();
        return;
    }
    if file.is_empty() {
        call.throw(
            swoole_rs_phpswoole::exception(),
            c"thread entry is empty",
            INVALID_PARAMS,
        );
        return;
    }
    let name = file
        .strip_prefix(b"\\")
        .unwrap_or(file)
        .to_ascii_lowercase();
    let internal = call
        .php()
        .internal_thread_entry(&swoole_rs_zend::ZString::new(&name));
    let argv = if call.num_args() > 1 {
        let argv = Arc::<Array>::default();
        for value in (2..=call.num_args()).filter_map(|n| call.value(n)) {
            if !argv.push(&value.dereferenced(), internal) {
                return;
            }
        }
        Some(Arguments(argv))
    } else {
        None
    };
    let (file, state, main_request) = (
        if internal { name } else { file.to_vec() },
        Arc::clone(&thread.state),
        crate::request::main_request(),
    );
    // Publish the running state before pthread_create can return to the parent.
    state.living.store(true, Ordering::Release);
    // Account for the child before pthread_create. The closure owns this reservation,
    // so a failed start drops it and a successful start transfers it to run_entry.
    let active = run::ActiveThread::reserve();
    let started = thread.thread.start(move |fresh| {
        let exit = |status| {
            state.exit_status.store(status, Ordering::Release);
            state.living.store(false, Ordering::Release);
        };
        run::run_entry(
            fresh,
            &file,
            internal,
            argv,
            Some(&state.result),
            active,
            || main_request,
            || {},
            exit,
        );
    });
    if let Err(errno) = started {
        thread.state.living.store(false, Ordering::Release);
        // `std::system_error::what()`: the OS message.
        let text = std::ffi::CString::new(host::strerror(errno)).unwrap_or_default();
        call.throw(swoole_rs_phpswoole::exception(), &text, SYSTEM_CALL_FAIL);
        return;
    }
    thread.constructed.set(true);
    if let Some(id) = thread.thread.id() {
        // `pthread_t` is an integer on glibc and macOS and a pointer on musl.
        #[expect(
            clippy::cast_possible_wrap,
            reason = "upstream's (zend_long) pthread_t"
        )]
        call.update_property_long(Some(&*THREAD), c"id", id as i64);
    }
}

/// An empty `sched_param`.
fn sched_param() -> libc::sched_param {
    swoole_rs_corebase::sys::zeroed()
}

/// `body` on `$this`, which the instance methods run on.
fn with_this(call: &Call, body: impl FnOnce(&PhpThread)) {
    if let Some(thread) = call.custom::<PhpThread>() {
        body(thread);
    }
}

fn is_alive(call: &Call) {
    with_this(call, |this| {
        call.set_bool(this.state.living.load(Ordering::Acquire));
    });
}

fn join(call: &Call) {
    with_this(call, |this| call.set_bool(this.thread.join().is_ok()));
}

fn joinable(call: &Call) {
    with_this(call, |this| call.set_bool(this.thread.joinable()));
}

fn detach(call: &Call) {
    with_this(call, |this| call.set_bool(this.thread.detach()));
}

fn get_exit_status(call: &Call) {
    with_this(call, |this| {
        call.set_long(i64::from(this.state.exit_status.load(Ordering::Acquire)));
    });
}

fn get_result(call: &Call) {
    if call.arity(0, 0).is_err() {
        return;
    }
    with_this(call, |this| {
        if !this.constructed.get() || this.state.living.load(Ordering::Acquire) {
            call.throw_error(c"Thread result is not available before the thread has exited");
        } else if let Some(bytes) = this.state.result.get() {
            call.set_owned(host::unserialize(bytes));
        }
    });
}

fn get_arguments(call: &Call) {
    run::arguments(call);
}

fn get_id(call: &Call) {
    let id = swoole_rs_corebase::ossupport::pthread_self();
    #[expect(
        clippy::cast_possible_wrap,
        reason = "upstream's (zend_long) pthread_t, a pointer on musl"
    )]
    call.set_long(id as i64);
}

fn get_info(call: &Call) {
    call.set_owned(run::info());
}

fn active_count(call: &Call) {
    let count = run::sw_active_thread_count();
    call.set_long(i64::try_from(count).unwrap_or(i64::MAX));
}

fn yield_now(_call: &Call) {
    std::thread::yield_now();
}

fn set_name(call: &Call) {
    let Ok(name) = call.arity(1, 1).and_then(|()| call.string(1, b"")) else {
        return;
    };
    // The name as C reads it: up to its first NUL.
    let name = name.split(|&byte| byte == 0).next().unwrap_or_default();
    let name = std::ffi::CString::new(name).unwrap_or_default();
    call.set_bool(swoole_rs_corebase::ossupport::thread_set_name(&name));
}

/// `php_swoole_error(E_WARNING, "%s", message)`.
fn warn(message: &Message) {
    bailout::defer(host::error(E_WARNING, message.as_cstr()));
}

#[cfg(any(target_os = "linux", target_os = "android"))]
/// `setAffinity`/`getAffinity` (`HAVE_CPU_AFFINITY`: Linux here).
pub mod thread_affinity {
    use super::{Call, message, warn};
    use swoole_rs_corebase::ossupport::CpuSet;
    use swoole_rs_phpprocess::{cpu_set_from_array, cpu_set_to_array};

    pub(super) fn set(call: &Call) {
        let Ok(array) = super::thread::parse_class_swoole_thread_setaffinity(call) else {
            return;
        };
        let Some(set) = cpu_set_from_array(array) else {
            call.set_bool(false);
            return;
        };
        if set.set_thread().is_err() {
            warn(&message!("pthread_setaffinity_np() failed"));
            call.set_bool(false);
            return;
        }
        call.set_bool(true);
    }

    pub(super) fn get(call: &Call) {
        let mut set = CpuSet::empty();
        if set.get_thread().is_err() {
            warn(&message!("pthread_getaffinity_np() failed"));
            call.set_bool(false);
            return;
        }
        call.set_owned(cpu_set_to_array(&set));
    }

    super::handlers! {
        zim_swoole_thread_setAffinity => set;
        zim_swoole_thread_getAffinity => get;
    }
}

fn set_priority(call: &Call) {
    let Ok((priority, policy)) = call
        .arity(1, 2)
        .and_then(|()| Ok((call.long(1, 0)?, call.long(2, -1)?)))
    else {
        return;
    };
    let mut param = sched_param();
    let mut sched_policy = policy.c_cast::<c_int>();
    let me = CurrentThread::get();
    if policy == -1 {
        _ = me.get_sched(&mut sched_policy, &mut param);
    }
    {
        param.sched_priority = priority.c_cast::<c_int>();
    }
    if me.set_sched(sched_policy, &param) {
        call.set_bool(true);
    } else {
        bailout::defer(host::sys_error(
            E_WARNING,
            c"pthread_setschedparam() failed",
        ));
        call.set_bool(false);
    }
}

fn get_priority(call: &Call) {
    let mut param = sched_param();
    let mut policy: c_int = 0;
    if !CurrentThread::get().get_sched(&mut policy, &mut param) {
        warn(&message!("pthread_getschedparam() failed"));
        call.set_bool(false);
        return;
    }
    let mut array = OwnedArray::default();
    array.insert_long(b"policy", i64::from(policy));
    array.insert_long(b"priority", i64::from(param.sched_priority));
    call.set_owned(array.into_owned());
}

fn get_native_id(call: &Call) {
    call.set_long(swoole_rs_corebase::ossupport::swr_v1_os_thread_native_id());
}

handlers! {
    zim_swoole_thread___construct => construct;
    zim_swoole_thread_isAlive => is_alive;
    zim_swoole_thread_join => join;
    zim_swoole_thread_joinable => joinable;
    zim_swoole_thread_getResult => get_result;
    zim_swoole_thread_getExitStatus => get_exit_status;
    zim_swoole_thread_detach => detach;
    zim_swoole_thread_getArguments => get_arguments;
    zim_swoole_thread_getId => get_id;
    zim_swoole_thread_getInfo => get_info;
    zim_swoole_thread_activeCount => active_count;
    zim_swoole_thread_yield => yield_now;
    zim_swoole_thread_setName => set_name;
    zim_swoole_thread_setPriority => set_priority;
    zim_swoole_thread_getPriority => get_priority;
    zim_swoole_thread_getNativeId => get_native_id;
}
