//! The bundled `ext/ssh2`'s session socket (`--with-swoole-ssh2`; upstream's
//! `php_swoole_ssh2.h`): the coroutine wait crates/ssh2 retries libssh2 calls
//! over, the bound-coroutine check before each call, and the session timeout.
use crate::co_socket::Co;
use core::ffi::{c_int, c_void};
use core::marker::PhantomData;
use swoole_rs_corebase::CCast;
use swoole_rs_corebase::reactor::Events;
use swoole_rs_ssh2_sys::{LIBSSH2_SESSION, LIBSSH2_SESSION_BLOCK_OUTBOUND};

/// `php_ssh2_session_data`: four userspace callbacks, then the `SocketImpl *`, the
/// session's live coroutine socket, forwarding state and keyboard password.
// `repr(C)`: checked against php_ssh2_session_data in native/hooks/swoole_rs_ssh2.h.
#[repr(C)]
struct SessionData {
    callbacks: [*mut c_void; 4],
    socket: Co,
    forwarding: usize,
    close_pending: bool,
    kbd_password: *mut c_void,
}

const _: () = {
    let pointer = size_of::<*mut c_void>();
    assert!(
        core::mem::offset_of!(SessionData, callbacks) == 0
            && core::mem::offset_of!(SessionData, socket) == 4 * pointer
            && core::mem::offset_of!(SessionData, forwarding) == 5 * pointer
            && core::mem::offset_of!(SessionData, close_pending) == 6 * pointer
            && core::mem::offset_of!(SessionData, kbd_password) == 7 * pointer
            && size_of::<SessionData>() == 8 * pointer
            && align_of::<SessionData>() == align_of::<*mut c_void>(),
        "php_ssh2_session_data layout"
    );
};

/// An ext/ssh2 session live for `'a`, whose abstract is its session data. Only an
/// export's parameter makes one, where the C caller's contract stands for the
/// constructor, as it does for a `&T` parameter; crates/ssh2 passes its own `Session`,
/// the same pointer under the same contract, to the table's wait. Neither `Send` nor
/// `Sync`.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Session<'a>(*mut LIBSSH2_SESSION, PhantomData<&'a LIBSSH2_SESSION>);

// libssh2's declaration, typed for the live session: it returns the address of the
// session's abstract slot, which holds ext/ssh2's session data (the type's
// invariant), and reads nothing else.
#[expect(
    improper_ctypes,
    reason = "the result is the slot's address; only Rust reads the session data behind \
              it, and C never calls the socket record's Rust callbacks through it"
)]
unsafe extern "C" {
    #[link_name = "libssh2_session_abstract"]
    safe fn session_abstract<'a>(session: Session<'a>) -> &'a &'a SessionData;
    /// The directions the session's last call blocked on; it reads nothing else.
    #[link_name = "libssh2_session_block_directions"]
    safe fn block_directions(session: Session<'_>) -> c_int;
}

impl Session<'_> {
    /// `ssh2_get_socket`: the session's coroutine socket.
    fn socket(self) -> Co {
        session_abstract(self).socket
    }
}

/// `swr_v1_ssh2_ops`, as crates/ssh2 takes it: one function pointer, so the C
/// struct's layout, which C reaches only through a pointer to the table.
#[repr(transparent)]
pub struct Ops {
    wait: extern "C" fn(session: Session<'_>, event: c_int) -> bool,
}

static OPS: Ops = Ops { wait };

/// `ssh2_wait`: park the coroutine until `event` on the session's socket. crates/ssh2
/// calls it in a coroutine.
extern "C" fn wait(session: Session<'_>, event: c_int) -> bool {
    session
        .socket()
        .poll(swoole_rs_corebase::reactor::Events::from_bits(event), 0.0)
}

/// `ssh2_bound`: the wait, once no other coroutine is bound to the session's socket.
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_ssh2_bound(session: Session<'_>) -> *const Ops {
    let socket = session.socket();
    socket.check_bound(Events::READ);
    socket.check_bound(Events::WRITE);
    &raw const OPS
}

/// Close the SSH transport now. A suspended owner still needs the socket record.
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_ssh2_close_socket(socket: Co) -> bool {
    if socket.close() {
        return true;
    }
    socket.close_fd();
    !socket.has_bound(Events::READ) && !socket.has_bound(Events::WRITE)
}

/// Wake the session's readers and writers while teardown holds the native session.
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_ssh2_cancel_waits(session: Session<'_>) {
    let socket = session.socket();
    socket.cancel(Events::WRITE);
    socket.cancel(Events::READ);
}

/// Whether another coroutine owns either direction of the session socket.
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_ssh2_is_bound(session: Session<'_>) -> bool {
    let socket = session.socket();
    socket.has_bound(Events::READ) || socket.has_bound(Events::WRITE)
}

/// Bound teardown even when the session has disabled its ordinary I/O timeout.
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_ssh2_release_timeout(session: Session<'_>, timeout: f64) -> f64 {
    let seconds = if timeout > 0.0 {
        timeout
    } else {
        session
            .socket()
            .timeout(swoole_rs_corebase::reactor::TimeoutKind::READ)
    };
    if seconds.is_finite() && seconds > 0.0 {
        seconds
    } else {
        f64::from(swoole_rs_corebase::constants::SW_SOCKET_DEFAULT_READ_TIMEOUT)
    }
}

/// How long a release sleeps before it looks again at a session whose socket
/// another coroutine is parked on.
const SHARED_STEP: f64 = 0.01;

/// What a release's turn asks of its session; the tests' is a fake.
trait Released {
    /// Whether another coroutine is parked on the socket to read, and to write.
    fn parked(&self) -> (bool, bool);
    /// The steady clock, in seconds.
    fn now(&self) -> f64;
    /// Sleeps off the socket: false when the coroutine was canceled or the session closed.
    fn pause(&self, seconds: f64) -> bool;
    /// Parks on the socket for the direction libssh2's last call blocked on: false when
    /// that failed or the session closed.
    fn wait(&self, seconds: f64) -> bool;
}

impl Released for Session<'_> {
    fn parked(&self) -> (bool, bool) {
        let socket = self.socket();
        (
            socket.has_bound(Events::READ),
            socket.has_bound(Events::WRITE),
        )
    }

