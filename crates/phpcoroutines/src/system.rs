//! `Swoole\Coroutine\System` (upstream's `swoole_coroutine_system.cc`):
//! argument parsing, validation and results in Rust. The coroutine-aware
//! system calls stay the C++ `swoole::coroutine::System`: its static members
//! by their own symbols; the resolver's lookups are crates/hooks'.
use crate::host;
use std::ffi::{CStr, CString, c_int, c_long};
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::log::last_error;
use swoole_rs_corebase::reactor::Events;
use swoole_rs_corebase::timer::{Deadline, MIN_SEC as TIMER_MIN_SEC};
use swoole_rs_corebase::waits::wait_upstream::{system_wait, system_waitpid};
use swoole_rs_hooks::exec::exec as exec_into;
use swoole_rs_phpstubs::coroutine_system;
use swoole_rs_zend::{Call, Class, E_WARNING, Minit, Owned, OwnedArray, ZString, bailout::Bailout};
use swoole_rs_zend::{method_table, sys as z};

use swoole_rs_hooks::resolve::{system_getaddrinfo, system_gethostbyname};
use swoole_rs_hooks::sleep::system_sleep;

// `swoole_async_dns_lookup_coro()`, which crates/phpswoole defines.
pub(crate) use swoole_rs_phpswoole::zif_swoole_async_dns_lookup_coro;

unsafe extern "C" {
    /// crates/hooks' hooked `statvfs`: inside a coroutine it runs on the thread
    /// pool. It reads a NUL-terminated path and writes the struct, and keeps neither.
    safe fn swoole_coroutine_statvfs(
        path: swoole_rs_corebase::sys::Text<'_>,
        buf: &mut libc::statvfs,
    ) -> c_int;
}

/// `SW_FILE_LOCK`, the `FILE_LOCK` constant.
const FILE_LOCK: c_long = libc::LOCK_EX as c_long;
/// `SW_ERROR_OPERATION_NOT_SUPPORT`.
const SW_ERROR_OPERATION_NOT_SUPPORT: c_int =
    swoole_rs_error::ErrorCode::SW_ERROR_OPERATION_NOT_SUPPORT as c_int;

static SYSTEM: Class = Class::new();

method_table! {
    static METHODS = [
        c"gethostbyname" => zif_swoole_coroutine_gethostbyname, &coroutine_system::arginfo_class_Swoole_Coroutine_System_gethostbyname, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"dnsLookup" => zif_swoole_async_dns_lookup_coro, &coroutine_system::arginfo_class_Swoole_Coroutine_System_dnsLookup, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"exec" => zim_swoole_coroutine_system_exec, &coroutine_system::arginfo_class_Swoole_Coroutine_System_exec, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"sleep" => zim_swoole_coroutine_system_sleep, &coroutine_system::arginfo_class_Swoole_Coroutine_System_sleep, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"getaddrinfo" => zim_swoole_coroutine_system_getaddrinfo, &coroutine_system::arginfo_class_Swoole_Coroutine_System_getaddrinfo, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"statvfs" => zim_swoole_coroutine_system_statvfs, &coroutine_system::arginfo_class_Swoole_Coroutine_System_statvfs, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"readFile" => zim_swoole_coroutine_system_readFile, &coroutine_system::arginfo_class_Swoole_Coroutine_System_readFile, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"writeFile" => zim_swoole_coroutine_system_writeFile, &coroutine_system::arginfo_class_Swoole_Coroutine_System_writeFile, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"wait" => zim_swoole_coroutine_system_wait, &coroutine_system::arginfo_class_Swoole_Coroutine_System_wait, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"waitPid" => zim_swoole_coroutine_system_waitPid, &coroutine_system::arginfo_class_Swoole_Coroutine_System_waitPid, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"waitSignal" => zim_swoole_coroutine_system_waitSignal, &coroutine_system::arginfo_class_Swoole_Coroutine_System_waitSignal, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
        c"waitEvent" => zim_swoole_coroutine_system_waitEvent, &coroutine_system::arginfo_class_Swoole_Coroutine_System_waitEvent, z::ZEND_ACC_PUBLIC | z::ZEND_ACC_STATIC;
    ];
}

/// MINIT: `Swoole\Coroutine\System` (`Co\System`), not
/// instantiable, and the `FILE_LOCK` constant.
/// # Errors
/// A registration bailed out.
pub fn php_swoole_coroutine_system_minit(minit: &Minit) -> Result<(), Bailout> {
    minit.register_static(&SYSTEM, c"Swoole\\Coroutine\\System", METHODS.table());
    if host::flag(host::SHORTNAME) {
        minit.alias(&SYSTEM, c"Co\\System")?;
    }
    minit.long_constant(c"FILE_LOCK", FILE_LOCK);
    Ok(())
}

