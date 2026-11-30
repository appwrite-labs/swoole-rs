//! What PHP coroutines ask of the rest of Swoole: the coroutine core's
//! scheduler and records (crates/corebase/src/coroutine), the module host, the runtime
//! hooks, the event loop and the server.
use crate::context::Ctx;
use std::{
    ffi::{CStr, c_int, c_long, c_void},
    ptr::NonNull,
};
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::coroutine::Resume;
use swoole_rs_corebase::timer::Deadline;
use swoole_rs_zend::{E_ERROR, Zvals, bailout};

/// `Co::stats()`'s native counts.
#[derive(Default)]
pub(crate) struct Stats {
    pub(crate) event_num: i64,
    pub(crate) signal_listener_num: i64,
    pub(crate) aio_activity: swoole_rs_corebase::ossupport::PoolActivity,
    pub(crate) aio_task_num: i64,
    pub(crate) aio_worker_num: i64,
    pub(crate) aio_idle_worker_num: i64,
    pub(crate) aio_pending_release_worker_num: i64,
    pub(crate) aio_queue_size: i64,
    pub(crate) c_stack_size: i64,
    pub(crate) coroutine_num: i64,
    pub(crate) coroutine_peak_num: i64,
    pub(crate) coroutine_last_cid: i64,
    pub(crate) iouring: bool,
    pub(crate) iouring_task_num: i64,
    pub(crate) iouring_sq_usage_percent: i64,
    pub(crate) iouring_waiting_task_num: i64,
}

/// A live coroutine's `swoole::Coroutine` record, which starts with its Rust state.
/// Only this module makes one, from the scheduler's own records: the running
/// coroutine, a registered id, or a live coroutine's origin (live too, since a close
/// unlinks it first). Holders keep one only while it lives: a context its own
/// coroutine until `on_close`, a waiter a parked coroutine until it resumes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Co(NonNull<swoole_rs_corebase::coroutine::context::Native>);

impl Co {
    /// The record at `native`, a registered coroutine's or null.
    fn of(native: *mut c_void) -> Option<Self> {
        NonNull::new(native.cast()).map(Self)
    }

    /// The record, borrowed for `f`, which neither switches nor writes it.
    fn read<R>(self, f: impl FnOnce(&swoole_rs_corebase::coroutine::context::Native) -> R) -> R {
        // SAFETY: a live coroutine's record (the handle's invariant); the borrow
        // ends with `f`.
        f(unsafe { self.0.as_ref() })
    }

    /// The record's address, as the coroutine core takes it.
    pub(crate) fn raw(self) -> *mut c_void {
        self.0.as_ptr().cast()
    }

    /// The coroutine that last ran this one, if it still lives.
    fn origin(self) -> Option<Self> {
        Self::of(self.read(|native| native.co.origin).cast())
    }

    /// Its context (`Coroutine::get_task()`), none before `open` sets it.
    fn task(self) -> Option<Ctx> {
        self.read(|native| native.co.task).map(Ctx::of_task)
    }
}

use swoole_rs_hooks::sleep::system_sleep;

unsafe extern "C" {
    /// A coroutine's body (`main_func`) inside `zend_first_try`: Zend calls the
    /// callable `enter(context)` returns (none: nothing), reports an uncaught
    /// exception as `E_ERROR`, then runs `defers(context)`; a bailout's exception
    /// is reported too. 1 if an exception or bailout ended it. Bailouts after
    /// it, outside a coroutine's first frame, end the process.
    #[expect(
        improper_ctypes,
        reason = "C takes the context as an opaque pointer and only hands it back"
    )]
    safe fn swr_zend_coroutine_run(
        enter: unsafe extern "C" fn(Ctx) -> Option<crate::context::Call>,
        defers: unsafe extern "C" fn(Ctx),
        context: Ctx,
    ) -> c_int;
}

/// The globals, server state and build switches [`flag`] reads.
pub(crate) const CLI: u32 = 1;
pub(crate) const SHORTNAME: u32 = 2;
pub(crate) const LIBRARY: u32 = 4;
pub(crate) const FIBER_MOCK: u32 = 8;
pub(crate) const PREEMPTIVE: u32 = 16;
pub(crate) const SHUTDOWN_FUNCTIONS: u32 = 32;
pub(crate) const SERVER_STARTED: u32 = 64;
pub(crate) const MAIN_THREAD: u32 = 128;
pub(crate) const FATAL: u32 = 256;
pub(crate) const CORO_TIME: u32 = 512;
pub(crate) const THREAD: u32 = 1024;

