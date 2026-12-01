// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/core/base.cc and src/os/base.cc
// (Swoole contributors).
//! core/base.cc's init, thread, clean and fork sequences, and `SwooleTG`; os/base.cc's
//! `swoole_daemon`, which forks.
//! Runtime resources are initialized and cleaned through their owners in this crate.
use crate::buffer::string::{
    free_thread_buffer, init_thread_buffer, set_thread_buffer, thread_buffer,
};
use crate::constants::SW_STACK_BUFFER_SIZE;
use crate::log;
use crate::memory::members::pool;
use crate::{Switch, built_with};
use std::cell::Cell;
use std::ffi::{c_int, c_void};
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

/// `SW_FORK_EXEC`, `SW_FORK_DAEMON` and `SW_FORK_PRECHECK`.
const FORK_EXEC: c_int = crate::constants::ForkType::SW_FORK_EXEC as c_int;
const FORK_DAEMON: c_int = crate::constants::ForkType::SW_FORK_DAEMON as c_int;
const FORK_PRECHECK: c_int = crate::constants::ForkType::SW_FORK_PRECHECK as c_int;
/// `SW_ERROR_OPERATION_NOT_SUPPORT`.
const OPERATION_NOT_SUPPORT: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_OPERATION_NOT_SUPPORT as c_int;

/// `swoole::ThreadGlobal`, `SwooleTG`: each thread's, which only Rust reads. Its
/// `reactor` is the reactor's own ([`crate::reactor::thread_reactor`]) and its
/// `buffer_stack` the buffer's ([`crate::buffer::string::thread_buffer`]).
struct ThreadGlobal {
    id: Cell<u16>,
    kind: Cell<u8>,
    main_thread: Cell<bool>,
    timer: Cell<*mut c_void>,
    async_threads: Cell<*mut c_void>,
}

thread_local! {
    static THREAD: ThreadGlobal = const {
        ThreadGlobal {
            id: Cell::new(0),
            kind: Cell::new(0),
            main_thread: Cell::new(false),
            timer: Cell::new(ptr::null_mut()),
            async_threads: Cell::new(ptr::null_mut()),
        }
    };
}

/// `SwooleTG.timer`: this thread's timer, or null.
#[must_use]
pub fn thread_timer() -> *mut c_void {
    with(|thread| thread.timer.get())
}

/// Sets `SwooleTG.timer`.
pub fn set_thread_timer(timer: *mut c_void) {
    with(|thread| thread.timer.set(timer));
}

/// `field` over this thread's `SwooleTG`.
fn with<T>(field: impl FnOnce(&ThreadGlobal) -> T) -> T {
    THREAD.with(field)
}

/// `swoole_get_thread_type()`: `SwooleTG.type`.
#[must_use]
pub fn thread_kind() -> u8 {
    with(|thread| thread.kind.get())
}

/// `swoole_set_thread_type(kind)` then `swoole_set_thread_id(id)`.
pub fn set_thread(kind: u8, id: u16) {
    with(|thread| {
        thread.kind.set(kind);
        thread.id.set(id);
    });
}

/// `swoole_get_thread_id()`: `SwooleTG.id`.
#[must_use]
pub fn thread_id() -> u16 {
    with(|thread| thread.id.get())
}

/// `SwooleTG.async_threads`.
#[must_use]
pub fn thread_async_threads() -> *mut c_void {
    with(|thread| thread.async_threads.get())
}

/// Sets `SwooleTG.async_threads`.
pub fn set_thread_async_threads(threads: *mut c_void) {
    with(|thread| thread.async_threads.set(threads));
}

/// Initialize the runtime with the upstream variadic fatal handler.
pub fn init_with_default_fatal_handler() {
    unsafe extern "C" {
        fn swr_v1_ffi_fatal_error(code: core::ffi::c_int, format: *const core::ffi::c_char, ...);
    }
    swr_v1_core_swoole_init(Some(swr_v1_ffi_fatal_error));
}