/// `bytes` up to its first NUL, as a C string argument reads it.
fn until_nul(bytes: &[u8]) -> &[u8] {
    bytes.split(|&b| b == 0).next().unwrap_or(bytes)
}

/// `value`, or `INT_MAX` when it does not fit.
fn saturated(value: c_long) -> c_int {
    c_int::try_from(value).unwrap_or(c_int::MAX)
}

swoole_rs_zend::handlers! {
    zim_swoole_coroutine_system_sleep => sleep;
    zim_swoole_coroutine_system_readFile => read_file;
    zim_swoole_coroutine_system_writeFile => write_file;
    zif_swoole_coroutine_gethostbyname => gethostbyname;
    zif_swoole_clear_dns_cache => clear_dns_cache;
    zim_swoole_coroutine_system_getaddrinfo => getaddrinfo;
    zim_swoole_coroutine_system_statvfs => statvfs;
    zim_swoole_coroutine_system_exec => exec;
    zim_swoole_coroutine_system_wait => wait;
    zim_swoole_coroutine_system_waitPid => wait_pid;
    zim_swoole_coroutine_system_waitSignal => wait_signal;
    zim_swoole_coroutine_system_waitEvent => wait_event;
}

/// `sleep(float $seconds)`.
fn sleep(call: &Call) {
    let Ok(seconds) = call.arity(1, 1).and_then(|()| call.double(1, 0.0)) else {
        call.set_bool(false);
        return;
    };
    if seconds < TIMER_MIN_SEC {
        host::fatal_error(E_WARNING, c"Timer must be greater than or equal to 0.001");
        call.set_bool(false);
        return;
    }
    call.set_bool(system_sleep(seconds));
}

/// `zend_value_error(message)`, then false.
fn value_error(call: &Call, message: &CStr) {
    swoole_rs_zend::value_error(message);
    call.set_bool(false);
}

/// `readFile(string $filename, int $flag = 0)`.
fn read_file(call: &Call) {
    let parsed = call
        .arity(1, 2)
        .and_then(|()| Ok((call.path(1, b"")?, call.long(2, 0)?)));
    let Ok((path, flags)) = parsed else {
        call.set_bool(false);
        return;
    };
    if path.is_empty() {
        value_error(call, c"Filename cannot be empty");
        return;
    }
    let Ok(path) = CString::new(path) else {
        call.set_bool(false);
        return;
    };
    match swoole_rs_hooks::file_io::read_file(&path, flags & FILE_LOCK != 0) {
        Ok(content) => call.set_bytes(&content),
        Err(_) => call.set_bool(false),
    }
}

/// `writeFile(string $filename, string $fileContent, int $flags = 0)`.
fn write_file(call: &Call) {
    let parsed = call
        .arity(2, 3)
        .and_then(|()| Ok((call.path(1, b"")?, call.string(2, b"")?, call.long(3, 0)?)));
    let Ok((path, data, flags)) = parsed else {
        call.set_bool(false);
        return;
    };
    if path.is_empty() {
        value_error(call, c"Filename cannot be empty");
        return;
    }
    let mode = if flags & c_long::from(z::PHP_FILE_APPEND) != 0 {
        libc::O_APPEND
    } else {
        libc::O_TRUNC
    };
    let Ok(path) = CString::new(path) else {
        call.set_bool(false);
        return;
    };
    let written = swoole_rs_hooks::file_io::write_file(
        &path,
        data,
        flags & FILE_LOCK != 0,
        libc::O_NOFOLLOW | mode,
    );
    match written {
        Ok(written) => call.set_long(i64::try_from(written).unwrap_or(i64::MAX)),
        Err(_) => call.set_bool(false),
    }
}

fn family_ok(family: c_long) -> bool {
    family == AF_INET || family == c_long::from(libc::AF_INET6)
}

const AF_INET: c_long = libc::AF_INET as c_long;

/// `gethostbyname(string $domain, int $family = AF_INET, float $timeout = -1)`.
fn gethostbyname(call: &Call) {
    host::require_coroutine();
    let parsed = call.arity(1, 3).and_then(|()| {
        Ok((
            call.string(1, b"")?,
            call.long(2, AF_INET)?,
            call.double(3, -1.0)?,
        ))
    });
    let Ok((domain, family, timeout)) = parsed else {
        call.set_bool(false);
        return;
    };
    if domain.is_empty() {
        host::fatal_error(E_WARNING, c"domain name is empty");
        call.set_bool(false);
        return;
    }
    if !family_ok(family) {
        host::fatal_error(
            E_WARNING,
            c"unknown protocol family, must be AF_INET or AF_INET6",
        );
        call.set_bool(false);
        return;
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "System::gethostbyname's timeout, from PHP"
    )]
    let address = system_gethostbyname(domain, saturated(family), Deadline::from_timeout(timeout));
    if address.is_empty() {
        call.set_bool(false);
    } else {
        call.set_zstring(ZString::new(&address));
    }
}