/// Swoole error codes (`include/swoole_error.h`).
pub(crate) const SW_ERROR_INVALID_PARAMS: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_INVALID_PARAMS as c_int;
pub(crate) const SW_ERROR_WRONG_OPERATION: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_WRONG_OPERATION as c_int;
pub(crate) const SW_ERROR_CO_NOT_EXISTS: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_CO_NOT_EXISTS as c_int;
pub(crate) const SW_ERROR_CO_CANCELED: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_CO_CANCELED as c_int;
const SW_ERROR_PHP_FATAL_ERROR: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_PHP_FATAL_ERROR as c_int;
const SW_ERROR_CO_OUT_OF_COROUTINE: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_CO_OUT_OF_COROUTINE as c_int;

/// Whether `bit` of the host's flags is set.
pub(crate) fn flag(bit: u32) -> bool {
    let g = swoole_rs_phpswoole::globals();
    match bit {
        CLI => g.cli.get(),
        SHORTNAME => g.use_shortname.get(),
        LIBRARY => g.enable_library.get(),
        FIBER_MOCK => g.enable_fiber_mock.get(),
        PREEMPTIVE => g.enable_preemptive_scheduler.get(),
        SHUTDOWN_FUNCTIONS => {
            g.req_status.get() == swoole_rs_phpswoole::ReqStatus::CallUserShutdownfuncBegin
        }
        // `exit`'s check, held by a share while it reads.
        SERVER_STARTED => swoole_rs_server::SharedServer::current()
            .is_some_and(|server| server.view().is_started()),
        FATAL => {
            swoole_rs_zend::last_fatal_error()
                || swoole_rs_corebase::reactor::event_api::swoole_event_bailed_out()
        }
        // `sw_is_main_thread()`.
        MAIN_THREAD => !cfg!(zts) || swoole_rs_zend::is_main_thread(),
        // Only SW_CORO_TIME builds give the scheduler a clock.
        CORO_TIME => swoole_rs_corebase::coroutine::counters().timed,
        THREAD => swoole_rs_phpswoole::built_with(swoole_rs_phpswoole::Switch::Thread),
        _ => false,
    }
}

pub(crate) use swoole_rs_corebase::log::set_last_error;

/// `php_swoole_fatal_error(level, "%s", message)`, with its bailout deferred
/// until the caller returns to a native boundary.
pub(crate) fn fatal_error(level: c_int, message: &CStr) {
    bailout::defer(try_fatal_error(level, message));
}

/// [`fatal_error`], returning its bailout.
pub(crate) fn try_fatal_error(level: c_int, message: &CStr) -> Result<(), bailout::Bailout> {
    set_last_error(SW_ERROR_PHP_FATAL_ERROR);
    swoole_rs_zend::report(level, message)
}

/// `php_swoole_error_ex(level, code, "%s", message)`. A bailout of the
/// error's handler is deferred for the caller's handler to raise.
pub(crate) fn error_ex(level: c_int, code: c_int, message: &CStr) {
    set_last_error(code);
    if swoole_rs_phpswoole::display_errors() || level == E_ERROR {
        bailout::defer(swoole_rs_zend::report(level, message));
    }
}

pub(crate) fn count() -> usize {
    swoole_rs_corebase::coroutine::coroutine_count()
}

/// `Coroutine::get_current()`: none outside a coroutine.
pub(crate) fn current() -> Option<Co> {
    Co::of(swoole_rs_corebase::coroutine::current_native())
}

/// `Coroutine::get_current_safe()`'s check: outside a coroutine it defers
/// the fatal error and returns None so its caller stops.
pub(crate) fn require_coroutine() -> Option<Co> {
    let co = current();
    if co.is_none() {
        bailout::defer(swoole_rs_phpswoole::swoole_fatal_error(
            SW_ERROR_CO_OUT_OF_COROUTINE,
            c"API must be called in the coroutine",
        ));
    }
    co
}

