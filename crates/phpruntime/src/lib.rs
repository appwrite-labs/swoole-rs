//! PHP `Swoole\Runtime` (with the `php` feature, see docs/zend.md): the class,
//! the `SWOOLE_HOOK_*` constants, `getHookFlags`/`setHookFlags`/
//! `enableCoroutine`, and `PHPCoroutine::enable_hook`: which hook families
//! change, the function-table hooks (handlers, arginfo copies, the library's
//! PHP replacements, the classes they graft on) and the sleep family's
//! replacements, the coroutine socket streams (`stream`) and the transports
//! they swap (`transport`). The plain-file and stdio wrappers, the PDO
//! drivers, the coroutine state and the coroutine socket stay C++, lent as a
//! table and as calls.
//!
//! A warning can run a user error handler that bails out; when it does from
//! inside a function here, the jump crosses only frames that own nothing to
//! drop, and no lock is held across such a call. Calls that run PHP code
//! (autoloaders, the library's replacements, original handlers) are trapped,
//! and the handler or export Zend or C++ called re-raises the bailout last.
#![cfg(feature = "php")]
#![expect(
    clippy::disallowed_types,
    reason = "existing uses; tools/budget.py counts them down (docs/migration.md#data-layout)"
)]
#![cfg_attr(
    not(test),
    deny(
        clippy::undocumented_unsafe_blocks,
        clippy::multiple_unsafe_ops_per_block
    )
)]

mod functions;
mod plain_files;
mod proc;
mod putenv;
mod select;
mod sleep;
mod socket;
mod stream;
mod transport;
pub use functions::finish_callables;
pub use putenv::*;
pub use socket::{Report, check_reactor, co, convert_to_fd, coroutine_check, report, strerror};
pub use stream::*;
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::hook::{Hook, call as call_hook};

use std::{
    ffi::{CStr, c_int},
    sync::atomic::{AtomicU32, Ordering},
};
use swoole_rs_corebase::{Switch, built_with, sys::Text};
use swoole_rs_phpstubs::runtime;
use swoole_rs_zend::{
    Call, Class, E_WARNING, Message, Minit,
    bailout::{self, Bailout},
    message,
    sys::zif_handler,
};
use swoole_rs_zend::{method_table, sys as z};

/// `PHPCoroutine::HOOK_*`.
pub mod flags {
    pub const TCP: u32 = 1 << 1;
    pub const UDP: u32 = 1 << 2;
    pub const UNIX: u32 = 1 << 3;
    pub const UDG: u32 = 1 << 4;
    pub const SSL: u32 = 1 << 5;
    pub const TLS: u32 = 1 << 6;
    pub const STREAM_FUNCTION: u32 = 1 << 7;
    pub const FILE: u32 = 1 << 8;
    pub const SLEEP: u32 = 1 << 9;
    pub const PROC: u32 = 1 << 10;
    pub const CURL: u32 = 1 << 11;
    pub const NATIVE_CURL: u32 = 1 << 12;
    pub const SOCKETS: u32 = 1 << 14;
    pub const STDIO: u32 = 1 << 15;
    pub const PDO_PGSQL: u32 = 1 << 16;
    pub const PDO_ODBC: u32 = 1 << 17;
    pub const PDO_ORACLE: u32 = 1 << 18;
    pub const PDO_SQLITE: u32 = 1 << 19;
    pub const PDO_FIREBIRD: u32 = 1 << 20;
    pub const NET_FUNCTION: u32 = 1 << 21;
    pub const MONGODB: u32 = 1 << 22;
    /// The PDO drivers, in upstream's order.
    pub const PDO: [u32; 5] = [PDO_PGSQL, PDO_ODBC, PDO_ORACLE, PDO_SQLITE, PDO_FIREBIRD];

    /// `HOOK_ALL`: everything but MongoDB and the curl hook the build lacks
    /// (the PHP one when native curl is built in).
    #[must_use]
    pub const fn all(native_curl: bool) -> u32 {
        0x7fff_ffff & !MONGODB & if native_curl { !CURL } else { !NATIVE_CURL }
    }
}

