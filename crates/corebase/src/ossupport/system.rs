// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/os/base.cc (Swoole contributors).
//! Upstream `src/os/base.cc`, under its C++ symbols: the
//! root check, user/group/chroot isolation, parent-death signal, CPU
//! affinity, native thread id and thread names. Logs name the function as
//! upstream's `__SW_FUNC__` did.
use crate::lent::{Count, In, lend_in};
use crate::log;
use crate::sys::Text;
use libc::{c_int, c_long};
use std::ffi::CStr;

// Text lends a terminated string. The group slice and count come from the same loan.
unsafe extern "C" {
    safe fn geteuid() -> libc::uid_t;
    safe fn initgroups(user: Text<'_>, gid: libc::gid_t) -> c_int;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    safe fn setgroups<'id>(count: Count<'id>, groups: In<'id, libc::gid_t>) -> c_int;
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    safe fn setgroups<'id>(count: Count<'id, c_int>, groups: In<'id, libc::gid_t>) -> c_int;
    safe fn setgid(gid: libc::gid_t) -> c_int;
    safe fn setuid(uid: libc::uid_t) -> c_int;
    #[link_name = "pthread_self"]
    safe fn libc_pthread_self() -> libc::pthread_t;
    /// The calling thread's kernel id.
    #[cfg(target_os = "freebsd")]
    safe fn pthread_getthreadid_np() -> c_int;
    #[cfg(target_os = "openbsd")]
    safe fn getthrid() -> libc::pid_t;
    #[cfg(target_os = "netbsd")]
    safe fn _lwp_self() -> libc::lwpid_t;
    /// Darwin's: names the calling thread, reading `name` up to its NUL.
    #[cfg(target_vendor = "apple")]
    safe fn pthread_setname_np(name: Text<'_>) -> c_int;
    /// Elsewhere: names a live thread, reading `name` up to its NUL; a name too long
    /// is refused with an error number.
    #[cfg(not(target_vendor = "apple"))]
    #[link_name = "pthread_setname_np"]
    safe fn pthread_setname(thread: CurrentThread, name: Text<'_>) -> c_int;
    /// Stores a live thread's policy and parameters: 0 or an error number.
    safe fn pthread_getschedparam(
        thread: CurrentThread,
        policy: &mut c_int,
        param: &mut libc::sched_param,
    ) -> c_int;
    /// Sets a live thread's policy and parameters: 0 or an error number; a policy or
    /// priority the thread can't take is one.
    safe fn pthread_setschedparam(
        thread: CurrentThread,
        policy: c_int,
        param: &libc::sched_param,
    ) -> c_int;
}

#[must_use]
pub fn swr_v1_os_is_root_user() -> bool {
    geteuid() == 0
}

/// The first step that stopped worker initialization.
#[derive(Debug, PartialEq, Eq)]
enum IsolationStep {
    UserLookup,
    GroupLookup,
    Initgroups(libc::gid_t),
    Setgroups,
    Chroot,
    Chdir,
    Setgid(libc::gid_t),
    Setuid(libc::uid_t),
}

fn isolate(group: &CStr, user: &CStr, root: &CStr) -> Result<(), IsolationStep> {
    use IsolationStep::{
        Chdir, Chroot, GroupLookup, Initgroups, Setgid, Setgroups, Setuid, UserLookup,
    };

    // Resolve the account and supplementary groups before changing the root.
    let account = if user.is_empty() {
        None
    } else {
        Some(crate::sys::user_ids(user).ok_or(UserLookup)?)
    };
    let group_id = if group.is_empty() {
        account.map(|(_, gid)| gid)
    } else {
        Some(crate::sys::group_id(group).ok_or(GroupLookup)?)
    };
    if let Some(gid) = group_id {
        if account.is_some() {
            if initgroups(user.into(), gid) < 0 {
                return Err(Initgroups(gid));
            }
        } else if lend_in(&[gid], |groups, count| setgroups(count, groups)) < 0 {
            return Err(Setgroups);
        }
    }
    if !root.is_empty() {
        crate::sys::chroot(root).map_err(|_| Chroot)?;
        crate::sys::chdir(c"/").map_err(|_| Chdir)?;
    }
    if let Some(gid) = group_id
        && setgid(gid) < 0
    {
        return Err(Setgid(gid));
    }
    if let Some((uid, _)) = account
        && setuid(uid) < 0
    {
        return Err(Setuid(uid));
    }
    Ok(())
}

/// `swoole_set_isolation` returns whether the process can start its worker.
#[must_use]
pub fn set_isolation(group: &CStr, user: &CStr, root: &CStr) -> bool {
    let Err(step) = isolate(group, user, root) else {
        return true;
    };
    let error = crate::sys::errno();
    let origin = c"swoole_set_isolation";
    let warn = |message: std::fmt::Arguments<'_>| log::sys_warning_errno(error, origin, message);
    match step {
        IsolationStep::UserLookup | IsolationStep::GroupLookup => {
            let (call, name) = if step == IsolationStep::UserLookup {
                ("getpwnam", user)
            } else {
                ("getgrnam", group)
            };
            log::error_log(
                log::LogLevel::SW_LOG_WARNING,
                error,
                origin,
                format_args!(
                    "{call}('{}') failed: {}",
                    name.to_string_lossy(),
                    crate::sys::strerror(error)
                ),
            );
        }
        IsolationStep::Initgroups(gid) => warn(format_args!(
            "initgroups('{}', {gid}) failed",
            user.to_string_lossy()
        )),
        IsolationStep::Setgroups => warn(format_args!("setgroups() failed")),
        IsolationStep::Setgid(gid) => warn(format_args!("setgid({gid}) failed")),
        IsolationStep::Setuid(uid) => warn(format_args!("setuid({uid}) failed")),
        IsolationStep::Chdir => warn(format_args!(
            "chdir('/') failed after chroot('{}')",
            root.to_string_lossy()
        )),
        IsolationStep::Chroot => warn(format_args!("chroot('{}') failed", root.to_string_lossy())),
    }
    false
}

/// `swoole_set_process_death_signal`: Linux `PR_SET_PDEATHSIG`, FreeBSD
/// `PROC_PDEATHSIG_CTL`, a no-op elsewhere.
pub fn swr_v1_os_set_process_death_signal(signal: c_int) {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        /// `PR_SET_PDEATHSIG`, the only option this `prctl` takes.
        #[repr(transparent)]
        struct DeathSignal(c_int);
        // `prctl(PR_SET_PDEATHSIG, signal)` reads the signal number by value and
        // no other argument.
        unsafe extern "C" {
            #[link_name = "prctl"]
            safe fn set_death_signal(option: DeathSignal, ...) -> c_int;
        }
        set_death_signal(
            DeathSignal(libc::PR_SET_PDEATHSIG),
            libc::c_ulong::from(signal.unsigned_abs()),
        );
    }
    #[cfg(target_os = "freebsd")]
    {
        /// `PROC_PDEATHSIG_CTL`, the only command this `procctl` takes.
        #[repr(transparent)]
        struct DeathSignal(c_int);
        // `procctl(P_PID, id, PROC_PDEATHSIG_CTL, &signal)` reads one int through
        // the pointer.
        unsafe extern "C" {
            #[link_name = "procctl"]
            safe fn set_death_signal(
                kind: libc::idtype_t,
                id: libc::id_t,
                command: DeathSignal,
                signal: &mut c_int,
            ) -> c_int;
        }
        let mut signal = signal;
        set_death_signal(
            libc::P_PID,
            0,
            DeathSignal(libc::PROC_PDEATHSIG_CTL),
            &mut signal,
        );
    }
    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "freebsd")))]
    let _ = signal;
}