/// `swoole_clear_dns_cache()`.
fn clear_dns_cache(_: &Call) {
    swoole_rs_hooks::dns_cache::swr_v1_hook_dns_cache_clear();
}

/// `getaddrinfo(string $domain, int $family = AF_INET, int $socktype = SOCK_STREAM,
/// int $protocol = IPPROTO_TCP, ?string $service = null, float $timeout = -1)`.
fn getaddrinfo(call: &Call) {
    let parsed = call.arity(1, 6).and_then(|()| {
        Ok((
            call.string(1, b"")?,
            call.long(2, AF_INET)?,
            call.long(3, c_long::from(libc::SOCK_STREAM))?,
            call.long(4, c_long::from(libc::IPPROTO_TCP))?,
            call.string(5, b"\0")?,
            call.double(6, -1.0)?,
        ))
    });
    let Ok((host_name, family, socktype, protocol, service, timeout)) = parsed else {
        call.set_bool(false);
        return;
    };
    if host_name.is_empty() {
        host::fatal_error(E_WARNING, c"hostname is empty");
        call.set_bool(false);
        return;
    }
    if !family_ok(family) {
        host::fatal_error(
            E_WARNING,
            c"unknown protocol family, must be AF_INET or AF_INET6",
        );
        call.set_bool(false);
        return;
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "System::getaddrinfo's timeout, from PHP"
    )]
    let addresses = system_getaddrinfo(
        until_nul(host_name),
        saturated(family),
        saturated(socktype),
        saturated(protocol),
        until_nul(service),
        Deadline::from_timeout(timeout),
    );
    if addresses.is_empty() {
        call.set_bool(false);
        return;
    }
    let mut list = OwnedArray::default();
    for address in &addresses {
        list.push_bytes(address);
    }
    call.set_owned(list.into_owned());
}

/// Upstream's `(long)` cast of each `statvfs` field.
fn field(value: impl Into<u64>) -> c_long {
    value.into().c_cast::<c_long>()
}

/// `statvfs(string $path)`.
fn statvfs(call: &Call) {
    let Ok(path) = call.arity(1, 1).and_then(|()| call.path(1, b"")) else {
        call.set_bool(false);
        return;
    };
    if path.is_empty() {
        value_error(call, c"Path cannot be empty");
        return;
    }
    // Zend rejects a path with a NUL in it.
    let path = CString::new(path).unwrap_or_default();
    let mut stat: libc::statvfs = swoole_rs_corebase::sys::zeroed();
    if swoole_coroutine_statvfs(path.as_c_str().into(), &mut stat) < 0 {
        call.set_bool(false);
        return;
    }
    call.set_array();
    let fields = [
        (c"bsize", field(stat.f_bsize)),
        (c"frsize", field(stat.f_frsize)),
        (c"blocks", field(stat.f_blocks)),
        (c"bfree", field(stat.f_bfree)),
        (c"bavail", field(stat.f_bavail)),
        (c"files", field(stat.f_files)),
        (c"ffree", field(stat.f_ffree)),
        (c"favail", field(stat.f_favail)),
        (c"fsid", field(stat.f_fsid)),
        (c"flag", field(stat.f_flag)),
        (c"namemax", field(stat.f_namemax)),
    ];
    for (name, value) in fields {
        call.add_assoc_long(name, value);
    }
}

/// `exec(string $command, bool $get_error_stream = false)`.
fn exec(call: &Call) {
    let parsed = call
        .arity(1, 2)
        .and_then(|()| Ok((call.zstr(1)?, call.bool(2, false)?)));
    let Ok((Some(command), errors)) = parsed else {
        call.set_bool(false);
        return;
    };
    if command.bytes().contains(&0) {
        call.argument_value_error(1, c"must not contain any null bytes");
        return;
    }
    let mut status = 0;
    let Some(output) = exec_into(command.c_str(), errors, &mut status) else {
        call.set_bool(false);
        return;
    };
    let mut result = OwnedArray::default();
    result.insert(b"code", Owned::long(libc::WEXITSTATUS(status).into()));
    result.insert(b"signal", Owned::long(libc::WTERMSIG(status).into()));
    result.insert(b"output", Owned::from(ZString::new(&output)));
    call.set_owned(result.into_owned());
}

/// `SW_MUST_BE_MAIN_THREAD_EX(RETURN_TRUE)`: with `SW_THREAD`, off the main
/// thread, the method sets the last error and returns true.
fn main_thread(call: &Call) -> bool {
    if host::flag(host::THREAD) && !host::flag(host::MAIN_THREAD) {
        host::set_last_error(SW_ERROR_OPERATION_NOT_SUPPORT);
        call.set_bool(true);
        return false;
    }
    true
}