/// `PHPCoroutine::get_hook_flags()` (crates/phpcoroutines').
fn hook_flags() -> u32 {
    swoole_rs_phpswoole::families().map_or(0, |families| (families.hook_flags)())
}

static RUNTIME: Class = Class::new();
/// `runtime_hook_flags`: the families hooked now.
static HOOKED: AtomicU32 = AtomicU32::new(0);

/// `sw_is_main_thread()`.
fn main_thread() -> bool {
    swoole_rs_zend::is_main_thread()
}

const SW_ERROR_PHP_FATAL_ERROR: i64 = swoole_rs_error::ErrorCode::SW_ERROR_PHP_FATAL_ERROR as i64;
const SW_ERROR_UNDEFINED_BEHAVIOR: i64 =
    swoole_rs_error::ErrorCode::SW_ERROR_UNDEFINED_BEHAVIOR as i64;

/// The `SWOOLE_HOOK_*` constants before `SWOOLE_HOOK_ALL`, in upstream's
/// order; a PDO driver's only when it is built in.
const CONSTANTS: [(&CStr, u32); 22] = {
    use flags::{
        CURL, FILE, MONGODB, NATIVE_CURL, NET_FUNCTION, PDO_FIREBIRD, PDO_ODBC, PDO_ORACLE,
        PDO_PGSQL, PDO_SQLITE, PROC, SLEEP, SOCKETS, SSL, STDIO, STREAM_FUNCTION, TCP, TLS, UDG,
        UDP, UNIX,
    };
    [
        (c"SWOOLE_HOOK_TCP", TCP),
        (c"SWOOLE_HOOK_UDP", UDP),
        (c"SWOOLE_HOOK_UNIX", UNIX),
        (c"SWOOLE_HOOK_UDG", UDG),
        (c"SWOOLE_HOOK_SSL", SSL),
        (c"SWOOLE_HOOK_TLS", TLS),
        (c"SWOOLE_HOOK_STREAM_FUNCTION", STREAM_FUNCTION),
        // backward compatibility
        (c"SWOOLE_HOOK_STREAM_SELECT", STREAM_FUNCTION),
        (c"SWOOLE_HOOK_FILE", FILE),
        (c"SWOOLE_HOOK_STDIO", STDIO),
        (c"SWOOLE_HOOK_SLEEP", SLEEP),
        (c"SWOOLE_HOOK_PROC", PROC),
        (c"SWOOLE_HOOK_CURL", CURL),
        (c"SWOOLE_HOOK_NATIVE_CURL", NATIVE_CURL),
        (c"SWOOLE_HOOK_SOCKETS", SOCKETS),
        (c"SWOOLE_HOOK_PDO_PGSQL", PDO_PGSQL),
        (c"SWOOLE_HOOK_PDO_ODBC", PDO_ODBC),
        (c"SWOOLE_HOOK_PDO_ORACLE", PDO_ORACLE),
        (c"SWOOLE_HOOK_PDO_SQLITE", PDO_SQLITE),
        (c"SWOOLE_HOOK_PDO_FIREBIRD", PDO_FIREBIRD),
        (c"SWOOLE_HOOK_NET_FUNCTION", NET_FUNCTION),
        (c"SWOOLE_HOOK_MONGODB", MONGODB),
    ]
};

method_table! {
    static METHODS = [
        c"enableCoroutine" => zim_swoole_runtime_enableCoroutine, &runtime::arginfo_class_Swoole_Runtime_enableCoroutine, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"getHookFlags" => zim_swoole_runtime_getHookFlags, &runtime::arginfo_class_Swoole_Runtime_getHookFlags, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"setHookFlags" => zim_swoole_runtime_setHookFlags, &runtime::arginfo_class_Swoole_Runtime_setHookFlags, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
    ];
}