/// `System::sleep(seconds)` of the running coroutine: false once canceled, and
/// outside a coroutine, where upstream's raises a fatal error.
#[must_use]
pub fn sleep(seconds: f64) -> bool {
    in_coroutine() && system_sleep(seconds)
}

pub(crate) fn current_task() -> Option<Ctx> {
    current()?.task()
}

pub(crate) fn current_cid() -> c_long {
    current().map_or(-1, cid)
}

pub(crate) fn by_cid(cid: c_long) -> Option<Co> {
    Co::of(swoole_rs_corebase::coroutine::coroutine_get(cid))
}

pub(crate) fn task_by_cid(cid: c_long) -> Option<Ctx> {
    by_cid(cid)?.task()
}

/// The live coroutines' ids, newest first, up to `cids.len()`; how many.
pub(crate) fn list(cids: &mut [c_long]) -> usize {
    let mut before = c_long::MAX;
    for (n, slot) in cids.iter_mut().enumerate() {
        let Some((cid, _)) = swoole_rs_corebase::coroutine::coroutine_older(before) else {
            return n;
        };
        before = cid;
        *slot = cid;
    }
    cids.len()
}

/// `Co::stats()`.
pub(crate) fn stats(stats: &mut Stats) {
    if let Some(count) = swoole_rs_corebase::reactor::event_api::swoole_event_num() {
        stats.event_num = i64::try_from(count).unwrap_or(i64::MAX);
    }
    #[cfg(feature = "iouring")]
    iouring_stats(stats);
    if let Some((tasks, workers, queued)) = swoole_rs_corebase::offload::threads::stats() {
        let count = |n| i64::try_from(n).unwrap_or(i64::MAX);
        stats.aio_activity = swoole_rs_corebase::offload::threads::pool_activity();
        stats.aio_task_num = count(tasks);
        stats.aio_worker_num = count(workers);
        stats.aio_idle_worker_num = count(swoole_rs_corebase::offload::threads::idle_worker_num());
        stats.aio_pending_release_worker_num =
            count(swoole_rs_corebase::offload::threads::pending_release_worker_num());
        stats.aio_queue_size = count(queued);
    }
    // `corebase::reactor` counts this thread's listeners.
    stats.signal_listener_num =
        i64::from(swoole_rs_corebase::process::signal_upstream::swoole_signal_get_listener_num());
    let s = swoole_rs_corebase::coroutine::counters();
    stats.c_stack_size = i64::try_from(s.stack_size).unwrap_or(i64::MAX);
    stats.coroutine_num = i64::try_from(count()).unwrap_or(i64::MAX);
    stats.coroutine_peak_num = i64::try_from(s.peak_num).unwrap_or(i64::MAX);
    stats.coroutine_last_cid = s.last_cid;
}

/// The `io_uring` engine's counts, once the thread has one.
#[cfg(feature = "iouring")]
fn iouring_stats(stats: &mut Stats) {
    let Some((tasks, waiting, percent)) = swoole_rs_hooks::iouring::stats() else {
        return;
    };
    stats.iouring = true;
    stats.iouring_task_num = i64::from(tasks);
    let percent = percent.c_cast::<i64>();
    stats.iouring_sq_usage_percent = percent;
    stats.iouring_waiting_task_num = i64::try_from(waiting).unwrap_or(i64::MAX);
}

/// `swoole_test_kernel_coroutine`'s coroutine: sleeps `count` times.
pub(crate) fn kernel_coroutine(count: c_long, sleep: f64) {
    // swoole_test_kernel_coroutine starts the coroutine without returning its ID to PHP.
    let _cid = swoole_rs_corebase::coroutine::spawn(move || {
        for _ in 0..count {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "upstream ignores each sleep's result"
            )]
            let _ = super::sleep(sleep);
        }
    });
}

/// The context of `co`'s origin, none for the main context (or no coroutine).
pub(crate) fn origin_task(co: Option<Co>) -> Option<Ctx> {
    co?.origin()?.task()
}

/// `Coroutine::get_cid()`.
pub(crate) fn cid(co: Co) -> c_long {
    co.read(|native| native.co.cid)
}

pub(crate) fn origin_cid(co: Co) -> c_long {
    co.origin().map_or(-1, cid)
}