/// `void swoole_init()`'s body, including its streams, logger, memory pool,
/// signalfd, bug report and main thread. Later calls are no-ops until cleanup.
/// The archive supplies the C variadic fatal handler; Rust callers may omit it.
pub fn swr_v1_core_swoole_init(fatal_error: Option<crate::FatalError>) {
    crate::log::init();
    register_upper_layer();
    if !crate::swr_v1_core_init() {
        return;
    }
    crate::config_state::reset();
    crate::swr_v1_core_name_resolver_clear();
    crate::config_state::init_allocator();
    swoole_rs_error::swoole_clear_last_error_msg();
    crate::swr_v1_core_set_stdout(Some(crate::Stream::stdout()));
    crate::set_fatal_error(fatal_error);
    crate::process::methods::logger_new();
    if built_with(Switch::Debug) {
        crate::utilities::swoole_set_log_level(0);
        crate::swr_v1_core_set_trace_flags(0x7fff_ffff);
    }
    pool::init();
    pool::init_task_id();
    if !built_with(Switch::Futex) {
        pool::wait_registry_init();
    }
    #[cfg(target_os = "linux")]
    if built_with(Switch::Signalfd) {
        crate::process::signalfd::swoole_signalfd_init();
        crate::swr_v1_core_set_enable_signalfd(true);
    }
    crate::bug_report_init();
    swoole_thread_init(true);
    crate::config_state::init();
}

/// Registers the reactor's upper-layer entries ([`crate::reactor::UpperLayer`]) once:
/// the write path over TLS, the reactor create and destroy hooks and whether this is
/// the main thread. `swoole_init`
/// calls it before any reactor exists; a test making a reactor without it calls it.
pub fn register_upper_layer() {
    use crate::tls::reactor_write as write;
    crate::reactor::set_upper_layer(crate::reactor::UpperLayer {
        write: write::reactor_write,
        writev: write::reactor_writev,
        close: write::reactor_close,
        writable: write::reactor_writable_callback,
        created: |reactor| crate::hook::call(crate::hook::Hook::ReactorCreate(reactor)),
        destroyed: |reactor| crate::hook::call(crate::hook::Hook::ReactorDestroy(reactor)),
        main_thread: swoole_is_main_thread,
        init_signals: crate::process::signal_upstream::init_reactor,
    });
}

/// `void swoole_thread_init(bool main_thread)`.
pub fn swoole_thread_init(main_thread: bool) {
    init_thread_buffer(SW_STACK_BUFFER_SIZE as usize);
    if !main_thread {
        crate::signal_block_all();
    }
    with(|thread| thread.main_thread.set(main_thread));
}

/// `void swoole_thread_clean(bool main_thread)`.
pub fn swoole_thread_clean(_main_thread: bool) {
    if with(|thread| !thread.timer.get().is_null()) {
        crate::timer::swoole_timer_free();
    }
    if !crate::reactor::thread_reactor().is_null() {
        crate::reactor::swoole_event_free();
    }
    free_thread_buffer();
}

/// `bool swoole_is_main_thread()`.
#[must_use]
pub fn swoole_is_main_thread() -> bool {
    with(|thread| thread.main_thread.get())
}

/// `void swoole_clean()`: the hooks, signals and this thread first, then the
/// logger and the memory pool, and `SwooleG` last.
pub fn swoole_clean() {
    crate::hook::clear();
    crate::process::signal_upstream::clear();
    swoole_thread_clean(true);
    crate::utilities::process_logger()
        .into_iter()
        .for_each(crate::utilities::Logger::close);
    crate::process::methods::logger_delete();
    pool::delete();
    crate::config_state::reset();
    crate::swr_v1_core_name_resolver_clear();
    crate::swr_v1_core_reset();
}

/// `pid_t swoole_fork(int flags)`: fork outside coroutines and async threads,
/// retrying each second while fork fails; the child drops the parent's timer,
/// pool, reactor and signals, then runs the after-fork hooks. -1 before
/// `swoole_init`.
///
/// Signals stay blocked from just before the fork until the child has dropped the
/// parent's handlers. Delivered earlier, a signal would run the parent's handler,
/// which takes it as the parent's or ignores it (the manager's ignores a SIGTERM
/// to another pid), and a worker the manager is stopping would never stop.
#[unsafe(export_name = "_Z11swoole_forki")]
#[must_use]
pub extern "C-unwind" fn swoole_fork(flags: c_int) -> libc::pid_t {
    if !crate::swr_v1_core_initialized() {
        return -1;
    }
    if flags & FORK_EXEC == 0 {
        let refuse = |message| {
            // SAFETY: the frames a native longjmp skips own nothing.
            unsafe { crate::fatal_error(OPERATION_NOT_SUPPORT, message) };
        };
        // `SwooleG.fatal_error` may return, so each check runs.
        if !crate::coroutine::current().is_null() {
            refuse(c"must be forked outside the coroutine");
        }
        if with(|thread| !thread.async_threads.get().is_null()) {
            refuse(c"can not fork after using async-threads");
        }
    }
    if flags & FORK_PRECHECK != 0 {
        return 0;
    }
    let previous = crate::signal_mask::block_for_fork();
    let pid = loop {
        // The child continues here.
        let pid = crate::sys::fork();
        if pid >= 0 {
            break pid;
        }
        log::sys_warning(c"swoole_fork", format_args!("fork() failed"));
        std::thread::sleep(std::time::Duration::from_secs(1));
    };
    if pid > 0 || flags & FORK_DAEMON != 0 {
        crate::signal_mask::restore_after_fork(previous, false);
        return pid;
    }
    if with(|thread| !thread.timer.get().is_null()) {
        crate::timer::swoole_timer_free();
    }
    if flags & FORK_EXEC == 0 {
        // The pool starts its own pages at its first use here (memory::global's `current`).
        crate::utilities::process_logger()
            .into_iter()
            .for_each(crate::utilities::Logger::reopen);
        if crate::reactor::event_api::swoole_event_is_available() {
            crate::reactor::swoole_event_free();
        }
    } else {
        crate::utilities::process_logger()
            .into_iter()
            .for_each(crate::utilities::Logger::close);
    }
    crate::process::signal_upstream::clear();
    crate::signal_mask::restore_after_fork(previous, true);
    crate::hook::call(crate::hook::Hook::AfterFork);
    0
}