/// MINIT's process-wide registrations, each taking the [`Minit`] that proves Zend
/// runs this module's MINIT on this thread, before any PHP thread starts. The
/// declarations are private to this module, so only these calls reach them.
mod registration {
    use std::ffi::c_int;
    use swoole_rs_corebase::sys::Text;
    use swoole_rs_zend::{Minit, sys::php_stream_wrapper};

    unsafe extern "C" {
        /// `native/hooks/plain_wrapper.c`'s copy of PHP's plain-files
        /// wrapper, which nothing writes.
        safe static sw_php_plain_files_wrapper: php_stream_wrapper;
        /// `native/hooks/proc_open.cc`: `proc_open`'s resource type,
        /// a list destructor registered under the module's number.
        safe fn swoole_proc_open_init(module_number: c_int);
        /// PHP's table of URL wrappers keeps `wrapper` under a copy of
        /// `protocol`; a malformed or taken name is refused (`FAILURE`).
        safe fn php_register_url_stream_wrapper(
            protocol: Text<'_>,
            wrapper: &'static php_stream_wrapper,
        ) -> c_int;
        /// zend-sys's "php" wrapper, whose opener marks a standard stream over a
        /// socket while `HOOK_STDIO` is on, replaces PHP's (true) or PHP's is
        /// back (false). It opens nothing.
        safe fn swr_zend_stdio_wrap(wrap: bool);
        /// zend-sys's coroutine transport factory runs `body` from now on.
        safe fn swr_zend_stream_factory_set(body: crate::stream::FactoryBody);
    }

    /// The coroutine transport factory's body, [`crate::stream::transport_factory_body`].
    pub(super) fn transport_factory(_minit: &Minit) {
        swr_zend_stream_factory_set(crate::stream::transport_factory_body);
    }

    /// `php://stdin`, `stdout`, `stderr` and `fd/N` open through zend-sys's wrapper.
    pub(super) fn standard_streams(_minit: &Minit) {
        swr_zend_stdio_wrap(true);
    }

    /// PHP's own "php" wrapper again; only MSHUTDOWN, after that MINIT, calls it.
    pub(super) fn restore_standard_streams() {
        swr_zend_stdio_wrap(false);
    }

    /// `proc_open`'s resource type.
    pub(super) fn proc_open(minit: &Minit) {
        swoole_proc_open_init(minit.module());
    }

    /// The `async.file` wrapper, PHP's plain files through Swoole's copy.
    pub(super) fn async_file(_minit: &Minit) {
        php_register_url_stream_wrapper(c"async.file".into(), &sw_php_plain_files_wrapper);
    }
}

/// `php_swoole_runtime_minit`: `Swoole\Runtime` (not instantiable), the
/// `SWOOLE_HOOK_*` constants, native curl, `proc_open`'s resource and the
/// `async.file` wrapper.
pub fn php_swoole_runtime_minit(minit: &Minit, #[cfg(feature = "curl")] init_curl: fn(&Minit)) {
    swoole_rs_corebase::swoole_add_hook(
        swoole_rs_corebase::HookType::AFTER_FORK,
        swoole_rs_hooks::wait_signal::after_fork,
        1,
    );
    minit.register_static(&RUNTIME, c"Swoole\\Runtime", METHODS.table());
    let features = features();
    let all = flags::all(features & flags::NATIVE_CURL != 0);
    for (name, value) in CONSTANTS.into_iter().chain([(c"SWOOLE_HOOK_ALL", all)]) {
        if flags::PDO.contains(&value) && features & value == 0 {
            continue;
        }
        minit.long_constant(name, i64::from(value));
    }
    registration::transport_factory(minit);
    transport::register_async();
    #[cfg(feature = "curl")]
    init_curl(minit);
    registration::proc_open(minit);
    registration::async_file(minit);
    registration::standard_streams(minit);
}

/// `php_swoole_runtime_mshutdown`: PHP's own "php" wrapper again.
pub extern "C" fn mshutdown() {
    registration::restore_standard_streams();
}

swoole_rs_zend::handlers! {
    zim_swoole_runtime_getHookFlags => get_hook_flags;
    zim_swoole_runtime_enableCoroutine => enable_coroutine;
    zim_swoole_runtime_setHookFlags => set_hook_flags_method;
}