pub(crate) fn state_of(co: Co) -> swoole_rs_corebase::coroutine::State {
    co.read(|native| native.co.state)
}

/// `co`'s C stack and its size, null under thread contexts.
pub(crate) fn stack(co: Co) -> (*mut c_void, usize) {
    let (stack, size) = co.read(|native| native.ctx.stack());
    (stack.cast(), size)
}

/// Switch out of `co`, the running coroutine. What the caller's frames own is
/// leaked if nothing resumes it (a bailout abandons every suspended coroutine).
#[expect(
    clippy::disallowed_methods,
    reason = "local wakes end it, as upstream's: the interrupt's deferred resume on the next \
              tick, or the autoload this coroutine waits on finishing"
)]
pub(crate) fn yield_(co: Co) {
    _ = swoole_rs_corebase::coroutine::suspend(co.raw(), Deadline::never());
}

/// `Coroutine::yield_ex(timeout)` until `deadline`: false when it timed out or was canceled.
pub(crate) fn yield_ex(co: Co, deadline: Deadline) -> bool {
    swoole_rs_corebase::coroutine::yield_resumed(wait(co, deadline))
}

/// [`yield_ex`] without its last error: how the yield ended.
pub(crate) fn wait(co: Co, deadline: Deadline) -> Resume {
    swoole_rs_corebase::coroutine::yield_timed(co.raw(), deadline)
}

/// `Coroutine::count()` and `Coroutine::get_peak_num()`.
#[must_use]
pub fn counts() -> (usize, u64) {
    (count(), swoole_rs_corebase::coroutine::counters().peak_num)
}

/// Switch to `co`, which callers pass parked. A failed coroutine defers its
/// bailout to the native boundary after the suspended caller resumes.
pub(crate) fn resume(co: Co) {
    // SAFETY: callers own the park they end: a waiter they took off a queue it
    // parked itself on (channels, joins, autoloads), the canceler or the user
    // yield (`Co::yield`) of its own park, or the interrupt's own yield.
    unsafe { swoole_rs_corebase::coroutine::resume(cid(co)) };
}

/// A coroutine by id, the handle other crates hold. A coroutine's record is
/// freed when its function returns, which no holder controls, so each access
/// looks the id up: once the coroutine has ended, its handle reads `None` and
/// wakes nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Coroutine(c_long);

impl Coroutine {
    /// The running coroutine, `None` outside one.
    #[must_use]
    pub fn current() -> Option<Self> {
        current().map(|co| Self(cid(co)))
    }

    /// `Coroutine::get_cid()`.
    #[must_use]
    pub const fn cid(self) -> c_long {
        self.0
    }

    /// Its record, while it lives.
    fn live(self) -> Option<Co> {
        by_cid(self.0)
    }

    /// `co->is_suspending()`, `None` once it ended.
    #[must_use]
    pub fn is_suspending(self) -> Option<bool> {
        self.live()
            .map(|co| state_of(co) == swoole_rs_corebase::coroutine::State::Waiting)
    }
}

/// `co->yield()` of the running coroutine, until it is woken; nothing outside
/// one. As [`yield_`], what the caller's frames own is leaked if nothing wakes it.
pub fn suspend() {
    if let Some(co) = current() {
        yield_(co);
    }
}

/// `co->yield_ex(timeout)` of the running coroutine until `deadline`, as
/// [`suspend`]: false when it timed out or was canceled, or outside a coroutine.
#[must_use]
pub fn suspend_for(deadline: Deadline) -> bool {
    current().is_some_and(|co| yield_ex(co, deadline))
}

/// One wait that someone else ends: [`Waiter::wait`] (or [`Waiter::wait_for`])
/// suspends the running coroutine, published here while it waits, and
/// [`Waiter::wake`] resumes it, or [`Waiter::cancel`] cancels its wait.
#[derive(Default)]
pub struct Waiter(std::cell::Cell<Option<Coroutine>>);

impl Waiter {
    /// `co->yield()` while published, until [`Waiter::wake`] or `deadline`; unlike
    /// [`Waiter::wait_for`], `Coroutine::cancel` can't end it: false, with
    /// `SW_ERROR_CO_TIMEDOUT`, when it timed out, or outside a coroutine.
    #[must_use]
    pub fn wait(&self, deadline: Deadline) -> bool {
        let Some(co) = current() else { return false };
        self.0.set(Some(Coroutine(cid(co))));
        let code = swoole_rs_corebase::coroutine::suspend(co.raw(), deadline);
        self.0.set(None);
        swoole_rs_corebase::coroutine::yield_resumed(code)
    }