/// `swoole_thread_get_native_id`: the kernel's id for the calling thread.
#[must_use]
pub fn swr_v1_os_thread_native_id() -> c_long {
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    {
        crate::sys::gettid()
    }
    #[cfg(target_os = "freebsd")]
    {
        c_long::from(pthread_getthreadid_np())
    }
    #[cfg(target_os = "openbsd")]
    {
        c_long::from(getthrid())
    }
    #[cfg(target_os = "netbsd")]
    {
        c_long::from(_lwp_self())
    }
}

/// `pthread_self()`: the calling thread.
#[must_use]
pub fn pthread_self() -> libc::pthread_t {
    libc_pthread_self()
}

/// The calling thread's `pthread_t`, which names a live thread wherever the handle is:
/// only [`CurrentThread::get`] makes one, on the thread it names, and the handle can't
/// leave that thread (it is neither `Send` nor `Sync`). So a `pthread_*` call that
/// takes one meets its "a live thread" precondition, and can be declared `safe`.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct CurrentThread(libc::pthread_t, std::marker::PhantomData<*const ()>);

impl CurrentThread {
    /// The calling thread.
    #[must_use]
    pub fn get() -> Self {
        Self(libc_pthread_self(), std::marker::PhantomData)
    }

    /// `pthread_getschedparam`: whether it filled `policy` and `param`.
    #[must_use]
    pub fn get_sched(self, policy: &mut c_int, param: &mut libc::sched_param) -> bool {
        pthread_getschedparam(self, policy, param) == 0
    }