// libc's own declarations, each a call over plain values that reads and writes no
// caller memory.
unsafe extern "C" {
    #[cfg(target_vendor = "apple")]
    safe fn setsid() -> libc::pid_t;
    /// Leaves the process at once, running no exit handler and no destructor.
    #[cfg(target_vendor = "apple")]
    safe fn _exit(status: c_int) -> !;
    /// Forks and leaves the parent, as `daemon(3)`.
    #[cfg(not(target_vendor = "apple"))]
    safe fn daemon(nochdir: c_int, noclose: c_int) -> c_int;
}

/// `swoole_daemon`'s Darwin steps before the fork: `chdir("/")` unless `nochdir`,
/// then stdin/stdout/stderr onto `/dev/null` unless `noclose`. Logs the failed step.
#[cfg(target_vendor = "apple")]
fn daemon_detach(nochdir: bool, noclose: bool) -> bool {
    use crate::sys;
    if !nochdir && sys::chdir(c"/").is_err() {
        log::sys_warning(c"swoole_daemon", format_args!("chdir() failed"));
        return false;
    }
    if noclose {
        return true;
    }
    let Ok(fd) = sys::open(c"/dev/null", libc::O_RDWR, 0) else {
        log::sys_warning(c"swoole_daemon", format_args!("open() failed"));
        return false;
    };
    // dup2 onto the standard descriptors, as upstream.
    let redirected = (0..3).all(|target| sys::dup2(fd, target).is_ok());
    if !redirected {
        log::sys_warning(c"swoole_daemon", format_args!("dup2() failed"));
    }
    _ = sys::close(fd);
    redirected
}

/// The operation that prevented the process from becoming a daemon.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DaemonError {
    /// Detaching from the working directory or standard streams failed.
    Detach,
    /// The fork precheck or fork failed.
    Fork,
    /// The child could not create a new session.
    #[cfg(target_vendor = "apple")]
    Session,
}

/// `int swoole_daemon(int nochdir, int noclose)`. Darwin's `daemon(3)` is
/// deprecated, so it detaches, forks and calls `setsid` itself.
#[cfg(target_vendor = "apple")]
/// # Errors
/// Returns the step that prevented daemonization.
pub fn swoole_daemon(nochdir: c_int, noclose: c_int) -> Result<(), DaemonError> {
    if !daemon_detach(nochdir != 0, noclose != 0) {
        return Err(DaemonError::Detach);
    }
    // Upstream's fork; it rejects a coroutine or async-thread caller itself.
    let pid = swoole_fork(FORK_DAEMON);
    if pid < 0 {
        log::sys_warning(c"swoole_daemon", format_args!("fork() failed"));
        return Err(DaemonError::Fork);
    }
    if pid > 0 {
        // The parent leaves without running exit handlers, as upstream.
        _exit(0);
    }
    if setsid() < 0 {
        log::sys_warning(c"swoole_daemon", format_args!("setsid() failed"));
        return Err(DaemonError::Session);
    }
    Ok(())
}

/// `int swoole_daemon(int nochdir, int noclose)`: `daemon(3)`, then the
/// after-fork hooks, since the pid changed (PHP 8.5 refreshes its memory
/// manager after a fork, and `daemon(3)` forks behind its back).
#[cfg(not(target_vendor = "apple"))]
/// # Errors
/// Returns the step that prevented daemonization.
pub fn swoole_daemon(nochdir: c_int, noclose: c_int) -> Result<(), DaemonError> {
    // Upstream's fork precheck; it forks nothing (-1 before `swoole_init`).
    if swoole_fork(FORK_PRECHECK) < 0 {
        return Err(DaemonError::Fork);
    }
    if daemon(nochdir, noclose) != 0 {
        return Err(DaemonError::Detach);
    }
    crate::hook::call(crate::hook::Hook::AfterFork);
    Ok(())
}