    fn now(&self) -> f64 {
        swoole_rs_corebase::coroutine::steady_usec().c_cast::<f64>() / 1_000_000.0
    }

    fn pause(&self, seconds: f64) -> bool {
        crate::sleep::system_sleep(seconds) && !session_abstract(*self).close_pending
    }

    fn wait(&self, seconds: f64) -> bool {
        let event = if block_directions(*self) & LIBSSH2_SESSION_BLOCK_OUTBOUND == 0 {
            Events::READ
        } else {
            Events::WRITE
        };
        self.socket().poll(event, seconds) && !session_abstract(*self).close_pending
    }
}

/// One turn of a coroutine's release of a libssh2 object (a channel, a listener, an
/// SFTP session or handle, a publickey subsystem, the session's own disconnect):
/// true when libssh2 may be called now, false when the release gives up: `left`
/// seconds, which the turn's waits come off, are spent, or the wait failed or was
/// canceled. Each turn after the first follows a call that returned `EAGAIN`.
///
/// libssh2 is called only while no other coroutine is parked on the session's
/// socket: a parked writer has part of a packet out, and a parked reader does not
/// wake for input a call here takes. The one exception is the first call, which
/// also runs beside a parked reader, so a close or a cancel leaves at once. While
/// another coroutine is parked the release sleeps in steps, and from then on it
/// never parks on the socket itself, where that coroutine's next call would find it
/// bound. What is still incomplete when it gives up stays libssh2's, which frees it
/// with the session.
fn turn(session: &impl Released, left: &mut f64, started: &mut bool, shared: &mut bool) -> bool {
    let since = session.now();
    let ready = ready(session, *left, core::mem::replace(started, true), shared);
    *left -= session.now() - since;
    ready
}

/// [`turn`] with `left` seconds to spend from now.
fn ready(session: &impl Released, left: f64, started: bool, shared: &mut bool) -> bool {
    let until = session.now() + left;
    let (reading, writing) = session.parked();
    if !started {
        if !writing {
            *shared = reading;
            return true;
        }
    } else if left <= 0.0 {
        return false;
    } else if !*shared && !reading && !writing {
        return session.wait(left);
    } else {
        *shared = true;
        if !session.pause(left.min(SHARED_STEP)) {
            return false;
        }
    }
    loop {
        let (reading, writing) = session.parked();
        if !reading && !writing {
            return true;
        }
        *shared = true;
        let left = until - session.now();
        if left <= 0.0 || !session.pause(left.min(SHARED_STEP)) {
            return false;
        }
    }
}

/// [`turn`] for the C release loop (`ssh2_release_call`), which keeps the turn's
/// state across the libssh2 calls it makes in between.
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_ssh2_release_turn(
    session: Session<'_>,
    left: &mut f64,
    started: &mut bool,
    shared: &mut bool,
) -> bool {
    turn(&session, left, started, shared)
}

/// Wait for a channel operation with its stream-local timeout in seconds.
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_ssh2_channel_wait(
    session: Session<'_>,
    outbound: bool,
    timeout: f64,
    timed_out: &mut bool,
) -> bool {
    let socket = session.socket();
    let event = if outbound {
        Events::WRITE
    } else {
        Events::READ
    };
    let ready = socket.poll(event, timeout);
    *timed_out = !ready && socket.err_code() == libc::ETIMEDOUT;
    ready
}