    /// `pthread_setschedparam`: whether the thread took `policy` and `param`.
    #[must_use]
    pub fn set_sched(self, policy: c_int, param: &libc::sched_param) -> bool {
        pthread_setschedparam(self, policy, param) == 0
    }
}

/// `swoole_thread_set_name(name)` for the calling thread; false after a pthread error,
/// which becomes the last error (`check_pthread_return_value`).
#[must_use]
pub fn thread_set_name(name: &CStr) -> bool {
    #[cfg(target_vendor = "apple")]
    let rc = pthread_setname_np(name.into());
    #[cfg(not(target_vendor = "apple"))]
    let rc = pthread_setname(CurrentThread::get(), name.into());
    pthread_ok(rc)
}

/// `check_pthread_return_value`: a pthread error becomes the last error.
fn pthread_ok(rc: c_int) -> bool {
    if rc != 0 {
        crate::log::set_last_error(rc);
    }
    rc == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `swoole_thread_get_name(buf, len)` for the calling thread, which only these tests
    /// call: its NUL-terminated name in `buf`; false after a pthread error, which becomes
    /// the last error.
    fn thread_get_name(buf: &mut [u8]) -> bool {
        #[cfg(target_os = "android")]
        {
            // Upstream's Android shim: bionic lacks pthread_getname_np before API 26.
            let name = format!("thread-{}", pthread_self());
            let room = buf.len().saturating_sub(1);
            for (to, &from) in buf
                .iter_mut()
                .zip(name.as_bytes().iter().take(room).chain(&[0]))
            {
                *to = from;
            }
            true
        }
        #[cfg(not(target_os = "android"))]
        {
            let thread = pthread_self();
            // SAFETY: `buf` is `buf.len()` writable bytes; the calling thread is live.
            let rc =
                unsafe { libc::pthread_getname_np(thread, buf.as_mut_ptr().cast(), buf.len()) };
            pthread_ok(rc)
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no getgrnam")]
    fn isolation_reports_unknown_names_and_skips_empty_steps() {
        let missing = c"swr-no-such-name";
        assert_eq!(isolate(c"", c"", c""), Ok(()));
        assert_eq!(
            isolate(missing, missing, c""),
            Err(IsolationStep::UserLookup)
        );
        assert_eq!(isolate(missing, c"", c""), Err(IsolationStep::GroupLookup));
    }

    #[test]
    fn identity_matches_the_process() {
        assert_eq!(
            swr_v1_os_is_root_user(),
            unsafe { libc::geteuid() } == 0,
            "euid zero"
        );
        assert!(swr_v1_os_thread_native_id() > 0, "a kernel thread id");
        let other = std::thread::spawn(swr_v1_os_thread_native_id)
            .join()
            .unwrap_or_default();
        assert_ne!(other, swr_v1_os_thread_native_id(), "per thread");
    }

    #[test]
    fn thread_names_round_trip() {
        std::thread::spawn(|| {
            assert!(thread_set_name(c"swr-worker"), "set");
            let mut buf = [0u8; 32];
            assert!(thread_get_name(&mut buf), "get");
            let name = CStr::from_bytes_until_nul(&buf).unwrap_or_default();
            assert_eq!(name, c"swr-worker", "same name");
        })
        .join()
        .unwrap_or_else(|_| unreachable!());
    }

    /// Upstream's `os.thread_name`. Linux, as core-tests: its 15-byte name limit is
    /// what makes the second name fail.
    #[cfg(target_os = "linux")]
    #[test]
    fn os_thread_name() {
        std::thread::spawn(|| {
            let mut new_name = [0u8; 512];
            let thread_name = c"sw-core-tests";
            assert!(thread_set_name(thread_name));
            assert!(thread_get_name(&mut new_name));
            assert_eq!(
                thread_name,
                CStr::from_bytes_until_nul(&new_name).unwrap_or_default()
            );
            assert!(!thread_set_name(c"swoole-core-tests-max-size-is-16"));
            assert_eq!(log::last_error(), libc::ERANGE);
        })
        .join()
        .unwrap_or_else(|_| panic!("the thread's assertions failed"));
    }

    /// Upstream's `os.cpu_affinity`. `swoole_set_cpu_affinity` and `swoole_get_cpu_affinity`
    /// left the build (Rust pins workers in `corebase::process` `affinity.rs`), so the set and
    /// the gets are their bodies, `sched_setaffinity(getpid())` and
    /// `sched_getaffinity(getpid())`, as `CpuSet` makes them.
    #[cfg(target_os = "linux")]
    #[test]
    #[cfg_attr(miri, ignore = "Miri can't spawn a process")]
    fn os_cpu_affinity() {
        use crate::ossupport::{CpuSet, available_cpu};
        run_alone("os_cpu_affinity", || {
            let pid = crate::sys::getpid();
            let mut original = CpuSet::empty();
            assert!(original.get_process(pid));
            let cpu = original.cpus().last().expect("nonempty affinity");
            crate::swr_v1_core_init();
            let counts = || (crate::swr_v1_core_cpu_num(), crate::cpu_num_for_limits());
            let startup = counts();

            let mut selected = CpuSet::empty();
            selected.insert(cpu);
            assert!(selected.set_process(pid));
            let mut actual = CpuSet::empty();
            let read = actual.get_process(pid);
            let available = available_cpu().0;
            let pinned = counts();
            assert!(original.set_process(pid));

            assert!(read);
            for i in 0..CpuSet::SIZE {
                assert_eq!(actual.contains(i), i == cpu, "cpu {i}");
            }
            assert_eq!(available, 1);
            assert_eq!(pinned, startup);
        });
    }

    /// Upstream's `os.set_isolation`.
    #[test]
    #[cfg_attr(miri, ignore = "Miri can't spawn a process")]
    fn os_set_isolation() {
        run_alone("os_set_isolation", || {
            assert!(set_isolation(c"", c"", c""));
            let missing =
                std::ffi::CString::new(format!("swoole-isolation-missing-{}", std::process::id()))
                    .unwrap();
            assert!(!set_isolation(&missing, c"", c""));
            assert!(!set_isolation(c"", &missing, c""));
            let mut path = *b"/tmp/swr-worker-XXXXXX\0";
            let file = crate::ossupport::TempFile::create(&mut path).unwrap();
            assert!(!set_isolation(c"", c"", file.path()));
        });
    }

    /// Process settings must not affect other tests. Re-execute the test binary
    /// so the child starts without locks held by other harness threads.
    fn run_alone(name: &str, test: impl FnOnce()) {
        const CHILD: &str = "SWR_OS_TEST_CHILD";
        if std::env::var(CHILD).as_deref() == Ok(name) {
            return test();
        }
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(format!("ossupport::system::tests::{name}"))
            .env(CHILD, name)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&child.stdout);
        assert!(
            child.status.success() && stdout.contains("1 passed"),
            "{}\n{stdout}\n{}",
            child.status,
            String::from_utf8_lossy(&child.stderr)
        );
    }
}
