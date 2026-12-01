// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.3.0 core-tests/src/core/base.cpp (Swoole contributors).
//! v6.3.0 core-tests/src/core/base.cpp's interrupted Atomic futex waits.
#![cfg(target_os = "linux")]

use std::os::unix::thread::JoinHandleExt;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use swoole_rs_corebase::{locks, timer::Deadline};

static SERIAL: Mutex<()> = Mutex::new(());
static SIGNALS: AtomicU32 = AtomicU32::new(0);
static HOLD: AtomicBool = AtomicBool::new(false);

extern "C" fn signal(_: libc::c_int) {
    SIGNALS.fetch_add(1, SeqCst);
    while HOLD.load(SeqCst) {
        std::hint::spin_loop();
    }
}

struct SignalGuard(libc::sigaction);

impl SignalGuard {
    fn install() -> Self {
        SIGNALS.store(0, SeqCst);
        HOLD.store(false, SeqCst);
        // SAFETY: initialized sigaction records; the handler uses only lock-free atomics.
        unsafe {
            let mut old = std::mem::zeroed();
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = signal as *const () as usize;
            libc::sigemptyset(&raw mut action.sa_mask);
            assert_eq!(
                libc::sigaction(libc::SIGUSR1, &raw const action, &raw mut old),
                0,
                "install the signal handler"
            );
            Self(old)
        }
    }
}

impl Drop for SignalGuard {
    fn drop(&mut self) {
        HOLD.store(false, SeqCst);
        // SAFETY: the saved action is restored after the waiter has joined.
        assert_eq!(
            unsafe { libc::sigaction(libc::SIGUSR1, &raw const self.0, std::ptr::null_mut()) },
            0,
            "restore the previous signal handler"
        );
    }
}

fn until(mut predicate: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while !predicate() {
        if Instant::now() >= end {
            return false;
        }
        thread::sleep(Duration::from_millis(1));
    }
    true
}

struct State {
    word: AtomicU32,
    tid: AtomicI32,
    done: AtomicBool,
    begin: OnceLock<Instant>,
}

struct Waiter {
    state: Arc<State>,
    thread: Option<JoinHandle<(bool, Option<i32>)>>,
}

#[expect(
    clippy::expect_used,
    reason = "test setup and join failures must fail the waiter harness"
)]
impl Waiter {
    fn new(timeout: f64, value: u32) -> Self {
        let state = Arc::new(State {
            word: AtomicU32::new(value),
            tid: AtomicI32::new(0),
            done: AtomicBool::new(false),
            begin: OnceLock::new(),
        });
        let shared = state.clone();
        let thread = thread::spawn(move || {
            shared
                .begin
                .set(Instant::now())
                .expect("the waiter starts once");
            // SAFETY: gettid takes no arguments and returns this thread's ID.
            let tid = i32::try_from(unsafe { libc::syscall(libc::SYS_gettid) })
                .expect("gettid returns a pid_t");
            shared.tid.store(tid, SeqCst);
            #[expect(
                clippy::disallowed_methods,
                reason = "upstream's explicit timed and untimed wait inputs"
            )]
            let deadline = Deadline::from_futex_timeout(timeout);
            let result = locks::wait(&shared.word, deadline);
            let error = std::io::Error::last_os_error().raw_os_error();
            shared.done.store(true, SeqCst);
            (result, error)
        });
        Self {
            state,
            thread: Some(thread),
        }
    }

    fn blocked(&self) -> bool {
        let tid = self.state.tid.load(SeqCst);
        let Ok(status) = std::fs::read_to_string(format!("/proc/self/task/{tid}/syscall")) else {
            return false;
        };
        let mut fields = status.split_whitespace();
        let syscall = fields.next().and_then(|field| field.parse::<i64>().ok());
        let mut hex = || {
            fields
                .next()
                .and_then(|field| usize::from_str_radix(field.trim_start_matches("0x"), 16).ok())
        };
        let address = hex();
        let operation = hex();
        syscall == Some(libc::SYS_futex)
            && address == Some(self.state.word.as_ptr() as usize)
            && operation.is_some_and(|operation| operation.trailing_zeros() >= 7)
    }

    fn wait_until_blocked(&self) -> bool {
        until(|| self.state.done.load(SeqCst) || self.blocked()) && !self.state.done.load(SeqCst)
    }

    fn interrupt(&self) {
        let expected = SIGNALS.load(SeqCst) + 1;
        HOLD.store(true, SeqCst);
        let thread = self
            .thread
            .as_ref()
            .expect("waiter not yet joined")
            .as_pthread_t();
        // SAFETY: this test's live waiter; SignalGuard installed the handler.
        assert_eq!(
            unsafe { libc::pthread_kill(thread, libc::SIGUSR1) },
            0,
            "signal the live waiter"
        );
        assert!(
            until(|| SIGNALS.load(SeqCst) >= expected),
            "the handler entered"
        );
    }

    fn join(&mut self) -> (bool, Option<i32>) {
        self.thread
            .take()
            .expect("waiter not yet joined")
            .join()
            .expect("waiter completed")
    }
}