    /// [`suspend_for`] `deadline` while published: false when it timed out or
    /// was canceled, or outside a coroutine.
    #[must_use]
    pub fn wait_for(&self, deadline: Deadline) -> bool {
        self.0.set(Coroutine::current());
        let done = suspend_for(deadline);
        self.0.set(None);
        done
    }

    /// Resume the coroutine waiting here; nothing when none waits.
    ///
    /// # Errors
    /// The resumed coroutine bailed out. The trap protects the caller's
    /// main-stack frames; abandoned coroutine stacks remain allocated.
    pub fn wake(&self) -> Result<(), bailout::Bailout> {
        self.end(resume)
    }

    /// Cancel the wait of the coroutine waiting here, so it ends false;
    /// nothing when none waits.
    ///
    /// # Errors
    /// As [`Waiter::wake`].
    pub fn cancel(&self) -> Result<(), bailout::Bailout> {
        self.end(|co| {
            // The waiter requests cancellation; its caller only receives a bailout from the resumed coroutine.
            let _canceled = cancel(co);
        })
    }

    /// `end` of the coroutine waiting here, inside a trap.
    fn end(&self, end: fn(Co)) -> Result<(), bailout::Bailout> {
        swoole_rs_zend::contain_with(|| {
            // Published only while suspended in a wait here, which clears it as
            // soon as anything resumes it. The trap encloses only this closure
            // and the drop-free resume frames.
            if let Some(co) = self.0.get().and_then(Coroutine::live) {
                end(co);
            }
        })
    }
}

/// Running in a coroutine (`swoole_coroutine_is_in`).
#[must_use]
pub fn in_coroutine() -> bool {
    current().is_some()
}

pub(crate) fn cancel(co: Co) -> bool {
    swoole_rs_corebase::coroutine::cancel(cid(co))
}

/// `co->is_canceled()`.
pub(crate) fn is_canceled(co: Co) -> bool {
    co.read(|native| native.co.resume_code) == Resume::Canceled
}

/// `co->is_end()`: a context that ended is closed and freed before anything
/// else runs, so a live coroutine has ended only while it closes.
pub(crate) fn is_end(co: Co) -> bool {
    state_of(co) == swoole_rs_corebase::coroutine::State::End
}

/// `PHPCoroutine::create`'s `Coroutine::create(main_func, args)`.
pub(crate) fn create(args: crate::context::Args) -> c_long {
    swoole_rs_corebase::coroutine::spawn(move || main(&args))
}

/// `main_func`: the coroutine's function and defer tasks run inside
/// `zend_first_try`; a coroutine that ended in an exception or a bailout
/// bails the whole process out. Its frame owns nothing to drop.
fn main(args: &crate::context::Args) {
    if crate::context::run(args) {
        // SAFETY: the main context runs `bail_out`; this frame owns nothing.
        unsafe {
            swoole_rs_corebase::coroutine::swr_v1_coroutine_bail(
                Some(bail_out),
                std::ptr::null_mut(),
            );
        };
    }
}

/// The running coroutine's function, then its defer tasks, inside
/// `zend_first_try`: whether an exception or a bailout ended it.
pub(crate) fn run(ctx: Ctx) -> bool {
    swr_zend_coroutine_run(crate::context::enter, crate::context::run_defers, ctx) != 0
}

/// A failed coroutine has switched back to the main context. Stop its owner
/// and leave the escape for the surrounding native boundary.
extern "C" fn bail_out(_data: *mut c_void) {
    swoole_rs_corebase::reactor::event_api::swoole_event_bail_out();
    bailout::Bailout.defer();
}

