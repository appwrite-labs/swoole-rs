//! Upstream's `swoole::Thread`: a pthread started with every signal blocked, as
//! upstream's `Thread::start` does, and the exit status its body reports. Thread
//! mode keeps one per worker slot, shared with the PHP thread that runs on it.
use std::ffi::{c_int, c_void};
use std::ptr;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// PHP threads running, the main thread included.
static THREADS: AtomicUsize = AtomicUsize::new(1);

/// One PHP thread reserved in [`THREADS`]. Its creator owns the reservation
/// before starting the OS thread, then transfers it to that thread.
#[must_use = "dropping the reservation removes the active thread"]
pub struct ActiveThread(());

impl ActiveThread {
    /// Reserve before starting a PHP thread, including a server worker.
    pub fn reserve() -> Self {
        THREADS.fetch_add(1, Ordering::SeqCst);
        Self(())
    }
}

impl Drop for ActiveThread {
    fn drop(&mut self) {
        THREADS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// `sw_active_thread_count()`: the PHP threads running.
#[must_use]
pub fn sw_active_thread_count() -> usize {
    THREADS.load(Ordering::SeqCst)
}

/// A thread's body, run once on it.
type Body = Box<dyn FnOnce(Fresh) + Send>;

/// Proof that the running thread is one [`Thread::start`] made, which nothing has
/// yet entered PHP on: `start` hands one to the body, and entering PHP on a thread
/// (crates/phpthread's `run`) takes it. Neither `Clone` nor `Send`, so a thread
/// enters PHP once at most, and only the thread it was made for.
pub struct Fresh(core::marker::PhantomData<*mut ()>);

/// A started thread's handle, until it is joined or detached. Only `start` makes one,
/// from the thread `pthread_create` started, and `pthread_join` and `pthread_detach`
/// take it by value, so a joinable thread's handle (live until then) goes to at most
/// one of them, once.
#[repr(transparent)]
struct Handle(libc::pthread_t);

#[expect(
    improper_ctypes,
    reason = "a pointer to a boxed body is one thin pointer, which C passes on as the \
              `void *` it was given and never reads"
)]
unsafe extern "C" {
    /// Waits for the handle's thread to end, discarding its result: 0 or an error number.
    safe fn pthread_join(thread: Handle, result: Option<&mut *mut c_void>) -> c_int;
    /// Lets the handle's thread run on unjoined: 0 or an error number.
    safe fn pthread_detach(thread: Handle) -> c_int;
    /// Starts a thread running `start(arg)`, with default attributes for none: 0 or an
    /// error number. A `Box<Body>` parameter is ABI-compatible with the `void *` it is
    /// passed, which is always `arg`.
    fn pthread_create(
        thread: &mut libc::pthread_t,
        attributes: Option<&libc::pthread_attr_t>,
        start: extern "C" fn(Box<Body>) -> *mut c_void,
        arg: *mut Body,
    ) -> c_int;
}

#[derive(Default)]
pub struct Thread {
    handle: Mutex<Option<Handle>>,
    exit_status: AtomicI32,
}

/// The thread's start routine: `start` hands it the boxed body, which it owns.
extern "C" fn entry(body: Box<Body>) -> *mut c_void {
    body(Fresh(core::marker::PhantomData));
    ptr::null_mut()
}

impl Thread {
    fn handle(&self) -> std::sync::MutexGuard<'_, Option<Handle>> {
        self.handle.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `start(fn)`: runs `body` on a new pthread with default attributes, which
    /// inherits a fully blocked signal mask, handing it the thread's [`Fresh`]. A thread already started and not yet
    /// joined was `std::terminate()`; so it is here.
    ///
    /// # Errors
    /// `pthread_create`'s error; nothing started.
    pub fn start(&self, body: impl FnOnce(Fresh) + Send + 'static) -> Result<(), c_int> {
        let mut handle = self.handle();
        if handle.is_some() {
            crate::fatal("a thread started twice");
        }
        let body: *mut Body = Box::into_raw(Box::new(Box::new(body)));
        let mut thread: libc::pthread_t = crate::sys::zeroed();
        let code = crate::with_signals_blocked(|| {
            // SAFETY: a live box, which `entry` owns once the thread starts.
            unsafe { pthread_create(&mut thread, None, entry, body) }
        });
        if code != 0 {
            // SAFETY: no thread started, so the box is still ours.
            drop(unsafe { Box::from_raw(body) });
            return Err(code);
        }
        *handle = Some(Handle(thread));
        Ok(())
    }