/// `swoole_coroutine_system_wait`.
fn wait_for(call: &Call, pid: c_long, timeout: f64) {
    host::require_coroutine();
    let mut status = 0;
    let pid = c_long::from(if pid < 0 {
        system_wait(&mut status, timeout)
    } else {
        system_waitpid(pid.c_cast::<c_int>(), &mut status, 0, timeout)
    });
    if pid <= 0 {
        call.set_bool(false);
        return;
    }
    call.set_array();
    call.add_assoc_long(c"pid", pid);
    call.add_assoc_long(c"code", libc::WEXITSTATUS(status).into());
    call.add_assoc_long(c"signal", libc::WTERMSIG(status).into());
}

/// `wait(float $timeout = -1)`.
fn wait(call: &Call) {
    if !main_thread(call) {
        return;
    }
    let Ok(timeout) = call.arity(0, 1).and_then(|()| call.double(1, -1.0)) else {
        call.set_bool(false);
        return;
    };
    wait_for(call, -1, timeout);
}

/// `waitPid(int $pid, float $timeout = -1)`.
fn wait_pid(call: &Call) {
    if !main_thread(call) {
        return;
    }
    let parsed = call
        .arity(1, 2)
        .and_then(|()| Ok((call.long(1, 0)?, call.double(2, -1.0)?)));
    let Ok((pid, timeout)) = parsed else {
        call.set_bool(false);
        return;
    };
    if c_int::try_from(pid).is_err() {
        host::fatal_error(
            E_WARNING,
            swoole_rs_zend::message!("invalid pid[{pid}]").as_cstr(),
        );
        call.set_bool(false);
        return;
    }
    wait_for(call, pid, timeout);
}

/// `waitSignal(int|array $signals, float $timeout = -1)`.
fn wait_signal(call: &Call) {
    if !main_thread(call) {
        return;
    }
    let Ok(timeout) = call.arity(1, 2).and_then(|()| call.double(2, -1.0)) else {
        call.set_bool(false);
        return;
    };
    let Some(given) = call.value(1) else { return };
    let convert = |value: &swoole_rs_zend::Value| {
        let number = value.applied_long()?;
        if !swoole_rs_zend::host::exception().is_null() {
            return None;
        }
        if !swoole_rs_corebase::process::signal::swoole_signal_is_valid(number) {
            host::fatal_error(E_WARNING, c"Invalid signal in the given list");
            call.set_bool(false);
            return None;
        }
        Some(number)
    };
    let signals = if let Some(array) = given.array() {
        let Some(list) = array
            .entries()
            .map(|(_, item)| convert(item))
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        if list.is_empty() {
            call.argument_value_error(1, c"must not be empty");
            return;
        }
        list
    } else {
        let Some(number) = convert(given) else { return };
        vec![number]
    };
    // Not dropped while the coroutine waits, so no frame here owns a drop if a
    // fatal error ends the wait.
    let signals = std::mem::ManuallyDrop::new(signals);
    let signo = swoole_rs_hooks::wait_signal::system_wait_signal(&signals, timeout);
    drop(std::mem::ManuallyDrop::into_inner(signals));
    if let Ok(signo) = signo {
        call.set_long(signo.into());
        return;
    }
    let error = last_error();
    if error == libc::EBUSY {
        host::fatal_error(
            E_WARNING,
            c"Unable to wait signal, async signal listener has been registered",
        );
    } else if error == libc::EINVAL {
        host::fatal_error(E_WARNING, c"Invalid signal in the given list");
    }
    swoole_rs_corebase::sys::set_errno(last_error());
    call.set_bool(false);
}

/// `waitEvent(mixed $socket, int $events = SWOOLE_EVENT_READ, float $timeout = -1)`.
fn wait_event(call: &Call) {
    let parsed = call.arity(1, 3).and_then(|()| {
        Ok((
            call.long(2, c_long::from(Events::READ.bits()))?,
            call.double(3, -1.0)?,
        ))
    });
    let Ok((events, timeout)) = parsed else {
        call.set_bool(false);
        return;
    };
    let Some(fd) = swoole_rs_phpswoole::convert_to_fd(call.value(1)) else {
        host::fatal_error(E_WARNING, c"unknown fd type");
        call.set_bool(false);
        return;
    };
    match swoole_rs_hooks::wait_event::wait_event(
        fd,
        Events::from_bits(events.c_cast::<c_int>()),
        timeout,
    ) {
        Ok(fired) => call.set_long(fired.bits().into()),
        Err(_) => call.set_bool(false),
    }
}