/// Apply the session default used by channel waits without a stream override.
#[unsafe(no_mangle)]
pub extern "C" fn swr_v1_ssh2_session_timeout(session: Session<'_>, seconds: f64) {
    session
        .socket()
        .set_timeout(seconds, swoole_rs_corebase::reactor::TimeoutKind::RDWR);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A session whose socket other coroutines park on as scripted: each look takes
    /// the next `(reading, writing)`, and the last one stays.
    struct Fake {
        parked: RefCell<Vec<(bool, bool)>>,
        clock: Cell<f64>,
        /// The pauses that return before one is canceled.
        pauses: Cell<u32>,
        log: RefCell<Vec<&'static str>>,
    }

    fn fake(parked: &[(bool, bool)]) -> Fake {
        Fake {
            parked: RefCell::new(parked.iter().rev().copied().collect()),
            clock: Cell::new(100.0),
            pauses: Cell::new(u32::MAX),
            log: RefCell::new(Vec::new()),
        }
    }

    impl Released for Fake {
        fn parked(&self) -> (bool, bool) {
            let mut parked = self.parked.borrow_mut();
            if parked.len() > 1 {
                parked.pop().unwrap()
            } else {
                parked[0]
            }
        }

        fn now(&self) -> f64 {
            self.clock.get()
        }

        fn pause(&self, seconds: f64) -> bool {
            self.clock.set(self.clock.get() + seconds);
            self.log.borrow_mut().push("pause");
            self.pauses.set(self.pauses.get().saturating_sub(1));
            self.pauses.get() > 0
        }

        fn wait(&self, seconds: f64) -> bool {
            self.clock.set(self.clock.get() + seconds / 2.0);
            self.log.borrow_mut().push("wait");
            true
        }
    }

    const FREE: (bool, bool) = (false, false);
    const READER: (bool, bool) = (true, false);
    const WRITER: (bool, bool) = (false, true);

    /// The turns of a release whose every call returns `EAGAIN`: each turn's answer.
    fn turns(session: &Fake, left: &mut f64, count: usize) -> Vec<bool> {
        let (mut started, mut shared) = (false, false);
        (0..count)
            .map(|_| turn(session, left, &mut started, &mut shared))
            .collect()
    }

    #[test]
    fn a_lone_release_calls_at_once_then_parks_on_the_socket() {
        let session = fake(&[FREE]);
        let mut left = 4.0;
        assert_eq!(turns(&session, &mut left, 3), [true, true, true]);
        assert_eq!(*session.log.borrow(), ["wait", "wait"]);
        assert!((left - 1.0).abs() < 1e-9, "each wait comes off: {left}");
    }

    #[test]
    fn beside_a_parked_reader_only_the_first_call_runs() {
        // The reader is parked for the first call and three looks after it.
        let session = fake(&[READER, READER, READER, READER, FREE]);
        let mut left = 1.0;
        assert_eq!(turns(&session, &mut left, 2), [true, true]);
        assert_eq!(*session.log.borrow(), ["pause", "pause", "pause"]);
        assert!((left - (1.0 - 3.0 * SHARED_STEP)).abs() < 1e-9, "{left}");
    }

    #[test]
    fn a_release_that_shared_its_session_never_parks_on_the_socket() {
        let session = fake(&[READER, FREE]);
        let mut left = 1.0;
        assert_eq!(turns(&session, &mut left, 4), [true, true, true, true]);
        assert_eq!(*session.log.borrow(), ["pause", "pause", "pause"]);
    }

    #[test]
    fn no_call_runs_beside_a_parked_writer() {
        let session = fake(&[WRITER, WRITER, WRITER, FREE]);
        let mut left = 1.0;
        assert_eq!(turns(&session, &mut left, 1), [true]);
        assert_eq!(*session.log.borrow(), ["pause", "pause"]);
    }

    #[test]
    fn a_release_gives_up_when_its_time_is_spent() {
        for (parked, count) in [(READER, 2), (WRITER, 1)] {
            let session = fake(&[parked]);
            let mut left = 0.035;
            let answers = turns(&session, &mut left, count);
            assert_eq!(answers.last(), Some(&false), "{parked:?}");
            assert!(session.log.borrow().iter().all(|&wait| wait == "pause"));
            assert!(left.abs() < 1e-9, "all of it went on pauses: {left}");
        }
        // Nothing is left after a lone release's first call: no wait.
        let session = fake(&[FREE]);
        let mut left = 0.0;
        assert_eq!(turns(&session, &mut left, 2), [true, false]);
        assert!(session.log.borrow().is_empty());
    }

    #[test]
    fn a_canceled_pause_ends_the_release() {
        let session = fake(&[READER]);
        session.pauses.set(2);
        let mut left = 1.0;
        assert_eq!(turns(&session, &mut left, 2), [true, false]);
        assert_eq!(*session.log.borrow(), ["pause", "pause"]);
    }
}
