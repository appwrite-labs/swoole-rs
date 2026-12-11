//! The module's lifecycle, in upstream's order: the rest of MINIT after the
//! constants and classes, and MSHUTDOWN, RINIT and RSHUTDOWN
//! (`swr_v1_phpswoole_mshutdown`, `_rinit`, `_rshutdown`). Each
//! family's hook is C (`php_swoole_private.h` declares them `extern "C"`) and
//! runs inside `zend_try`: a bailout stops the phase there, as it did
//! upstream, and is raised once this frame is the only Rust one left.
use crate::{Switch, families, optional};
use std::{
    cell::Cell,
    ffi::{CStr, c_int, c_long, c_void},
    mem::offset_of,
    ptr,
};
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::sys::Text;
use swoole_rs_corebase::{log::set_last_error, set_fatal_error, swr_v1_core_set_print_backtrace};
use swoole_rs_zend::{
    Call, Class, E_WARNING, Request, Shutdown,
    bailout::{self, Bailout},
    contain_with, report,
    sys::{HashTable, swr_zend_after_fork, swr_zend_fatal_error, zend_class_entry},
};

/// PHP's configured temporary directory, copied for storage on an extension object.
#[must_use]
pub fn temporary_directory() -> std::ffi::CString {
    swr_zend_temporary_directory().get().to_owned()
}

unsafe extern "C" {
    /// `php_get_temporary_directory()`: PHP's temporary directory, which it
    /// works out once and keeps until PHP shuts down.
    safe fn swr_zend_temporary_directory() -> Text<'static>;
    /// Whether the compiler is preloading: one flag of its globals is read.
    safe fn swr_zend_compiling_preload() -> c_int;
    /// `SIGG(check) = 0`: one flag of Zend's signal globals is cleared.
    safe fn swr_zend_signals_uncheck();
    /// `PHP_STREAM_FLAG_NO_CLOSE` on the stream of the constant `name`, when it
    /// names a file stream.
    safe fn swr_zend_stream_constant_no_close(name: Text<'_>);
    /// `body` inside `zend_try`: nonzero when it bailed out.
    #[link_name = "swr_zend_try_hook"]
    safe fn try_body(body: extern "C" fn()) -> c_int;
    /// `ZEND_INIT_MODULE_GLOBALS`: `ctor` runs on the NTS storage now, or on each
    /// thread's under ZTS; what the ini entries take comes back.
    fn swr_zend_module_globals_init(
        nts: *mut c_void,
        size: usize,
        ctor: extern "C" fn(&Globals),
    ) -> *mut c_void;
}

/// `zend_swoole_globals` (`php_swoole.h`'s layout, which Zend's ini handlers
/// write by offset). Each field is a cell: this thread reads and writes them
/// through shared references, and Zend through the offsets.
// `repr(C)`: Zend shares this storage through SWOOLE_G.
#[repr(C)]
pub struct Globals {
    pub(crate) display_errors: Cell<bool>,
    pub cli: Cell<bool>,
    pub use_shortname: Cell<bool>,
    pub enable_preemptive_scheduler: Cell<bool>,
    pub enable_library: Cell<bool>,
    pub enable_fiber_mock: Cell<bool>,
    blocking_detection: Cell<bool>,
    blocking_threshold: Cell<i64>,
    profile: Cell<bool>,
    leak_detection: Cell<bool>,
    socket_buffer_size: Cell<i64>,
    pub req_status: Cell<ReqStatus>,
    in_autoload: Cell<*mut HashTable>,
}

// Paired with the zend_swoole_globals assertions in native/phphelpers/host.c.
const _: () = assert!(
    size_of::<Globals>() == 48
        && align_of::<Globals>() == 8
        && offset_of!(Globals, display_errors) == 0
        && offset_of!(Globals, cli) == 1
        && offset_of!(Globals, use_shortname) == 2
        && offset_of!(Globals, enable_preemptive_scheduler) == 3
        && offset_of!(Globals, enable_library) == 4
        && offset_of!(Globals, enable_fiber_mock) == 5
        && offset_of!(Globals, blocking_detection) == 6
        && offset_of!(Globals, blocking_threshold) == 8
        && offset_of!(Globals, profile) == 16
        && offset_of!(Globals, leak_detection) == 17
        && offset_of!(Globals, socket_buffer_size) == 24
        && offset_of!(Globals, req_status) == 32
        && offset_of!(Globals, in_autoload) == 40,
    "Globals must match zend_swoole_globals (native/phphelpers/host.c)"
);

pub(crate) const INI_OFFSETS: [usize; 10] = [
    offset_of!(Globals, enable_library),
    offset_of!(Globals, enable_fiber_mock),
    offset_of!(Globals, enable_preemptive_scheduler),
    offset_of!(Globals, display_errors),
    offset_of!(Globals, use_shortname),
    offset_of!(Globals, socket_buffer_size),
    offset_of!(Globals, blocking_detection),
    offset_of!(Globals, blocking_threshold),
    offset_of!(Globals, profile),
    offset_of!(Globals, leak_detection),
];

/// `php_swoole_req_status`, which C reads as an `int` through `SWOOLE_G`.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReqStatus {
    RinitBegin = 0,
    RinitEnd = 1,
    CallUserShutdownfuncBegin = 2,
    RshutdownBegin = 3,
    RshutdownEnd = 4,
}
/// `SW_ERROR_PHP_FATAL_ERROR`.
pub(crate) const PHP_FATAL_ERROR: i32 = swoole_rs_error::ErrorCode::SW_ERROR_PHP_FATAL_ERROR as i32;
/// `SUCCESS`.
const SUCCESS: c_int = 0;