/// The defer tasks of `ctx`, the running coroutine's context, last in first
/// out; an exception bails out to the trap.
#[inline(never)]
pub(crate) fn run_defers(ctx: Ctx) {
    while let Some((task, returned)) = crate::context::defer_next(ctx) {
        let (callee, mut args) = task.call_parts();
        if let Some(returned) = &returned {
            args = Zvals::one(returned);
        }
        // The call's own frame: the task keeps its arguments, which its release
        // drops, and its result goes to a temporary destroyed after the call.
        let temporary = swoole_rs_zend::Owned::default();
        let called = bailout::call(callee, args, None, &temporary);
        // The context still holds the return value, so no destructor runs here,
        // before anything below can bail out past this frame.
        drop(returned);
        let failed = !matches!(called, Ok(true));
        bailout::defer(called.map(drop));
        if bailout::pending() {
            #[expect(
                clippy::mem_forget,
                reason = "upstream never ran past a bailout to destroy it"
            )]
            std::mem::forget(temporary);
        } else {
            drop(temporary);
        }
        if bailout::pending() {
            return;
        }
        if failed {
            fatal_error(swoole_rs_zend::E_WARNING, c"defer callback handler error");
            if bailout::pending() {
                return;
            }
        }
        if swoole_rs_zend::host::unwind_exit_pending() {
            bailout::defer(task.release());
            return;
        }
        if !swoole_rs_zend::host::exception().is_null() {
            bailout::Bailout.defer();
            return;
        }
        if let Err(error) = task.release() {
            error.defer();
            return;
        }
    }
}

/// `php_swoole_check_reactor()`.
pub(crate) fn check_reactor() {
    swoole_rs_phpswoole::check_reactor();
}

/// Activation: the reactor's destroy callback, `Coroutine::activate` and the
/// switch callbacks.
pub(crate) fn attach(
    on_yield: extern "C" fn(swoole_rs_corebase::coroutine::CoroutineTask),
    on_resume: extern "C" fn(swoole_rs_corebase::coroutine::CoroutineTask),
) {
    // Upstream dereferences `sw_reactor()` here unchecked.
    if swoole_rs_corebase::reactor::event_api::current_prepared().is_none() {
        swoole_rs_corebase::fatal("no reactor for the coroutine host");
    }
    swoole_rs_corebase::reactor::event_api::on_destroy(deactivate_on_free);
    // The core's activation, on a running loop.
    swoole_rs_corebase::coroutine::activate();
    set_callbacks([Some(on_yield), Some(on_resume), None]);
}

pub(crate) fn detach() {
    set_callbacks([None; 3]);
}

fn set_callbacks(callbacks: [swoole_rs_corebase::coroutine::SwapCallback; 3]) {
    let slots = [
        swoole_rs_corebase::coroutine::ON_YIELD,
        swoole_rs_corebase::coroutine::ON_RESUME,
        swoole_rs_corebase::coroutine::ON_CLOSE,
    ];
    for (slot, callback) in slots.into_iter().zip(callbacks) {
        swoole_rs_corebase::coroutine::set_callback(slot, callback);
    }
}

/// The reactor's destroy callback.
fn deactivate_on_free(reactor: swoole_rs_corebase::reactor::Running<'_>) {
    bailout::defer(crate::runtime::deactivate(reactor.bailed_out()));
}

pub(crate) fn deactivate() {
    // The core is active.
    swoole_rs_corebase::coroutine::deactivate();
}

/// The runtime hooks (when `flags`) and the unsafe functions disabled.
pub(crate) fn hook(flags: u32) {
    if flags != 0 && swoole_rs_phpruntime::can_update_hooks() {
        // PHPCoroutine::activate proceeds to disable unsafe functions regardless of enable_hook’s result.
        let _hooked = swoole_rs_phpruntime::php_coroutine_enable_hook(flags);
    }
    swoole_rs_phpruntime::disable_unsafe_function();
}

pub(crate) fn unhook() {
    // PHPCoroutine::deactivate restores unsafe functions regardless of disable_hook’s result.
    let _unhooked = swoole_rs_phpruntime::php_coroutine_disable_hook();
    swoole_rs_phpruntime::enable_unsafe_function();
}

/// `\Swoole\Coroutine\deadlock_check()`, inside `zend_try`.
pub(crate) fn deadlock_check() -> Result<(), bailout::Bailout> {
    swoole_rs_zend::host::named_call(b"\\Swoole\\Coroutine\\deadlock_check", &[])
}

