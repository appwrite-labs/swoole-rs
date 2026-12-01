//! `network::Socket`'s blocking calls as whole operations: `wait_for`'s loop
//! (prepare, retry classification, the ENOBUFS backoff, poll and timeout) and each
//! `*_sync` method's progress rule. Native code performs each I/O call, keeping its
//! counters and TLS, and reads the socket's bitfields, through [`SyncEffects`].
use crate::CCast;
use std::os::raw::c_int;
use std::time::{Duration, Instant};

/// How a blocking call advances through its bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncMode {
    /// `send`: everything, retrying short writes.
    Send,
    /// `recv`: once, or everything under `MSG_WAITALL` (cleared for each call).
    Recv,
    /// `read`/`write`/`writev`/`sendto`/`recvfrom`: one call that moves bytes.
    Once,
    /// `sendfile`: until `length` bytes are sent; a zero return is an error.
    Sendfile,
}

/// What a blocking call needs from its `Socket` (`corebase::tls`'s `upstream.rs`).
pub trait SyncEffects {
    /// The socket's descriptor (asked for each wait, as upstream's `wait_event`
    /// reads it) and `dont_restart`.
    fn fd(&self) -> c_int;
    fn dont_restart(&self) -> bool;
    /// `set_nonblock` when blocking and `ssl_clear_error` when TLS.
    fn prepare(&self);
    /// `what_event_want(event)` as poll bits.
    fn events(&self, event: crate::reactor::Events) -> i16;
    /// One I/O call on the bytes the call has left: how many it moved, or None with
    /// errno set.
    fn io(&mut self, flags: c_int) -> Option<usize>;
    /// Steps past the `moved` bytes the last call moved: whether any are left.
    fn advance(&mut self, moved: usize) -> bool;
    /// `catch_error(error)` over the socket's `kernel_nobufs`, which it sets on ENOBUFS.
    fn catch_error(&self, error: c_int) -> crate::reactor::Caught;
    /// `has_kernel_nobufs()`: reads and clears the flag.
    fn take_nobufs(&self) -> bool;
    /// `swoole_set_last_error`.
    fn set_last_error(&self, error: c_int);
}

enum Step {
    Ready,
    Continue,
    Error,
}

use crate::sys::errno;
pub(crate) use crate::sys::set_errno;