/// `swoole_globals`: the module globals outside ZTS, which C++ reads by name;
/// under ZTS each thread's are TSRM's.
#[unsafe(no_mangle)]
static mut swoole_globals: Globals = Globals {
    display_errors: Cell::new(false),
    cli: Cell::new(false),
    use_shortname: Cell::new(false),
    enable_preemptive_scheduler: Cell::new(false),
    enable_library: Cell::new(false),
    enable_fiber_mock: Cell::new(false),
    blocking_detection: Cell::new(false),
    blocking_threshold: Cell::new(0),
    profile: Cell::new(false),
    leak_detection: Cell::new(false),
    socket_buffer_size: Cell::new(0),
    req_status: Cell::new(ReqStatus::RinitBegin),
    in_autoload: Cell::new(std::ptr::null_mut()),
};

/// This thread's module globals, live from MINIT for the thread's life
/// (`Globals` is not `Sync`, so the reference stays on this thread).
#[must_use]
pub fn globals() -> &'static Globals {
    swr_phpswoole_globals()
}

/// `ZEND_INIT_MODULE_GLOBALS(swoole, init_globals, nullptr)`: what the ini
/// entries take, the TSRM id under ZTS or else the storage.
pub(crate) fn globals_init() -> *mut c_void {
    // SAFETY: MINIT registers zend_swoole_globals once, before PHP threads read the globals.
    // Globals has the C layout expected by init_globals.
    unsafe {
        swr_zend_module_globals_init(
            (&raw mut swoole_globals).cast(),
            size_of::<Globals>(),
            init_globals,
        )
    }
}

/// `SWOOLE_G(display_errors)`.
#[must_use]
pub fn display_errors() -> bool {
    globals().display_errors.get()
}

/// `SWOOLE_G(enable_library)`.
#[must_use]
pub fn enable_library() -> bool {
    globals().enable_library.get()
}

/// A family's MINIT step, which runs inside `zend_try`; the phase raises the bailout it returns.
pub type Minit = fn(&swoole_rs_zend::Minit) -> Result<(), Bailout>;
/// Any other phase hook, likewise: Zend may run each at its phase, inside
/// `zend_try`.
pub type Hook = extern "C" fn();
/// An HTTP MINIT step, called once at MINIT with what it reads of Swoole's.
pub type HttpMinit = fn(&MinitArgs<'_>);

/// What the HTTP MINIT steps read of Swoole's own: the module's MINIT,
/// `swoole.use_shortname`, the codecs (1 zlib, 2 brotli, 4 zstd) and
/// the build's zlib and thread switches.
pub struct MinitArgs<'a> {
    pub minit: &'a swoole_rs_zend::Minit,
    pub shortname: bool,
    pub codecs: u32,
    pub thread: bool,
}

/// Which of a socket's settings [`Families::socket_settings`] applies.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SocketSettings {
    /// Every setting (`php_swoole_socket_set`).
    All,
    /// The protocol ones (`php_swoole_socket_set_protocol`).
    Protocol,
    /// The SSL ones (`php_swoole_socket_set_ssl`).
    Ssl,
}