/// `Runtime::getHookFlags()`.
fn get_hook_flags(call: &Call) {
    call.set_long(i64::from(hook_flags()));
}

/// `Runtime::enableCoroutine()`.
fn enable_coroutine(call: &Call) {
    swoole_rs_zend::bailout::defer(set_hook_flags(call, 0));
}

/// `Runtime::setHookFlags()`.
fn set_hook_flags_method(call: &Call) {
    swoole_rs_zend::bailout::defer(set_hook_flags(call, 1));
}

/// `runtime_set_hook_flags`: CLI only, then `min` to one flags argument.
fn set_hook_flags(call: &Call, min: u32) -> Result<(), Bailout> {
    if !swoole_rs_phpswoole::globals().cli.get() {
        let reported = socket::report(
            socket::Report::Fatal,
            swoole_rs_zend::E_ERROR,
            c"must be used in PHP CLI mode",
        );
        call.set_bool(false);
        return reported;
    }
    let all = flags::all(features() & flags::NATIVE_CURL != 0);
    let Ok(requested) = call
        .arity(min, 1)
        .and_then(|()| call.long(1, i64::from(all)))
    else {
        call.set_bool(false);
        return Ok(());
    };
    let requested = requested.c_cast::<u32>();
    if let Some(families) = swoole_rs_phpswoole::families() {
        (families.set_hook_flags)(requested);
    }
    call.set_bool(enable_hook(requested)?);
    Ok(())
}

/// `PHPCoroutine::enable_hook(flags)`; a trapped bailout is raised last.
#[must_use]
pub extern "C" fn php_coroutine_enable_hook(flags: u32) -> bool {
    let enabled = enable_hook(flags);
    let applied = matches!(enabled, Ok(true));
    swoole_rs_zend::bailout::defer(enabled.map(|_| ()));
    applied
}

/// Only the main request can replace process-wide handlers, while it is the sole PHP thread.
#[must_use]
pub fn can_update_hooks() -> bool {
    let threads = swoole_rs_phpswoole::families()
        .filter(|_| built_with(Switch::Thread))
        .map_or(1, |families| (families.active_threads)());
    main_thread() && threads <= 1
}

/// `PHPCoroutine::disable_hook()`.
#[must_use]
pub extern "C" fn php_coroutine_disable_hook() -> bool {
    can_update_hooks() && php_coroutine_enable_hook(0)
}

/// `PHPCoroutine::enable_hook`.
/// # Errors
/// A hook's setup bailed out.
pub fn enable_hook(mut requested: u32) -> Result<bool, Bailout> {
    if !can_update_hooks() {
        log_warning(
            c"PHPCoroutine::enable_hook(): The runtime hook can only set on the main thread and no child threads have been created",
        );
        return Ok(false);
    }
    call_hook(Hook::BeforeEnable(&mut requested));
    let mut unavailable = 0;
    if !swoole_rs_zend::module_loaded(c"sockets") {
        unavailable |= flags::SOCKETS;
    }
    if !swoole_rs_phpswoole::enable_library() {
        unavailable |= flags::NET_FUNCTION | flags::MONGODB;
    }
    requested &= !unavailable;
    let installed = HOOKED.load(Ordering::Relaxed);

    requested = transports(&mut Php, requested, installed);
    wrappers(&mut Php, requested, installed);
    functions::hook_all(requested, installed)?;
    mongodb(requested, installed)?;

    call_hook(Hook::AfterEnable(&mut requested));
    HOOKED.store(requested, Ordering::Relaxed);
    Ok(true)
}