/// `Socket::wait_for`'s loop around `mode`'s progress rule on the bytes `hooks`
/// holds, waiting for `event` up to `timeout_ms` (no limit unless positive): an
/// absolute deadline that bounds every wait, its EINTR retries and the ENOBUFS
/// backoff (v6.3.0, whose `wait_event` re-polls for the same timeout on EINTR).
/// Returns the bytes moved, or None with the last error and errno set.
#[inline]
pub fn swr_v1_socket_sync(
    hooks: &mut impl SyncEffects,
    mode: SyncMode,
    flags: c_int,
    event: crate::reactor::Events,
    timeout_ms: c_int,
) -> Option<usize> {
    // Upstream reads the clock only for a timeout to count down.
    let deadline = (timeout_ms > 0)
        .then(|| Instant::now() + Duration::from_millis(timeout_ms.unsigned_abs().into()));
    let timed_out = |hooks: &mut _| {
        SyncEffects::set_last_error(hooks, libc::ETIMEDOUT);
        set_errno(libc::ETIMEDOUT);
        None
    };
    hooks.prepare();
    let mut bytes: usize = 0;
    let call_flags = if mode == SyncMode::Recv {
        flags & !libc::MSG_WAITALL
    } else {
        flags
    };
    loop {
        let step = match hooks.io(call_flags) {
            None => {
                let error = errno();
                let retry = error == libc::EINTR
                    || hooks.catch_error(error) == crate::reactor::Caught::Wait;
                if retry {
                    Step::Continue
                } else {
                    hooks.set_last_error(error);
                    Step::Error
                }
            }
            Some(0) if mode == SyncMode::Sendfile => Step::Error,
            Some(0) => Step::Ready,
            Some(moved) => {
                bytes += moved;
                // Only a call that goes on steps past what it moved: `SyncMode::Once` (and a
                // `recv` without `MSG_WAITALL`) ends here.
                let more = match mode {
                    SyncMode::Send | SyncMode::Sendfile => hooks.advance(moved),
                    SyncMode::Recv if flags & libc::MSG_WAITALL != 0 => hooks.advance(moved),
                    SyncMode::Recv | SyncMode::Once => false,
                };
                if more { Step::Continue } else { Step::Ready }
            }
        };
        match step {
            Step::Error => return None,
            Step::Ready => return Some(bytes),
            Step::Continue => {
                if hooks.take_nobufs() {
                    if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                        return timed_out(hooks);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                }
            }
        }
        // Each wait gets what is left of the deadline, in whole milliseconds.
        let wait_ms = match deadline {
            Some(deadline) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return timed_out(hooks);
                }
                remaining.as_millis().c_cast::<c_int>()
            }
            None => timeout_ms,
        };
        let events = hooks.events(event);
        // Under a deadline, an EINTR comes back here rather than re-polling for the same
        // `wait_ms`: its signals are dispatched as `fd_wait` would, then the next wait
        // gets only what is left, so a retry can't run past the deadline.
        let restart_here = deadline.is_some() && !hooks.dont_restart();
        match crate::reactor::fd_wait(
            hooks.fd(),
            events,
            wait_ms,
            hooks.dont_restart() || restart_here,
        ) {
            Ok(()) => {}
            Err(crate::reactor::socket_io::IoError::Failed(libc::EINTR)) if restart_here => {
                crate::reactor::signals::dispatch();
            }
            Err(error) => {
                hooks.set_last_error(error.last_error());
                set_errno(error.errno());
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A socket over `fd` whose I/O is `io` and whose wanted events are `events`.
    #[derive(Clone, Copy)]
    struct SyncHooks {
        fd: c_int,
        kernel_nobufs: *mut bool,
        events: fn() -> i16,
        io: fn(usize, c_int) -> Option<usize>,
        /// The bytes the call has left.
        left: usize,
    }

    impl SyncEffects for SyncHooks {
        fn fd(&self) -> c_int {
            self.fd
        }
        fn dont_restart(&self) -> bool {
            false
        }
        fn prepare(&self) {}
        fn events(&self, _: crate::reactor::Events) -> i16 {
            (self.events)()
        }
        fn io(&mut self, flags: c_int) -> Option<usize> {
            (self.io)(self.left, flags)
        }
        fn advance(&mut self, moved: usize) -> bool {
            if moved >= self.left {
                return false;
            }
            self.left -= moved;
            true
        }
        fn catch_error(&self, error: c_int) -> crate::reactor::Caught {
            crate::reactor::catch_error(error, unsafe { &mut *self.kernel_nobufs })
        }
        fn take_nobufs(&self) -> bool {
            unsafe { std::mem::replace(&mut *self.kernel_nobufs, false) }
        }
        fn set_last_error(&self, error: c_int) {
            LAST_ERROR.with(|last| *last.borrow_mut() = error);
        }
    }

    thread_local! {
        static CALLS: RefCell<Vec<(usize, c_int)>> = const { RefCell::new(Vec::new()) };
        static LAST_ERROR: RefCell<c_int> = const { RefCell::new(0) };
    }

    fn events() -> i16 {
        libc::POLLOUT
    }
    /// Moves at most 3 bytes per call.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "an I/O hook, whose type returns None on error"
    )]
    fn three(length: usize, flags: c_int) -> Option<usize> {
        CALLS.with(|calls| calls.borrow_mut().push((length, flags)));
        Some(length.min(3))
    }
    fn fails(_: usize, _: c_int) -> Option<usize> {
        set_errno(libc::ECONNRESET);
        None
    }

    fn hooks(fd: c_int, nobufs: &mut bool, io: fn(usize, c_int) -> Option<usize>) -> SyncHooks {
        SyncHooks {
            fd,
            kernel_nobufs: nobufs,
            events,
            io,
            left: 0,
        }
    }

    fn run(
        hooks: &SyncHooks,
        mode: SyncMode,
        length: usize,
        flags: c_int,
    ) -> (Option<usize>, Vec<(usize, c_int)>) {
        CALLS.with(|calls| calls.borrow_mut().clear());
        let mut hooks = SyncHooks {
            left: length,
            ..*hooks
        };
        let result = swr_v1_socket_sync(
            &mut hooks,
            mode,
            flags,
            crate::reactor::Events::from_bits(2),
            1000,
        );
        (result, CALLS.with(|calls| calls.borrow().clone()))
    }

    #[test]
    fn progress_rules() {
        let mut fds = [0; 2];
        // SAFETY: `fds` receives the pair; its write end is always writable.
        assert_eq!(
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr()) },
            0
        );
        let mut nobufs = false;
        let hooks = hooks(fds[0], &mut nobufs, three);
        assert_eq!(
            run(&hooks, SyncMode::Send, 7, 0),
            (Some(7), vec![(7, 0), (4, 0), (1, 0)]),
            "send retries short writes"
        );
        assert_eq!(
            run(&hooks, SyncMode::Sendfile, 5, 0),
            (Some(5), vec![(5, 0), (2, 0)])
        );
        assert_eq!(
            run(&hooks, SyncMode::Once, 7, 9),
            (Some(3), vec![(7, 9)]),
            "one call"
        );
        assert_eq!(
            run(&hooks, SyncMode::Recv, 7, 0),
            (Some(3), vec![(7, 0)]),
            "recv returns what one call read"
        );
        let waitall = libc::MSG_WAITALL | 1;
        assert_eq!(
            run(&hooks, SyncMode::Recv, 7, waitall),
            (Some(7), vec![(7, 1), (4, 1), (1, 1)]),
            "WAITALL loops, cleared per call"
        );

        let hooks = SyncHooks { io: fails, ..hooks };
        assert_eq!(run(&hooks, SyncMode::Send, 7, 0).0, None);
        assert_eq!(LAST_ERROR.with(|last| *last.borrow()), libc::ECONNRESET);
        // SAFETY: closes the pair this test opened.
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
    }

    #[test]
    fn times_out_waiting() {
        fn again(_: usize, _: c_int) -> Option<usize> {
            set_errno(libc::EAGAIN);
            None
        }
        fn readable() -> i16 {
            libc::POLLIN
        }
        let mut fds = [0; 2];
        // SAFETY: `fds` receives the pair; nothing is ever written, so it never reads.
        assert_eq!(
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr()) },
            0
        );
        let mut nobufs = false;
        let mut hooks = SyncHooks {
            events: readable,
            left: 4,
            ..hooks(fds[0], &mut nobufs, again)
        };
        let result = swr_v1_socket_sync(
            &mut hooks,
            SyncMode::Once,
            0,
            crate::reactor::Events::from_bits(1),
            20,
        );
        assert_eq!((result, errno()), (None, libc::EAGAIN));
        assert_eq!(
            LAST_ERROR.with(|last| *last.borrow()),
            crate::reactor::socket_io::POLL_TIMEOUT
        );
        // SAFETY: closes the pair this test opened.
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
    }

    /// v6.3.0's core-test `socket.recv_sync_waitall_deadline`: the bytes of a
    /// `MSG_WAITALL` receive come apart, and one deadline covers every wait, so the
    /// receive completes. Twice upstream's timings, for a loaded runner: bytes at 200,
    /// 380 and 560 ms of a 700 ms wait. Subtracting the time since the start after
    /// each wait (v6.2.6) left 500 - 380 = 120 ms after the second byte, ending at
    /// 500 ms.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no AF_UNIX sockets")]
    fn one_deadline_covers_every_wait() {
        thread_local! {
            static READ_FD: std::cell::Cell<c_int> = const { std::cell::Cell::new(-1) };
        }
        fn recv_some(left: usize, _: c_int) -> Option<usize> {
            let mut buffer = [0_u8; 8];
            // SAFETY: `buffer` holds the at most 8 bytes asked for.
            let received = unsafe {
                libc::recv(
                    READ_FD.with(std::cell::Cell::get),
                    buffer.as_mut_ptr().cast(),
                    left.min(buffer.len()),
                    libc::MSG_DONTWAIT,
                )
            };
            usize::try_from(received).ok()
        }
        fn readable() -> i16 {
            libc::POLLIN
        }
        let mut fds = [0; 2];
        // SAFETY: `fds` receives the pair.
        assert_eq!(
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr()) },
            0
        );
        READ_FD.with(|fd| fd.set(fds[0]));
        let writer = fds[1];
        let start = Instant::now();
        let sender = std::thread::spawn(move || {
            for at in [200, 380, 560] {
                let due = start + Duration::from_millis(at);
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                // SAFETY: one byte from a live buffer to the pair's other end.
                assert_eq!(unsafe { libc::send(writer, b"x".as_ptr().cast(), 1, 0) }, 1);
            }
        });
        let mut nobufs = false;
        let mut hooks = SyncHooks {
            events: readable,
            left: 3,
            ..hooks(fds[0], &mut nobufs, recv_some)
        };
        let result = swr_v1_socket_sync(
            &mut hooks,
            SyncMode::Recv,
            libc::MSG_WAITALL,
            crate::reactor::Events::from_bits(1),
            700,
        );
        sender.join().unwrap();
        assert_eq!(result, Some(3), "after {:?}", start.elapsed());
        // SAFETY: closes the pair this test opened.
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
    }

    /// An EINTR under a deadline retries with what is left of it, not the whole
    /// timeout: interrupted at 100 and 180 ms of a 200 ms wait, the call ends near
    /// 200 ms. Re-polling for the original 200 ms after each interrupt ended near 380.
    /// Linux: SIGRTMAX.
    #[test]
    #[cfg(target_os = "linux")]
    #[cfg_attr(miri, ignore = "Miri has no signals")]
    fn an_interrupted_wait_keeps_the_deadline() {
        /// The waiting thread's id, which only `pthread_kill` reads (a pointer on musl).
        struct Waiter(libc::pthread_t);
        // SAFETY: an id the other thread only passes to `pthread_kill`.
        unsafe impl Send for Waiter {}

        extern "C" fn ignore(_: c_int) {}
        fn again(_: usize, _: c_int) -> Option<usize> {
            set_errno(libc::EAGAIN);
            None
        }
        fn readable() -> i16 {
            libc::POLLIN
        }
        // SIGRTMAX, which nothing else here uses: SIGUSR1's handler belongs to other
        // tests running at the same time. Restored below.
        let signal = libc::SIGRTMAX();
        // SAFETY: zeroed is a valid empty sigaction.
        let mut previous: libc::sigaction = unsafe { std::mem::zeroed() };
        // SAFETY: a no-op handler without SA_RESTART, so the signal interrupts poll.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = ignore as *const () as libc::sighandler_t;
            assert_eq!(
                libc::sigaction(signal, &raw const action, &raw mut previous),
                0
            );
        }
        let mut fds = [0; 2];
        // SAFETY: `fds` receives the pair; nothing is written, so the wait never ends early.
        assert_eq!(
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr()) },
            0
        );
        // SAFETY: this thread's own id.
        let waiter = Waiter(unsafe { libc::pthread_self() });
        let start = Instant::now();
        let interrupter = std::thread::spawn(move || {
            let waiter = waiter;
            for at in [100, 180] {
                let due = start + Duration::from_millis(at);
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                // SAFETY: the waiting thread outlives this one, which it joins.
                unsafe { libc::pthread_kill(waiter.0, signal) };
            }
        });
        let mut nobufs = false;
        let mut hooks = SyncHooks {
            events: readable,
            left: 4,
            ..hooks(fds[0], &mut nobufs, again)
        };
        let result = swr_v1_socket_sync(
            &mut hooks,
            SyncMode::Once,
            0,
            crate::reactor::Events::from_bits(1),
            200,
        );
        let elapsed = start.elapsed();
        interrupter.join().unwrap();
        // SAFETY: puts back the disposition this test replaced.
        assert_eq!(
            unsafe { libc::sigaction(signal, &raw const previous, std::ptr::null_mut()) },
            0
        );
        assert_eq!(result, None);
        // Retried after both interrupts (not ended by the first), and within the deadline.
        assert!(
            elapsed >= Duration::from_millis(190) && elapsed < Duration::from_millis(300),
            "{elapsed:?}"
        );
        // SAFETY: closes the pair this test opened.
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
    }

    /// Each wait asks for the descriptor again, as upstream's `wait_event` reads
    /// `this->fd`: a signal handler an earlier wait dispatched may have swapped it.
    #[test]
    fn each_wait_asks_for_the_descriptor() {
        thread_local! {
            static FD: std::cell::Cell<(c_int, c_int)> = const { std::cell::Cell::new((-1, -1)) };
        }
        struct Moving(SyncHooks);
        impl SyncEffects for Moving {
            fn fd(&self) -> c_int {
                FD.with(|fd| fd.get().0)
            }
            fn dont_restart(&self) -> bool {
                self.0.dont_restart()
            }
            fn prepare(&self) {}
            fn events(&self, _: crate::reactor::Events) -> i16 {
                libc::POLLIN
            }
            fn io(&mut self, _: c_int) -> Option<usize> {
                // The first call swaps in the readable descriptor and would block.
                let (now, next) = FD.with(std::cell::Cell::get);
                if now == next {
                    return Some(self.0.left);
                }
                FD.with(|fd| fd.set((next, next)));
                set_errno(libc::EAGAIN);
                None
            }
            fn advance(&mut self, moved: usize) -> bool {
                self.0.advance(moved)
            }
            fn catch_error(&self, error: c_int) -> crate::reactor::Caught {
                self.0.catch_error(error)
            }
            fn take_nobufs(&self) -> bool {
                self.0.take_nobufs()
            }
            fn set_last_error(&self, error: c_int) {
                self.0.set_last_error(error);
            }
        }
        let (mut idle, mut ready) = ([0; 2], [0; 2]);
        for pair in [&mut idle, &mut ready] {
            // SAFETY: `pair` receives a socket pair.
            let made =
                unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, pair.as_mut_ptr()) };
            assert_eq!(made, 0);
        }
        // SAFETY: one byte into the second pair, so its other end reads.
        assert_eq!(unsafe { libc::write(ready[1], b"x".as_ptr().cast(), 1) }, 1);
        FD.with(|fd| fd.set((idle[0], ready[0])));
        let mut nobufs = false;
        let mut hooks = Moving(SyncHooks {
            left: 4,
            ..hooks(idle[0], &mut nobufs, three)
        });
        let result = swr_v1_socket_sync(
            &mut hooks,
            SyncMode::Once,
            0,
            crate::reactor::Events::from_bits(1),
            1000,
        );
        assert_eq!(result, Some(4), "the wait polled the swapped descriptor");
        // SAFETY: closes the pairs this test opened.
        unsafe {
            for fd in idle.into_iter().chain(ready) {
                libc::close(fd);
            }
        }
    }
}