/// The `SW_GLOBAL_HOOK_ON_CORO_START` (`stop`: `_STOP`) hook of the coroutine whose
/// context is `ctx`, when set.
pub(crate) fn coro_hook(stop: bool, ctx: Ctx) -> Result<(), bailout::Bailout> {
    use swoole_rs_corebase::HookType;
    let kind = if stop {
        HookType::ON_CORO_STOP
    } else {
        HookType::ON_CORO_START
    };
    let hooks = swoole_rs_corebase::hook::callbacks(kind);
    if hooks.is_empty() {
        return Ok(());
    }
    run_hooks(hooks, ctx)
}

#[inline(never)]
fn run_hooks(hooks: &[swoole_rs_corebase::hook::HookFn], ctx: Ctx) -> Result<(), bailout::Bailout> {
    for hook in hooks {
        swoole_rs_zend::contain_with(|| {
            // SAFETY: the start and stop C hooks take a pointer to the current PHP coroutine Context,
            // which stays live for the callback.
            unsafe { hook(ctx.ptr().cast()) };
        })?;
    }
    Ok(())
}

pub(crate) use swoole_rs_corebase::{coroutine::steady_usec as now_us, timer::absolute_msec};

/// `swoole_event_defer` of `value`.
pub(crate) fn defer(value: impl swoole_rs_corebase::reactor::event_api::Deferred) {
    // Upstream dereferences `sw_reactor()` here unchecked.
    if swoole_rs_corebase::reactor::event_api::swoole_event_defer_value(value).is_err() {
        swoole_rs_corebase::fatal("no reactor to defer to");
    }
}

/// PHP 8.4+ `exit()`: the original handler over `call`, its bailout deferred
/// to the handler's end; false if there is none.
pub(crate) fn exit_original(call: &swoole_rs_zend::Call) -> bool {
    let Some(handler) = swoole_rs_phpruntime::original(b"exit") else {
        return false;
    };
    bailout::defer(call.forward(Some(handler)));
    true
}

/// `exit()` without the original handler: print `message`, then exit.
pub(crate) fn exit_fallback(message: Option<&[u8]>, status: c_long) {
    if let Some(message) = message
        && let Err(error) = crate::tracer::write(message)
    {
        error.defer();
        return;
    }
    // Swoole's exit, which does not return here.
    swoole_rs_phpswoole::exit_status(status.c_cast::<c_int>());
}

pub(crate) use swoole_rs_phpswoole::{event_wait, reactor_init};

/// `Coroutine::set_stack_size(php_swoole_parse_to_size(size))`.
pub(crate) fn set_stack_size(size: &swoole_rs_zend::Value) {
    let Some(size) = swoole_rs_phpswoole::php_swoole_parse_to_size(size) else {
        return;
    };
    let size = usize::try_from(size.cast_unsigned()).unwrap_or(usize::MAX);
    swoole_rs_corebase::coroutine::set_stack_size(size);
}

pub(crate) fn add_name_resolver(resolver: &swoole_rs_zend::Value) -> bool {
    swoole_rs_phpswoole::families().is_some_and(|families| (families.name_resolver_add)(resolver))
}

pub(crate) fn set_dns_cache_expire(expire: c_long) {
    swoole_rs_hooks::dns_cache::swr_v1_hook_dns_cache_expire(expire);
}

pub(crate) fn set_dns_cache_capacity(capacity: c_long) {
    let capacity = usize::try_from(capacity.cast_unsigned()).unwrap_or(usize::MAX);
    swoole_rs_hooks::dns_cache::swr_v1_hook_dns_cache_capacity(capacity);
}

/// Install (`set`) or clear this thread's reactor's user exit condition,
/// which calls `Co::set`'s `exit_condition`; nothing without a reactor.
pub(crate) fn set_exit_condition(set: bool) {
    if swoole_rs_corebase::reactor::thread_reactor().is_null() {
        return;
    }
    if set {
        swoole_rs_corebase::reactor::swr_v1_event_set_exit_condition(
            swoole_rs_corebase::reactor::ExitCondition::UserAfterDefault,
            crate::scheduler::reactor_can_exit,
        );
    } else {
        swoole_rs_corebase::reactor::swr_v1_event_remove_exit_condition(
            swoole_rs_corebase::reactor::ExitCondition::UserAfterDefault,
        );
    }
}