/// The hooks of the crates above this one in the dependency graph
/// (crates/phpcoroutines, phpthread, phpserver and phpclients), which it runs where
/// upstream's phases did, and which crates/phpruntime and phpprocess, between
/// them, read too. crates/ffi, which links them all, registers them with
/// [`crate::module_entry`] when Zend asks for the module entry, before any phase.
pub struct Families {
    /// Core startup, registered before Zend runs MINIT.
    pub core_startup: fn(),
    /// `php_swoole_coroutine_minit`, `_system_minit` and `_scheduler_minit`.
    pub coroutine_minit: [Minit; 3],
    /// `php_swoole_server_minit`.
    pub server_minit: fn(&swoole_rs_zend::Minit),
    /// crates/phplocks' MINITs: `php_swoole_atomic_minit`, `_lock_minit` and
    /// `_coroutine_lock_minit`, then (`SW_THREAD`) the thread atomics' and lock's.
    pub locks_minit: [Minit; 4],
    /// `php_swoole_event_minit`.
    pub event_minit: Minit,
    /// crates/phpcollections' MINITs: `php_swoole_table_minit`, then
    /// `php_swoole_channel_coro_minit`.
    pub collections_minit: [Minit; 2],
    /// `php_swoole_timer_minit` and `php_swoole_timer_rshutdown`.
    pub timer_minit: Minit,
    pub timer_rshutdown: Hook,
    /// `php_swoole_redis_server_minit` and `php_swoole_redis_server_rshutdown`.
    pub redis_minit: Minit,
    pub redis_rshutdown: Hook,
    /// `php_swoole_tracer_minit(threshold, blocking, profile, leaks)`, at MINIT, once.
    pub tracer_minit: fn(&swoole_rs_zend::Minit, i64, bool, bool, bool),
    /// `Swoole\Thread`'s MINIT, then (after the thread locks') its barrier's,
    /// queue's, map's and list's, each at MINIT before any PHP thread starts.
    pub thread_minit: fn(&swoole_rs_zend::Minit),
    pub thread_classes_minit: [fn(&swoole_rs_zend::Minit); 4],
    /// RINIT's coroutine, thread and tracer steps.
    pub coroutine_rinit: Hook,
    pub thread_rinit: fn(Request<'_>),
    pub tracer_rinit: Hook,
    /// RSHUTDOWN's server, coroutine and scheduler, thread and tracer steps.
    pub server_rshutdown: Hook,
    /// MSHUTDOWN's server step: the servers this process kept past their objects.
    pub server_mshutdown: Hook,
    pub coroutine_rshutdown: [Hook; 2],
    pub thread_rshutdown: Hook,
    pub tracer_rshutdown: Hook,
    /// `sw_php_print_backtrace(cid)`, on the PHP thread.
    /// # Errors
    /// Its output bailed out.
    pub print_backtrace: fn(swoole_rs_zend::Php<'_>, c_long) -> Result<(), Bailout>,
    /// `PHPCoroutine::get_hook_flags()` and `set_hook_flags(flags)` (which
    /// records them in the coroutine options too), for `Swoole\Runtime`.
    pub hook_flags: fn() -> u32,
    pub set_hook_flags: fn(u32),
    /// `sw_active_thread_count()`: the PHP threads running.
    pub active_threads: fn() -> usize,
    /// `swoole_server_ce`, for `Swoole\Process` (crates/phpprocess).
    pub server_class: fn() -> *mut zend_class_entry,
    /// crates/phpclients' MINITs, in order: `php_swoole_socket_coro_minit`,
    /// `_client_minit`, `_client_async_minit`, `_client_coro_minit` and
    /// `_http_client_coro_minit`.
    pub client_minit: [Minit; 5],
    /// `php_swoole_name_resolver_minit`.
    pub name_resolver_minit: Minit,
    /// The settings `which` names applied to a coroutine socket, for
    /// crates/phpruntime: whether they all applied.
    /// # Errors
    /// A setting's warning bailed out; the bailout stays pending for the caller.
    pub socket_settings: fn(
        swoole_rs_hooks::co_socket::Co,
        &swoole_rs_zend::Value,
        SocketSettings,
    ) -> Result<bool, Bailout>,

    /// `php_swoole_name_resolver_add(resolver)` and
    /// `swoole_name_resolver_php_remove(resolver)`, for crates/phpcoroutines.
    pub name_resolver_add: fn(&swoole_rs_zend::Value) -> bool,
    pub name_resolver_remove: fn(Option<&swoole_rs_zend::Value>) -> Option<swoole_rs_zend::Owned>,
    /// `swoole_socket_coro_ce` and `swoole_client_ce`, for `Swoole\Event`
    /// (crates/phpevents).
    pub socket_class: fn() -> &'static Class,
    pub client_class: fn() -> &'static Class,
    /// crates/phphttp's and phphttp2's.
    pub http: Http,
    /// crates/phpprocess's and phpruntime's, which depend on this crate.
    pub process: ProcessSteps,
    pub runtime: RuntimeSteps,
    /// crates/phpevents', which crates/phpcoroutines, phpprocess and phpruntime
    /// read through this crate's [`crate::reactor_init`] and the rest.
    pub events: EventSteps,
}

/// crates/phpevents' event loop steps. Each raises a bailout it contained once its
/// effect is complete, so it is its caller's last step.
pub struct EventSteps {
    /// `php_swoole_reactor_init()`: whether the event loop is ready.
    pub reactor_init: fn() -> bool,
    /// `php_swoole_convert_to_fd(value)`: an fd, or -1 after a warning.
    pub convert_to_fd: fn(Option<&swoole_rs_zend::Value>) -> i32,
    /// `Swoole\Event::wait()`'s native lifecycle effect.
    pub wait: fn(),
}

/// crates/phpprocess's phase steps: `php_swoole_process_minit`, `_pool_minit` and
/// `_rshutdown`.
pub struct ProcessSteps {
    pub minit: fn(&swoole_rs_zend::Minit),
    pub pool_minit: fn(&swoole_rs_zend::Minit),
    pub rshutdown: Hook,
}

/// crates/phpruntime's module startup and shutdown and request shutdown.
pub struct RuntimeSteps {
    pub minit: fn(&swoole_rs_zend::Minit),
    pub mshutdown: Hook,
    pub rshutdown: Hook,
    /// Release callable owners while the request is live if an earlier shutdown hook bailed out.
    pub finish_callables: fn(),
}

/// crates/phphttp's and phphttp2's phase steps, and the server events and
/// classes crates/phpserver reads.
pub struct Http {
    /// The MINIT steps, in order: `Swoole\Http\Request`, `Response`,
    /// `Cookie`, `Server` (after `Swoole\Server`), `Coroutine\Http\Server` and
    /// `WebSocket\Server` (with `Frame` and `CloseFrame`), then crates/phphttp2's
    /// `Coroutine\Http2\Client` (with `Http2\Request` and `Response`), which
    /// runs with the clients.
    pub minit: [HttpMinit; 7],
    /// The base server asks the linked HTTP family to install its receive callback.
    /// After configuring all ports, it can also install the address-cache close callback.
    pub install_callbacks: fn(&swoole_rs_zend::Value, bool),
    pub server_rinit: Hook,
    pub server_rshutdown: Hook,
    pub response_rshutdown: Hook,
    /// `php_swoole_http2_server_onClose`: the session of a closed connection goes.
    pub http2_on_close: fn(i64),
    /// Release HTTP/1 worker state after a late CLOSE.
    pub cleanup_connection: fn(i64),
    /// `Swoole\Http\Server` and `Swoole\WebSocket\Server`, registered at MINIT.
    pub server_class: fn() -> &'static swoole_rs_zend::Class,
    pub websocket_class: fn() -> &'static swoole_rs_zend::Class,
}

// Phase bodies, private so only the phase lists below hold them: each runs at
// its phase, inside `zend_try`.
unsafe extern "C" {
    /// `native/hooks/plain_wrapper.c`'s RINIT: the plain wrapper's
    /// and stdio's original operations, saved.
    safe fn php_swoole_runtime_rinit();
    /// MSHUTDOWN's leak check: `LeakSanitizer`'s recoverable check, when it is
    /// loaded, in the process that loaded the module.
    safe fn swr_zend_leak_check();
}

/// A `zend_try` shim's result.
fn flag(bailed: c_int) -> Result<(), Bailout> {
    if bailed == 0 { Ok(()) } else { Err(Bailout) }
}

/// One step of a phase: a family's MINIT hook, a MINIT or MSHUTDOWN step that
/// takes the phase's token, or any other hook.
#[derive(Clone, Copy)]
pub(crate) enum Step {
    Minit(Minit),
    Typed(fn(&swoole_rs_zend::Minit)),
    #[cfg_attr(
        not(any(
            feature = "pgsql",
            feature = "oci",
            feature = "sqlite",
            feature = "firebird",
            feature = "ssh2"
        )),
        expect(
            dead_code,
            reason = "only the bundled PDO drivers and ssh2 have MSHUTDOWN steps that take the token"
        )
    )]
    Shutdown(fn(&swoole_rs_zend::Mshutdown)),
    Request(fn(Request<'_>)),
    Hook(Hook),
}

/// The phase [`run`] runs steps in, with its token.
#[derive(Clone, Copy)]
enum Phase<'a> {
    Minit(&'a swoole_rs_zend::Minit),
    Mshutdown(&'a swoole_rs_zend::Mshutdown),
    Request(Request<'a>),
}

/// Run `steps` in order, each inside `zend_try`, stopping at a bailout. It
/// takes the list, which drops before the caller raises the result. A step
/// that takes a token runs only in the phase that has it.
fn run(steps: Vec<Step>, phase: Phase<'_>) -> Result<(), Bailout> {
    for step in steps {
        match (step, phase) {
            // A family's MINIT step, whose returned bailout is raised inside
            // the trap.
            (Step::Minit(step), Phase::Minit(minit)) => {
                contain_with(|| bailout::defer(step(minit)))
            }
            (Step::Typed(step), Phase::Minit(minit)) => contain_with(|| step(minit)),
            (Step::Shutdown(step), Phase::Mshutdown(mshutdown)) => contain_with(|| step(mshutdown)),
            (Step::Request(step), Phase::Request(request)) => contain_with(|| step(request)),
            // The shim's setjmp sits between this frame and the hook.
            (Step::Hook(hook), _) => flag(try_body(hook)).and_then(|()| bailout::outcome(())),
            (Step::Minit(_) | Step::Typed(_) | Step::Shutdown(_) | Step::Request(_), _) => Ok(()),
        }?;
    }
    Ok(())
}

/// MINIT after the constants and classes: Swoole's core, then each family
/// "sorted by dependency", then the hooks Swoole's core calls back. A bailout
/// is deferred for `swr_v1_phpswoole_minit` to raise.
pub(crate) fn startup(minit: &swoole_rs_zend::Minit) {
    use Step::{Hook as H, Minit as M, Typed as T};
    let Some(families) = families() else {
        return;
    };
    let mut steps = vec![
        H(core_startup),
        M(families.event_minit),
        // base
        M(families.locks_minit[0]),
        M(families.locks_minit[1]),
        T(families.process.minit),
        T(families.process.pool_minit),
        M(families.collections_minit[0]),
        M(families.timer_minit),
    ];
    // coroutine
    steps.extend(families.coroutine_minit.map(M));
    steps.extend([
        M(families.locks_minit[2]),
        M(families.collections_minit[1]),
        T(families.runtime.minit),
    ]);
    // client
    steps.extend(families.client_minit.map(M));
    steps.extend([T(http_minit::<6>)]);
    // The bundled C client, ssh2.
    steps.extend(optional::client_minit());
    steps.extend([
        // server
        T(server_minit),
        T(http_minit::<0>),
        T(http_minit::<1>),
        T(http_minit::<2>),
        T(crate::sendfile::register),
        T(http_minit::<3>),
        M(families.redis_minit),
        T(http_minit::<5>),
        T(http_minit::<4>),
        M(families.name_resolver_minit),
    ]);
    steps.extend(optional::minit());
    steps.extend([T(tracer_minit), H(php_hooks), T(ready)]);
    bailout::defer(run(steps, Phase::Minit(minit)));
}

/// `php_swoole_tracer_minit`: blocking detection and the profiler need the
/// fiber mock.
fn tracer_minit(minit: &swoole_rs_zend::Minit) {
    let g = globals();
    let (blocking, profile) = (g.blocking_detection.get(), g.profile.get());
    let (threshold, leaks) = (g.blocking_threshold.get(), g.leak_detection.get());
    if let Some(families) = families() {
        (families.tracer_minit)(minit, threshold, blocking, profile, leaks);
    }
    if blocking || profile {
        g.enable_fiber_mock.set(true);
    }
}

/// `php_swoole_server_minit`.
fn server_minit(minit: &swoole_rs_zend::Minit) {
    if let Some(families) = families() {
        (families.server_minit)(minit);
    }
}

/// [`Http::minit`]'s step `N`.
fn http_minit<const N: usize>(minit: &swoole_rs_zend::Minit) {
    let Some(&step) = families().and_then(|families| families.http.minit.get(N)) else {
        return;
    };
    let flags = crate::FLAGS.load(std::sync::atomic::Ordering::Relaxed);
    let args = MinitArgs {
        minit,
        shortname: globals().use_shortname.get(),
        codecs: codecs(),
        thread: flags & crate::constants::THREAD != 0,
    };
    step(&args);
}

/// The codecs the build has: 1 zlib, 2 brotli, 4 zstd.
#[must_use]
pub fn codecs() -> u32 {
    [Switch::Zlib, Switch::Brotli, Switch::Zstd]
        .iter()
        .enumerate()
        .filter(|(_, capability)| crate::built_with(**capability))
        .fold(0, |features, (bit, _)| features | (1 << bit))
}

/// MINIT's end: Swoole's fatal errors become `Swoole\Error`s and its
/// backtraces PHP's (`SwooleG.fatal_error` and `SwooleG.print_backtrace`).
extern "C" fn php_hooks() {
    set_fatal_error(Some(swr_zend_fatal_error));
    swr_v1_core_set_print_backtrace(Some(print_stack_trace));
}

/// PHP's stack trace, for `SwooleG.print_backtrace`. The core calls it from
/// deep in its own frames, so an output handler's bailout waits for `finish`.
extern "C" fn print_stack_trace() {
    unsafe extern "C" {
        /// PHP's backtrace, fetched, printed and freed. Only this hook calls
        /// it, which MINIT's end installs, so the engine has started. Its
        /// `ZEND_WRITE` runs output handlers, PHP code that may bail out.
        safe fn swr_zend_print_stack_trace();
    }
    bailout::defer(contain_with(|| swr_zend_print_stack_trace()));
}

// Native PHP helpers and Zend shims.
unsafe extern "C" {
    /// native/phphelpers/host.c.
    safe fn swr_phpswoole_pcre_jit_off();
    /// `SWOOLE_G`'s storage (native/phphelpers/host.c): this thread's
    /// globals, which Zend allocated at MINIT (or at the thread's start under ZTS)
    /// and initialised with `init_globals`.
    safe fn swr_phpswoole_globals() -> &'static Globals;
    /// The generated `php_swoole_library.h`'s, declared `void php_swoole_load_library()`:
    /// unprototyped C, so it is called directly and never through a `void (*)(void)`,
    /// which the undefined-behavior sanitizer's function-type check rejects.
    safe fn php_swoole_load_library();
    // crates/zend-sys' shims over process globals (no thread's), each a NUL-terminated
    // string live until the process ends.
    /// `PHP_VERSION`, a literal.
    safe fn swr_zend_php_version() -> Text<'static>;
    /// `sapi_module.name`, set before any module starts.
    safe fn swr_zend_sapi_name() -> Text<'static>;
}

/// [`php_swoole_load_library`] as a `void (*)(void)`, for `swr_zend_try_hook`.
extern "C" fn load_library_body() {
    php_swoole_load_library();
}

/// MINIT's first step: Swoole's core, its after-fork hook, and the bug
/// report's PHP version.
extern "C" fn core_startup() {
    (families()
        .unwrap_or_else(|| swoole_rs_corebase::fatal("module families not registered before MINIT"))
        .core_startup)();
    swoole_rs_corebase::swoole_add_hook(
        swoole_rs_corebase::HookType::AFTER_FORK,
        swr_zend_after_fork,
        0,
    );
    let version = swr_zend_php_version().get().to_bytes();
    swoole_rs_corebase::bug_report_append(&[b"PHP_VERSION : ", version, b"\n"].concat());
}

/// MINIT's end: the ini's socket buffer size, macOS's `pcre.jit` and the known
/// strings.
fn ready(minit: &swoole_rs_zend::Minit) {
    let size = globals().socket_buffer_size.get();
    swoole_rs_corebase::reactor::SOCKET_DEFAULTS.set_buffer_size(size.c_cast::<u32>());
    swr_phpswoole_pcre_jit_off();
    swoole_rs_zend::host::known_init(minit);
}

/// `php_swoole_load_library()`, the bundled PHP library (host.c), inside `zend_try`.
/// # Errors
/// The library's code bailed out.
pub fn load_library() -> Result<(), Bailout> {
    /// The loader swaps the process-global `zend_compile_string` around its
    /// eval: one thread at a time, or a thread's restore undoes another's swap.
    static LOADING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _loading = LOADING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if try_body(load_library_body) == 0 {
        Ok(())
    } else {
        Err(Bailout)
    }
}

/// `swoole_globals`' defaults (`php_swoole_init_globals`), before the ini
/// entries apply: Zend's `ZEND_INIT_MODULE_GLOBALS` constructor, with a
/// thread's globals.
extern "C" fn init_globals(globals: &Globals) {
    globals.enable_library.set(true);
    globals.enable_fiber_mock.set(false);
    globals.enable_preemptive_scheduler.set(false);
    globals.socket_buffer_size.set(i64::from(
        swoole_rs_corebase::constants::SW_SOCKET_BUFFER_SIZE,
    ));
    globals.display_errors.set(true);
    globals.use_shortname.set(true);
    globals.in_autoload.set(ptr::null_mut());
    globals.blocking_detection.set(false);
    globals.blocking_threshold.set(100_000);
    globals.profile.set(false);
    globals.leak_detection.set(false);
    let sapi = swr_zend_sapi_name().get();
    if [c"cli", c"phpdbg", c"embed", c"micro"].contains(&sapi) {
        globals.cli.set(true);
    }
}

/// MSHUTDOWN's `swoole_clean()`.
extern "C" fn clean() {
    swoole_rs_corebase::swoole_clean();
}

/// RSHUTDOWN's `swoole_event_free()`: the request's end, on the thread that owns the
/// event loop.
extern "C" fn event_free() {
    swoole_rs_corebase::reactor::swoole_event_free();
}

swoole_rs_zend::exports! {
/// `PHP_MSHUTDOWN_FUNCTION(swoole)`.
pub(crate) extern "C" fn swr_v1_phpswoole_mshutdown(_kind: c_int, shutdown: Shutdown<'_>) -> c_int {
    let mut steps = vec![Step::Hook(swoole_rs_zend::host::known_free)];
    steps.extend(families().map(|families| Step::Hook(families.runtime.mshutdown)));
    steps.extend(optional::mshutdown());
    steps.extend(optional::client_mshutdown());
    steps.extend(families().map(|families| Step::Hook(families.server_mshutdown)));
    steps.extend([Step::Hook(clean), Step::Hook(swr_zend_leak_check)]);
    bailout::defer(shutdown.with(|mshutdown| run(steps, Phase::Mshutdown(mshutdown))));
    SUCCESS
}

/// `PHP_RINIT_FUNCTION(swoole)`.
pub(crate) extern "C" fn swr_v1_phpswoole_rinit(_kind: c_int, request: Request<'_>) -> c_int {
    /// The `zend_execute_ex` hook the reset below replaced, which only it makes.
    #[repr(transparent)]
    struct Replaced(*mut c_void);
    unsafe extern "C" {
        /// `zend_execute_ex = execute_ex`, returning the hook it replaced: in
        /// RINIT, which this function's `Request` stands for, before any PHP code runs.
        safe fn swr_zend_execute_ex_reset() -> Replaced;
        /// `zend_execute_ex = hook`, the one the reset replaced.
        safe fn swr_zend_execute_ex_restore(hook: Replaced);
    }
    let globals = globals();
    if !globals.cli.get() {
        return SUCCESS;
    }
    globals.req_status.set(ReqStatus::RinitBegin);
    // Task files go to `sys_get_temp_dir()`: `/tmp` does not exist everywhere
    // (Android, termux).
    // Startup keeps the current template when the directory is unusable.
    let _configured = swoole_rs_corebase::set_task_tmpdir(swr_zend_temporary_directory().get());
    php_swoole_register_shutdown_function(c"swoole_internal_call_user_shutdown_begin");
    if globals.enable_library.get() && swr_zend_compiling_preload() == 0 {
        // xdebug hooks zend_execute_ex, under which the library does not load
        // correctly (swoole/swoole-src#5182): load it under execute_ex.
        let hook = swr_zend_execute_ex_reset();
        if let Err(bailed) = load_library() {
            bailout::defer(Err(bailed));
            return SUCCESS;
        }
        swr_zend_execute_ex_restore(hook);
    }
    swr_zend_signals_uncheck();
    let Some(families) = families() else {
        return SUCCESS;
    };
    let mut steps = vec![
        Step::Hook(families.http.server_rinit),
        Step::Hook(families.coroutine_rinit),
        Step::Hook(php_swoole_runtime_rinit),
    ];
    steps.extend(optional::rinit(families));
    steps.push(Step::Hook(families.tracer_rinit));
    if let Err(bailed) = run(steps, Phase::Request(request)) {
        bailout::defer(Err(bailed));
        return SUCCESS;
    }
    globals.req_status.set(ReqStatus::RinitEnd);
    SUCCESS
}

/// `PHP_RSHUTDOWN_FUNCTION(swoole)`.
pub(crate) extern "C" fn swr_v1_phpswoole_rshutdown(_kind: c_int, request: Request<'_>) -> c_int {
    let globals = globals();
    if !globals.cli.get() {
        return SUCCESS;
    }
    globals.req_status.set(ReqStatus::RshutdownBegin);
    let Some(families) = families() else {
        return SUCCESS;
    };
    // Reject shutdown before any request or runtime state is torn down. The thread
    // hook repeats this check later and retains its established cleanup ordering.
    if swoole_rs_zend::is_main_thread() {
        let running = (families.active_threads)();
        if running > 1 {
            swoole_rs_corebase::log::warning(
                c"php_swoole_thread_rshutdown",
                format_args!(
                    "Fatal Error: {running} active threads are running, cannot exit safely."
                ),
            );
            std::process::exit(200);
        }
    }
    let mut steps = vec![
        Step::Hook(families.server_rshutdown),
        Step::Hook(families.http.server_rshutdown),
        Step::Hook(families.redis_rshutdown),
        Step::Hook(families.process.rshutdown),
        Step::Hook(families.http.response_rshutdown),
        Step::Hook(crate::asynchronous::rshutdown),
        Step::Hook(families.coroutine_rshutdown[0]),
        Step::Hook(families.coroutine_rshutdown[1]),
        Step::Hook(families.timer_rshutdown),
        Step::Hook(families.runtime.rshutdown),
    ];
    steps.extend(optional::rshutdown(families));
    steps.extend([
        Step::Hook(families.tracer_rshutdown),
        Step::Hook(event_free),
    ]);
    if let Err(bailed) = run(steps, Phase::Request(request)) {
        (families.runtime.finish_callables)();
        bailout::defer(Err(bailed));
        return SUCCESS;
    }
    globals.req_status.set(ReqStatus::RshutdownEnd);
    // Do not close stdout and stderr.
    for name in [c"STDOUT", c"STDERR"] {
        swr_zend_stream_constant_no_close(name.into());
    }
    SUCCESS
}

}

/// `php_swoole_register_shutdown_function(function)`, during a request, with
/// the name of a registered global function.
pub fn php_swoole_register_shutdown_function(function: &CStr) {
    unsafe extern "C" {
        /// Zend copies the name into the request's shutdown functions.
        safe fn swr_zend_register_shutdown_function(name: Text<'_>);
    }
    swr_zend_register_shutdown_function(function.into());
}

swoole_rs_zend::handlers! {
    zif_swoole_set_process_name => set_process_name;
}

/// `swoole_set_process_name(name)`: `cli_set_process_title`, which only the
/// CLI SAPI has.
fn set_process_name(call: &Call) {
    // The CLI SAPI's; a function PHP code gave the name has no handler to call.
    if let Some(handler) = call.php().internal_handler(b"cli_set_process_title") {
        bailout::defer(call.forward(handler));
    } else {
        set_last_error(PHP_FATAL_ERROR);
        bailout::defer(report(
            E_WARNING,
            c"swoole_set_process_name only support in CLI mode",
        ));
        call.set_bool(false);
    }
}

#[cfg(test)]
mod tests {
    use super::ReqStatus;

    #[test]
    fn request_status_matches_php() {
        assert_eq!(
            (
                ReqStatus::RinitEnd as i32,
                ReqStatus::CallUserShutdownfuncBegin as i32,
                ReqStatus::RshutdownBegin as i32,
                ReqStatus::RshutdownEnd as i32
            ),
            (1, 2, 3, 4)
        );
    }
}