/// `swoole_fork_exec`: the child runs `child` and exits 0; the parent gets the
/// pid, and -1 when fork fails, as v6.3.0 returns (#5654 row 7.6). A child error
/// returns to its caller so a deferred native escape reaches its boundary.
/// # Errors
/// The child callback stopped with an error.
pub fn fork_exec<E>(child: impl FnOnce() -> Result<(), E>) -> Result<libc::pid_t, E> {
    match crate::sys::fork() {
        pid if pid < 0 => Ok(-1),
        0 => {
            child()?;
            // The child ends here, as upstream's exit(0).
            std::process::exit(0)
        }
        pid => Ok(pid),
    }
}

/// The `SwooleTG` members a thread-context coroutine's thread shares with the
/// thread that activated coroutines: the buffer stack, reactor, timer and async
/// threads.
pub struct SharedThread([AtomicPtr<c_void>; 4]);

/// This thread's [`SharedThread`].
#[must_use]
pub fn shared_thread() -> SharedThread {
    SharedThread(with(|thread| {
        [
            thread_buffer(),
            crate::reactor::thread_reactor(),
            thread.timer.get(),
            thread.async_threads.get(),
        ]
        .map(AtomicPtr::new)
    }))
}

/// Adopts `shared` in this new thread.
pub fn adopt_shared_thread(shared: &SharedThread) {
    let [buffer_stack, reactor, timer, async_threads] = shared
        .0
        .each_ref()
        .map(|member| member.load(Ordering::Relaxed));
    with(|thread| {
        thread.timer.set(timer);
        thread.async_threads.set(async_threads);
    });
    set_thread_buffer(buffer_stack);
    crate::reactor::set_thread_reactor(reactor);
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" fn ignore(_signo: c_int) {}

    #[test]
    #[cfg_attr(miri, ignore = "Miri cannot fork a process")]
    fn fork_exec_returns_child_error_before_success_exit() {
        let _children = crate::process::wait::tests::CHILDREN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match fork_exec(|| Err(())) {
            // The forked test child inherits the harness allocations and exit hooks.
            // Report its sentinel directly without running the parent's shutdown.
            Err(()) => unsafe { libc::_exit(17) },
            Ok(pid) if pid > 0 => {
                let mut status = 0;
                // SAFETY: a live status slot and this test's own child.
                assert_eq!(unsafe { libc::waitpid(pid, &raw mut status, 0) }, pid);
                assert!(libc::WIFEXITED(status));
                assert_eq!(libc::WEXITSTATUS(status), 17);
            }
            Ok(_) => panic!("fork failed"),
        }
    }

    /// A fork that fails reaches the caller as -1, so a manager's start fails.
    /// Run in its own process, whose `RLIMIT_NPROC` of 0 refuses the fork. Root
    /// ignores that limit, so a root run first becomes `nobody` in that process.
    #[test]
    #[cfg_attr(miri, ignore = "Miri cannot fork a process")]
    fn fork_exec_reports_a_failed_fork_as_minus_one() {
        if crate::utilities::isolated_process::run_in_child(
            "lifecycle::tests::fork_exec_reports_a_failed_fork_as_minus_one",
        ) {
            return;
        }
        // SAFETY: plain libc calls on this isolated process, which only this test runs in.
        unsafe {
            if libc::getuid() == 0 {
                assert_eq!(libc::setgid(65534), 0, "setgid nobody");
                assert_eq!(libc::setuid(65534), 0, "setuid nobody");
            }
        }
        let mut previous = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        assert_eq!(
            unsafe { libc::getrlimit(libc::RLIMIT_NPROC, &raw mut previous) },
            0
        );
        let none = libc::rlimit {
            rlim_cur: 0,
            rlim_max: previous.rlim_max,
        };
        // SAFETY: a live limit for this process alone.
        assert_eq!(
            unsafe { libc::setrlimit(libc::RLIMIT_NPROC, &raw const none) },
            0
        );
        let result = fork_exec(|| Ok::<(), ()>(()));
        // LeakSanitizer forks during process teardown; restore the limit before
        // asserting so it can check this isolated process even on a failure.
        assert_eq!(
            unsafe { libc::setrlimit(libc::RLIMIT_NPROC, &raw const previous) },
            0
        );
        assert_eq!(result, Ok(-1));
    }

    fn blocked(signo: c_int) -> bool {
        let mut now = unsafe { std::mem::zeroed() };
        unsafe { libc::pthread_sigmask(libc::SIG_BLOCK, ptr::null(), &raw mut now) };
        unsafe { libc::sigismember(&raw const now, signo) == 1 }
    }

    fn change(how: c_int, signo: c_int) {
        let mut set = unsafe { std::mem::zeroed() };
        unsafe { libc::sigaddset(&raw mut set, signo) };
        unsafe { libc::pthread_sigmask(how, &raw const set, ptr::null_mut()) };
    }

    fn reactor() {
        register_upper_layer();
        assert_eq!(crate::reactor::swoole_event_init(0), Ok(()));
        crate::reactor::event_api::on_destroy(|_| {
            std::thread::sleep(std::time::Duration::from_millis(200));
            change(libc::SIG_UNBLOCK, libc::SIGUSR1);
        });
    }

    fn wait(pid: libc::pid_t) -> c_int {
        assert!(pid > 0);
        let mut status = 0;
        assert_eq!(unsafe { libc::waitpid(pid, &raw mut status, 0) }, pid);
        status
    }

    /// A SIGTERM sent to a new child before it drops the parent's handlers reaches
    /// it once it has, instead of going to the parent's handler, which ignores it.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no signal")]
    fn fork_holds_signals_until_the_child_resets_handlers() {
        if crate::utilities::isolated_process::run_in_child(
            "lifecycle::tests::fork_holds_signals_until_the_child_resets_handlers",
        ) {
            return;
        }
        let _state = crate::process::signal_state_lock();
        assert!(crate::swr_v1_core_init());
        std::thread::spawn(|| {
            reactor();
            _ = crate::process::signal_upstream::set(
                libc::SIGTERM,
                crate::process::signal::Handler::new(ignore),
                true,
            );
            let pid = swoole_fork(0);
            if pid == 0 {
                unsafe { libc::_exit(0) };
            }
            assert_eq!(unsafe { libc::kill(pid, libc::SIGTERM) }, 0);
            let status = wait(pid);
            crate::process::signal_upstream::clear();
            crate::reactor::swoole_event_free();
            assert!(
                libc::WIFSIGNALED(status) && libc::WTERMSIG(status) == libc::SIGTERM,
                "the child outlived SIGTERM: status {status:#x}"
            );
            assert!(!blocked(libc::SIGTERM), "the parent's mask is back");
        })
        .join()
        .unwrap();
    }

    /// The child keeps what the parent blocked, less what its reset unblocked.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no sigaddset")]
    fn fork_child_keeps_the_mask_its_reset_leaves() {
        if crate::utilities::isolated_process::run_in_child(
            "lifecycle::tests::fork_child_keeps_the_mask_its_reset_leaves",
        ) {
            return;
        }
        let _state = crate::process::signal_state_lock();
        assert!(crate::swr_v1_core_init());
        std::thread::spawn(|| {
            reactor();
            change(libc::SIG_BLOCK, libc::SIGUSR1);
            change(libc::SIG_BLOCK, libc::SIGUSR2);
            let pid = swoole_fork(0);
            if pid == 0 {
                let wrong = i32::from(blocked(libc::SIGUSR1))
                    | (i32::from(!blocked(libc::SIGUSR2)) << 1)
                    | (i32::from(blocked(libc::SIGTERM)) << 2);
                unsafe { libc::_exit(wrong) };
            }
            let status = wait(pid);
            assert!(libc::WIFEXITED(status));
            assert_eq!(libc::WEXITSTATUS(status), 0, "the child's mask");
            assert!(
                blocked(libc::SIGUSR1) && blocked(libc::SIGUSR2),
                "the parent's"
            );
            assert!(!blocked(libc::SIGTERM));
            crate::reactor::swoole_event_free();
        })
        .join()
        .unwrap();
    }

    /// `record_views.py`'s `SwooleTG` checks: each thread has its own record, zero
    /// until set, and the main thread's survives another thread's writes.
    #[test]
    fn thread_records_are_per_thread() {
        swoole_thread_init(true);
        set_thread(3, 19);
        std::thread::spawn(|| {
            assert_eq!((thread_id(), thread_kind()), (0, 0));
            assert!(!swoole_is_main_thread());
            set_thread(0, 23);
            assert_eq!(thread_id(), 23);
        })
        .join()
        .unwrap();
        assert_eq!((thread_id(), thread_kind()), (19, 3));
        assert!(swoole_is_main_thread());
        swoole_thread_clean(true);
    }
}