    /// The started thread's `pthread_t`, until it is joined or detached.
    pub fn id(&self) -> Option<libc::pthread_t> {
        self.handle().as_ref().map(|handle| handle.0)
    }

    /// `detach()`: the thread runs on unjoined. False when there is none.
    pub fn detach(&self) -> bool {
        let Some(handle) = self.handle().take() else {
            return false;
        };
        pthread_detach(handle);
        true
    }

    /// `joinable()`: started and not yet joined.
    pub fn joinable(&self) -> bool {
        self.handle().is_some()
    }

    /// `join()`: waits for the thread to end.
    ///
    /// # Errors
    /// `EINVAL` when there is no thread to join, or `pthread_join`'s error.
    pub fn join(&self) -> Result<(), c_int> {
        let Some(handle) = self.handle().take() else {
            return Err(libc::EINVAL);
        };
        match pthread_join(handle, None) {
            0 => Ok(()),
            code => Err(code),
        }
    }

    /// `enter()`: the body began; its exit status is 0 until it reports one.
    pub fn enter(&self) {
        self.exit_status.store(0, Ordering::Release);
    }

    /// `exit(status)`: the body's exit status.
    pub fn exit(&self, status: c_int) {
        self.exit_status.store(status, Ordering::Release);
    }

    /// `get_exit_status()`.
    pub fn exit_status(&self) -> c_int {
        self.exit_status.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no sigfillset")]
    fn a_thread_is_joinable_until_joined_and_keeps_its_exit_status() {
        let thread = Arc::new(Thread::default());
        assert!(!thread.joinable());
        assert_eq!(thread.join(), Err(libc::EINVAL));
        let release = Arc::new(AtomicBool::new(false));
        let (body_thread, body_release) = (Arc::clone(&thread), Arc::clone(&release));
        thread
            .start(move |_| {
                body_thread.enter();
                while !body_release.load(Ordering::Acquire) {
                    std::thread::yield_now();
                }
                body_thread.exit(37);
            })
            .unwrap();
        assert!(thread.joinable());
        release.store(true, Ordering::Release);
        assert_eq!(thread.join(), Ok(()));
        assert!(!thread.joinable());
        assert_eq!(thread.exit_status(), 37);
        assert_eq!(thread.join(), Err(libc::EINVAL));
    }

    /// core-tests/src/os/thread.cpp `TEST(thread, start_with_signals_blocked)`, each
    /// case in a new thread rather than a forked child: the mask and the flag are per
    /// thread.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no sigaddset")]
    fn start_with_signals_blocked() {
        use crate::signal_mask::tests::{current, only, same};
        for already_blocked in [false, true] {
            std::thread::spawn(move || unsafe {
                only(libc::SIGUSR1);
                if already_blocked {
                    crate::signal_block_all();
                }
                let expected = current();
                let inherited = Arc::new(Mutex::new(None));
                let slot = Arc::clone(&inherited);
                let thread = Thread::default();
                thread
                    .start(move |_| *slot.lock().unwrap() = Some(current()))
                    .unwrap();
                assert_eq!(thread.join(), Ok(()));
                let inherited = inherited.lock().unwrap().unwrap();
                for signo in [libc::SIGCHLD, libc::SIGUSR1, libc::SIGTERM] {
                    assert_eq!(
                        libc::sigismember(&raw const inherited, signo),
                        1,
                        "already_blocked={already_blocked}"
                    );
                }
                assert_eq!(crate::signal_blocking_all(), already_blocked);
                assert!(
                    same(expected, current()),
                    "already_blocked={already_blocked}"
                );
            })
            .join()
            .unwrap();
        }
    }
}