#[expect(
    clippy::expect_used,
    reason = "cleanup must expose a waiter thread that panicked"
)]
impl Drop for Waiter {
    fn drop(&mut self) {
        HOLD.store(false, SeqCst);
        if let Some(thread) = self.thread.take() {
            self.state.word.store(0, SeqCst);
            _ = locks::wakeup(&self.state.word, 1);
            thread.join().expect("cleanup releases the waiter");
        }
    }
}

fn interrupted(timeout: f64) {
    let _signal = SignalGuard::install();
    let mut waiter = Waiter::new(timeout, 0);
    assert!(waiter.wait_until_blocked(), "waiter reached FUTEX_WAIT");
    waiter.interrupt();
    assert!(
        !waiter.state.done.load(SeqCst),
        "the handler still holds the waiter"
    );
    HOLD.store(false, SeqCst);
    assert!(
        waiter.wait_until_blocked(),
        "interruption must retry the wait"
    );
    assert_eq!(
        locks::wakeup(&waiter.state.word, 1),
        Some(1),
        "one blocked waiter woke"
    );
    assert!(waiter.join().0, "wait consumed its wakeup token");
    assert_eq!(SIGNALS.load(SeqCst), 1, "one interruption");
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot deliver signals or inspect /proc syscalls")]
fn futex_interrupted() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    interrupted(5.0);
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot deliver signals or inspect /proc syscalls")]
fn futex_interrupted_without_timeout() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    interrupted(0.0);
    interrupted(-1.0);
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot deliver signals or inspect /proc syscalls")]
fn futex_interrupted_timeout_budget() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let _signal = SignalGuard::install();
    let mut waiter = Waiter::new(0.5, 0);
    for index in 0..3 {
        assert!(waiter.wait_until_blocked());
        waiter.interrupt();
        if index < 2 {
            HOLD.store(false, SeqCst);
        }
    }
    let end = *waiter.state.begin.get().unwrap() + Duration::from_millis(510);
    thread::sleep(end.saturating_duration_since(Instant::now()));
    HOLD.store(false, SeqCst);
    assert!(until(|| waiter.state.done.load(SeqCst) || waiter.blocked()));
    assert!(
        waiter.state.done.load(SeqCst),
        "the original deadline already passed"
    );
    assert_eq!(waiter.join(), (false, Some(libc::ETIMEDOUT)));
    assert_eq!(SIGNALS.load(SeqCst), 3);
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot perform the Linux futex syscall")]
fn futex_wait_nonzero() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    for timeout in [3.0, 0.0, -1.0] {
        let mut waiter = Waiter::new(timeout, 2);
        assert!(until(|| waiter.state.done.load(SeqCst)));
        assert_eq!(waiter.join(), (false, Some(libc::EAGAIN)));
        assert_eq!(waiter.state.word.load(SeqCst), 2);
    }
}

#[test]
#[cfg_attr(miri, ignore = "Miri cannot deliver signals or inspect /proc syscalls")]
fn a_wakeup_during_an_interrupt_survives_the_deadline() {
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let _signal = SignalGuard::install();
    let mut waiter = Waiter::new(0.5, 0);
    assert!(waiter.wait_until_blocked());
    waiter.interrupt();
    assert_eq!(locks::wakeup(&waiter.state.word, 1), Some(0));
    let end = *waiter.state.begin.get().unwrap() + Duration::from_millis(510);
    thread::sleep(end.saturating_duration_since(Instant::now()));
    HOLD.store(false, SeqCst);
    assert!(until(|| waiter.state.done.load(SeqCst)));
    assert!(
        waiter.join().0,
        "a published token wins before checking the deadline"
    );
    assert_eq!(waiter.state.word.load(SeqCst), 0);
}