/// `Some(true)` when `bit` is requested and not installed, `Some(false)` when
/// it is installed and no longer requested.
const fn transition(requested: u32, installed: u32, bit: u32) -> Option<bool> {
    match (requested & bit != 0, installed & bit != 0) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// `hook_stream_factory`: a transport that fails to register is dropped from
/// the flags, with an exception.
fn transports(host: &mut impl Host, mut requested: u32, installed: u32) -> u32 {
    for (index, name) in transport::NAMES.iter().enumerate() {
        let bit = flags::TCP << index;
        match transition(requested, installed, bit) {
            Some(true) => {
                if !host.register(index, true) {
                    requested ^= bit;
                    let name = name.to_string_lossy();
                    let message = message!("failed to register `{name}` stream transport factory");
                    host.throw(&message, SW_ERROR_PHP_FATAL_ERROR);
                }
            }
            Some(false) => {
                host.register(index, false);
            }
            None => {}
        }
    }
    requested
}

/// `hook_stream_ops` and `hook_pdo_driver`: the plain-files wrapper, the stdio
/// ops and the PDO drivers built in.
fn wrappers(host: &mut impl Host, requested: u32, installed: u32) {
    for (bit, stdio) in [(flags::FILE, 0), (flags::STDIO, 1)] {
        if let Some(hook) = transition(requested, installed, bit) {
            host.stream_ops(stdio, u8::from(hook));
        }
    }
    for (bit, driver) in flags::PDO.into_iter().zip(DRIVERS) {
        if !host.built_with(driver) {
            continue;
        }
        if let Some(hook) = transition(requested, installed, bit) {
            host.set_blocking(driver, !hook);
        }
    }
}

/// `hook_mongodb`: alias `MongoDB\Client` to the library's class.
fn mongodb(requested: u32, installed: u32) -> Result<(), Bailout> {
    unsafe extern "C" {
        /// The alias `name` (its length the name's) of a class Zend's table holds.
        safe fn zend_register_class_alias_ex(
            name: Text<'_>,
            length: usize,
            ce: functions::ClassRef,
            persistent: bool,
        ) -> c_int;
    }
    const ALIAS: &CStr = c"MongoDB\\Client";
    if transition(requested, installed, flags::MONGODB) != Some(true) || class(ALIAS).is_some() {
        return Ok(());
    }
    let Some(ce) = class(c"Swoole\\MongoDB\\Client") else {
        return Ok(());
    };
    if zend_register_class_alias_ex(ALIAS.into(), ALIAS.count_bytes(), ce, true) != 0 {
        let text = swoole_rs_zend::message!(
            "Cannot declare class {}, because the name is already in use",
            ALIAS.to_string_lossy()
        );
        swoole_rs_zend::zend_error(E_WARNING, text.as_cstr())?;
    }
    Ok(())
}

/// A class already declared (no autoloading).
fn class(name: &CStr) -> Option<functions::ClassRef> {
    unsafe extern "C" {
        /// The class `name` (its length the name's) names, or none.
        safe fn swr_zend_runtime_find_class(
            name: Text<'_>,
            length: usize,
        ) -> Option<functions::ClassRef>;
    }
    swr_zend_runtime_find_class(name.into(), name.count_bytes())
}

/// `zend_throw_exception(swoole_exception_ce, message, code)`.
fn throw(message: &Message, code: i64) {
    swoole_rs_phpswoole::exception().throw(message.as_cstr(), code);
}

/// What changing the hooks does to the process: PHP's, or a unit test's trace
/// (unit tests link no PHP).
trait Host {
    /// Register (or restore) the transport at `index` of [`transport::NAMES`].
    fn register(&mut self, index: usize, hook: bool) -> bool;
    /// [`throw`]: unit tests link no Zend.
    fn throw(&mut self, message: &Message, code: i64);
    /// Swap the plain-files wrapper (0) or the stdio ops (1).
    fn stream_ops(&mut self, stdio: u8, hook: u8);
    /// Whether the PDO driver behind `driver` is built in.
    fn built_with(&self, driver: Switch) -> bool;
    /// `swoole_<driver>_set_blocking(blocking)`.
    fn set_blocking(&mut self, driver: Switch, blocking: bool);
}

struct Php;

impl Host for Php {
    fn register(&mut self, index: usize, hook: bool) -> bool {
        transport::register(index, hook)
    }

    fn throw(&mut self, message: &Message, code: i64) {
        throw(message, code);
    }

    fn stream_ops(&mut self, stdio: u8, hook: u8) {
        // `native/hooks/plain_wrapper.c`'s swap, which keeps
        // PHP's originals; it has no preconditions.
        unsafe extern "C" {
            safe fn php_swoole_runtime_stream_ops(stdio: u8, hook: u8);
            /// zend-sys marks each open standard stream that PHP runs over a
            /// socket; it runs none of their operations.
            safe fn swr_zend_stdio_mark_all();
        }
        php_swoole_runtime_stream_ops(stdio, hook);
        if (stdio, hook) == (1, 1) {
            swr_zend_stdio_mark_all();
        }
    }

    fn built_with(&self, driver: Switch) -> bool {
        built_with(driver)
    }

    fn set_blocking(&mut self, driver: Switch, blocking: bool) {
        swoole_rs_phpswoole::set_blocking(driver, blocking);
    }
}

/// The PDO drivers' switches, in [`flags::PDO`]'s order.
const DRIVERS: [Switch; 5] = [
    Switch::Pgsql,
    Switch::Odbc,
    Switch::Oracle,
    Switch::Sqlite,
    Switch::Firebird,
];

/// The `HOOK_*` bits of the PDO drivers built in, and `HOOK_NATIVE_CURL`
/// when native curl is.
fn features() -> u32 {
    let native_curl = [(Switch::Curl, flags::NATIVE_CURL)];
    flags::PDO
        .into_iter()
        .zip(DRIVERS)
        .map(|(bit, driver)| (driver, bit))
        .chain(native_curl)
        .filter(|(switch, _)| built_with(*switch))
        .fold(0, |features, (_, bit)| features | bit)
}

/// `sw_logger()->put(SW_LOG_WARNING, message)`, which the level filters.
fn log_warning(message: &CStr) {
    const SW_LOG_WARNING: i32 = 4;
    if let Some(logger) = swoole_rs_corebase::utilities::process_logger() {
        logger.put(SW_LOG_WARNING, message.to_bytes());
    }
}

/// Whether the hook families of `bits` are all on (`runtime_hook_flags`).
fn hooked(bits: u32) -> bool {
    HOOKED.load(Ordering::Relaxed) & bits == bits
}

fn in_coroutine() -> bool {
    swoole_rs_phpswoole::in_coroutine()
}

/// `PHPCoroutine::disable_unsafe_function()`.
pub extern "C" fn disable_unsafe_function() {
    functions::unsafe_functions(true);
}

/// `PHPCoroutine::enable_unsafe_function()`.
pub extern "C" fn enable_unsafe_function() {
    functions::unsafe_functions(false);
}

/// RINIT: on the main thread, a new hook table with stable unsafe-function guards
/// in thread builds, and `exit` and `putenv` replaced where built (1); elsewhere
/// the hooks are copied before PHP 8.3 and library callables are resolved for
/// this request on every version (0).
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_phpruntime_rinit() -> u8 {
    if !main_thread() {
        functions::copy_to_thread();
        return 0;
    }
    functions::start();
    transport::remember();
    1
}

/// `php_swoole_runtime_rshutdown`: release this thread's request callables; on
/// the main thread, unhook everything and restore every function and class. A
/// trapped bailout is raised last.
pub extern "C" fn rshutdown() {
    if !can_update_hooks() {
        functions::finish_callables();
        return;
    }
    let disabled = enable_hook(0);
    functions::finish();
    swoole_rs_zend::bailout::defer(disabled.map(|_| ()));
}

/// `php_swoole_get_original_handler`: the handler `name` had before the first
/// hook, or null.
#[must_use]
pub fn original(name: &[u8]) -> zif_handler {
    functions::original_handler(name)
}

swoole_rs_zend::handlers! {
    zif_swoole_user_func_handler => user_func_handler;
    zif_swoole_unsafe_function => unsafe_function;
}

/// `swoole_user_func_handler`: run the function's PHP replacement (inside a
/// coroutine) or its original handler.
fn user_func_handler(call: &Call) {
    bailout::defer(functions::user_func(call));
}

fn unsafe_function(call: &Call) {
    bailout::defer(functions::unsafe_function(call));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_all_drops_the_curl_hook_the_build_lacks() {
        assert_eq!(flags::all(true) & flags::CURL, 0);
        assert_ne!(flags::all(true) & flags::NATIVE_CURL, 0);
        assert_eq!(flags::all(false) & flags::NATIVE_CURL, 0);
        assert_ne!(flags::all(false) & flags::CURL, 0);
        assert_eq!(flags::all(false) & flags::MONGODB, 0, "MongoDB is opt-in");
        assert_eq!(
            flags::all(false),
            0x7fff_ffff & !flags::NATIVE_CURL & !flags::MONGODB
        );
    }

    #[test]
    fn transitions_name_what_changes() {
        assert_eq!(transition(flags::TCP, 0, flags::TCP), Some(true));
        assert_eq!(transition(0, flags::TCP, flags::TCP), Some(false));
        assert_eq!(transition(flags::TCP, flags::TCP, flags::TCP), None);
        assert_eq!(transition(flags::UDP, 0, flags::TCP), None);
    }

    /// The calls a hook change makes, with two PDO drivers built in.
    impl Host for Vec<String> {
        fn register(&mut self, index: usize, hook: bool) -> bool {
            self.push(format!("transport:{index}:{}", u8::from(hook)));
            true
        }

        fn throw(&mut self, message: &Message, code: i64) {
            let text = message.as_cstr().to_string_lossy();
            self.push(format!("throw:{code}:{text}"));
        }

        fn stream_ops(&mut self, stdio: u8, hook: u8) {
            self.push(format!("stream:{stdio}:{hook}"));
        }

        fn built_with(&self, driver: Switch) -> bool {
            matches!(driver, Switch::Pgsql | Switch::Sqlite)
        }

        fn set_blocking(&mut self, driver: Switch, blocking: bool) {
            let bit = flags::PDO[DRIVERS.iter().position(|d| *d == driver).unwrap_or(0)];
            self.push(format!("pdo:{bit}:{}", u8::from(blocking)));
        }
    }

    fn run(requested: u32, installed: u32) -> (u32, Vec<String>) {
        let mut trace = Vec::new();
        let requested = transports(&mut trace, requested, installed);
        wrappers(&mut trace, requested, installed);
        (requested, trace)
    }

    #[test]
    fn transports_and_wrappers_change_only_what_changed_in_order() {
        let all = flags::all(false);
        let (flags, calls) = run(all, 0);
        assert_eq!(flags, all);
        assert_eq!(
            calls,
            [
                "transport:0:1",
                "transport:1:1",
                "transport:2:1",
                "transport:3:1",
                "transport:4:1",
                "transport:5:1",
                "stream:0:1",
                "stream:1:1",
                "pdo:65536:0",
                "pdo:524288:0",
            ]
        );
        let (_, calls) = run(0, all);
        assert_eq!(
            calls,
            [
                "transport:0:0",
                "transport:1:0",
                "transport:2:0",
                "transport:3:0",
                "transport:4:0",
                "transport:5:0",
                "stream:0:0",
                "stream:1:0",
                "pdo:65536:1",
                "pdo:524288:1",
            ]
        );
        assert_eq!(run(all, all).1, Vec::<String>::new(), "nothing changes");
        let (_, calls) = run(flags::SSL | flags::STDIO, flags::TCP | flags::STDIO);
        assert_eq!(calls, ["transport:0:0", "transport:4:1"]);
        let (_, calls) = run(flags::PDO_ODBC | flags::PDO_FIREBIRD, 0);
        assert!(calls.is_empty(), "drivers not built in stay untouched");
    }

    #[test]
    fn stream_select_is_the_stream_function_alias() {
        assert_eq!(CONSTANTS[6].1, CONSTANTS[7].1);
        assert_eq!(CONSTANTS[7].0, c"SWOOLE_HOOK_STREAM_SELECT");
    }
}
