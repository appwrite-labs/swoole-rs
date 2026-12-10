//! `System::socket_poll` and the hooked `poll(2)` (`swoole_coroutine_poll`): wait
//! until any of several fds is ready. A zero timeout is one `poll(2)` here; otherwise
//! each fd is registered with the reactor, the coroutine parks, and the first
//! readiness or the timer wakes it once. [`NATIVE`] registers with the reactor, arms
//! the timer and parks; tests pass their own [`PollOps`].
use crate::coroutine::Waker;
use crate::offload::WakerSlot;
use crate::reactor::Events;
use crate::waits::wait_event::{from_poll, to_poll};
use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::NonNull;

/// Why no descriptor became ready.
#[derive(Debug)]
pub enum PollError {
    /// The immediate poll syscall failed.
    Io(std::io::Error),
    /// The reactor could not register any of the descriptors.
    NoDescriptors,
    /// No event arrived before the wait ended.
    Timeout,
}

/// One polled fd in Swoole event bits (upstream's `PollSocket`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PollFd {
    pub fd: i32,
    pub events: Events,
    pub revents: Events,
}

/// The reactor, timer and coroutine operations a coroutine poll needs; `S` is a
/// registered reactor socket, which dropping unregisters and releases without closing
/// the fd. The poll calls each only with what it made or was given for this wait: its
/// own parked task, the timer `timer_add` returned, and the current coroutine.
pub struct PollOps<S> {
    /// Registers `fd` for `events` with the task as its object; none if the reactor
    /// refused it.
    add: fn(i32, Events, Registered) -> Option<S>,
    /// A one-shot timer of `timeout` seconds calling [`timeout`] on the task; none if
    /// it could not be added.
    timer_add: fn(f64, Registered) -> Option<Timer>,
    /// `Coroutine::get_current_safe()`.
    current: extern "C" fn() -> *mut c_void,
    /// `co->yield()`, its waker stored first.
    park: fn(&WakerSlot),
    /// What the readiness and timer callbacks do.
    wake: Wake,
}

/// The poll's wake-up operations, which its callbacks reach through the task.
pub struct Wake {
    timer_del: fn(Timer),
    /// Defers [`completed`] of the task to the reactor.
    defer: fn(Registered),
}

/// A parked poll's task as the object of its sockets, timer and deferred wake. Only
/// this module makes one, for a task `poll_sockets` keeps live and in place until its
/// sockets are dropped, its timer has fired or been deleted, and its deferred wake has
/// run: the coroutine resumes after all three.
#[derive(Clone, Copy)]
pub struct Registered(NonNull<Task<'static>>);

impl Registered {
    /// The task's address, the object of its reactor sockets.
    pub(crate) fn as_ptr(self) -> *mut c_void {
        self.0.as_ptr().cast()
    }
}

/// A parked poll's pending timer: it fires once, or [`Wake`] deletes it. Only this
/// module makes one.
pub struct Timer(crate::timer::Held);

/// A wait's registered sockets: [`Sockets::clean`] unregisters each.
trait Sockets {
    fn clean(&self);
}

impl<S> Sockets for Vec<Cell<Option<S>>> {
    fn clean(&self) {
        for socket in self {
            drop(socket.take());
        }
    }
}

/// A parked poll (upstream's `CoroPollTask`), on its coroutine's stack: the object of
/// its reactor sockets, timer and deferred wake.
pub struct Task<'a> {
    fds: &'a [Cell<PollFd>],
    sockets: &'a dyn Sockets,
    /// The parked coroutine's waker, which the park stores.
    waker: WakerSlot,
    timer: Cell<Option<Timer>>,
    success: Cell<bool>,
    wait: Cell<bool>,
    wake: &'a Wake,
}

impl Task<'_> {
    /// Unregisters the sockets: the coroutine to wake once this borrow ends, as
    /// waking it returns from the poll and pops the task.
    fn finish(&self) -> Option<Waker> {
        self.sockets.clean();
        self.waker.get()
    }
}

/// Coalesces `event` into `received`: error readiness becomes the requested
/// read/write bits unless the error bit itself was requested.
fn coalesce(requested: Events, received: Events, event: Events) -> Events {
    received
        | if event == Events::ERROR && !requested.intersects(Events::ERROR) {
            requested & Events::RDWR
        } else {
            event
        }
}

/// The reactor saw `event` on `fd` of a registered poll.
pub fn ready(task: &Task<'_>, fd: i32, event: Events) {
    if let Some(entry) = task.fds.iter().find(|entry| entry.get().fd == fd) {
        let mut row = entry.get();
        row.revents = coalesce(row.events, row.revents, event);
        entry.set(row);
    }
    if task.wait.replace(false) {
        task.success.set(true);
        if let Some(timer) = task.timer.take() {
            (task.wake.timer_del)(timer);
        }
        // `poll_sockets`' own task, which `wait` lets only this first readiness defer.
        (task.wake.defer)(Registered(NonNull::from(task).cast()));
    }
}

/// The deferred wake after the first readiness: the coroutine to resume once the
/// borrow of `task` ends.
#[must_use]
pub fn completed(task: &Task<'_>) -> Option<Waker> {
    task.finish()
}

/// The poll's timer fired: the coroutine to resume once the borrow of `task` ends.
#[must_use]
pub fn timeout(task: &Task<'_>) -> Option<Waker> {
    task.timer.set(None);
    task.success.set(false);
    task.wait.set(false);
    task.finish()
}

fn poll_now(fds: &[Cell<PollFd>]) -> Result<(), PollError> {
    let mut list: Vec<libc::pollfd> = fds
        .iter()
        .map(|entry| libc::pollfd {
            fd: entry.get().fd,
            events: to_poll(entry.get().events),
            revents: 0,
        })
        .collect();
    let ready = crate::sys::poll(&mut list, 0).map_err(PollError::Io)?;
    if ready == 0 {
        return Err(PollError::Timeout);
    }
    for (entry, polled) in fds.iter().zip(&list) {
        let mut row = entry.get();
        row.revents = from_poll(polled.revents);
        entry.set(row);
    }
    Ok(())
}

/// With a nonzero timeout, outside a coroutine `ops.current` fails fatally.
fn poll_sockets<S>(fds: &[Cell<PollFd>], timeout: f64, ops: &PollOps<S>) -> Result<(), PollError> {
    if timeout == 0.0 {
        return poll_now(fds);
    }
    let sockets: Vec<Cell<Option<S>>> = fds.iter().map(|_| Cell::new(None)).collect();
    // Fatal outside a coroutine.
    (ops.current)();
    let task = Task {
        fds,
        sockets: &sockets,
        waker: WakerSlot::new(None),
        timer: Cell::new(None),
        success: Cell::new(false),
        wait: Cell::new(true),
        wake: &ops.wake,
    };
    // `task` stays here until the coroutine resumes, which `clean` precedes.
    let registered = Registered(NonNull::from(&task).cast());
    let mut tasked = false;
    for (entry, socket) in fds.iter().zip(&sockets) {
        let PollFd { fd, events, .. } = entry.get();
        let added = (ops.add)(fd, events, registered);
        tasked |= added.is_some();
        socket.set(added);
    }
    if !tasked {
        return Err(PollError::NoDescriptors);
    }
    if timeout > 0.0 {
        // The timer is deleted or fires before the coroutine resumes.
        task.timer.set((ops.timer_add)(timeout, registered));
    }
    // Callbacks reach `task` while the coroutine is parked.
    (ops.park)(&task.waker);
    if task.success.get() {
        Ok(())
    } else {
        Err(PollError::Timeout)
    }
}

/// `System::socket_poll` over `fds` (distinct fds), storing each one's `revents`: in a
/// coroutine unless `timeout` is 0.
///
/// # Errors
/// Immediate poll failure, no registered descriptor, or timeout.
pub fn socket_poll<S>(fds: &mut [PollFd], timeout: f64, ops: &PollOps<S>) -> Result<(), PollError> {
    poll_sockets(Cell::from_mut(fds).as_slice_of_cells(), timeout, ops)
}

/// The hooked `poll(2)` in a coroutine with a nonzero timeout: a repeated fd counts
/// once, through its first entry; the others' `revents` stay as they were.
///
/// # Errors
/// As for [`socket_poll`].
pub fn poll<S>(
    fds: &mut [libc::pollfd],
    timeout: i32,
    ops: &PollOps<S>,
) -> Result<usize, PollError> {
    let mut first = Vec::new();
    let mut rows: Vec<PollFd> = Vec::new();
    for (i, polled) in fds.iter().enumerate() {
        if rows.iter().all(|row| row.fd != polled.fd) {
            first.push(i);
            rows.push(PollFd {
                fd: polled.fd,
                events: from_poll(polled.events),
                revents: Events::NONE,
            });
        }
    }
    let rows = Cell::from_mut(&mut rows[..]).as_slice_of_cells();
    // `rows` has distinct fds.
    poll_sockets(rows, f64::from(timeout) / 1000.0, ops)?;
    let mut ready = 0;
    for (row, i) in rows.iter().zip(first) {
        let revents = row.get().revents;
        if let Some(fd) = fds.get_mut(i) {
            fd.revents = to_poll(revents);
        }
        ready += usize::from(!revents.is_empty());
    }
    Ok(ready)
}

/// System's poll operations: the reactor, the timer and the current coroutine.
pub static NATIVE: PollOps<crate::waits::wait_event::Watch> = PollOps {
    add: native::add,
    timer_add: native::timer_add,
    current: crate::waits::wait_event::native::current,
    park: crate::offload::park,
    wake: Wake {
        timer_del: native::timer_del,
        defer: native::defer,
    },
};

pub(crate) mod native {
    use super::{Events, Registered, Timer};
    use crate::constants::FdType;
    use crate::coroutine::Waker;
    use crate::reactor::event_api::{Deferred, swoole_event_defer_value};
    use crate::waits::wait_event::native::Watch;

    use crate::timer::{add_fn_sec, del_id};

    pub(super) fn add(fd: i32, events: Events, task: Registered) -> Option<Watch> {
        Watch::add(fd, events, FdType::SW_FD_CO_POLL, task.as_ptr()).ok()
    }

    pub(super) fn timer_add(timeout: f64, task: Registered) -> Option<Timer> {
        add_fn_sec(timeout, false, move || wake(task, super::timeout)).map(Timer)
    }

    /// A parked poll's wake-up, by its timer or its deferred completion: `pick` ends
    /// the wait over the task and names its coroutine, which resumes.
    fn wake(task: Registered, pick: impl FnOnce(&super::Task<'_>) -> Option<Waker>) {
        // SAFETY: `Registered`'s invariant: the task is live and in place until its
        // timer has fired or been deleted and its deferred wake has run.
        let waker = pick(unsafe { task.0.as_ref() });
        // Nothing borrows the task now.
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    pub(super) fn timer_del(Timer(timer): Timer) {
        del_id(timer);
    }

    /// The deferred wake of a parked poll.
    struct Completed(Registered);

    impl Deferred for Completed {
        fn run(self) {
            wake(self.0, super::completed);
        }

        fn dispose(self) {}
    }

    pub(super) fn defer(task: Registered) {
        // The task's sockets fired on this thread's reactor, so it has one.
        _ = swoole_event_defer_value(Completed(task));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    // Keep the original gate's boolean/integer assertions at its boundary.
    fn socket_poll<S>(fds: &mut [PollFd], timeout: f64, ops: &PollOps<S>) -> bool {
        super::socket_poll(fds, timeout, ops).is_ok()
    }

    fn swr_v1_hook_poll<S>(fds: &mut [libc::pollfd], timeout: i32, ops: &PollOps<S>) -> i32 {
        super::poll(fds, timeout, ops).map_or(-1, |ready| i32::try_from(ready).unwrap_or(-1))
    }

    thread_local! {
        static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        /// Fds the fake reactor refuses, and what fires while parked.
        static REFUSE: Cell<i32> = const { Cell::new(-1) };
        static FIRE: Cell<Option<(i32, Events)>> = const { Cell::new(None) };
        static DEFERRED: Cell<Option<Registered>> = const { Cell::new(None) };
        static TASK: Cell<Option<Registered>> = const { Cell::new(None) };
    }
    fn log(entry: String) {
        LOG.with_borrow_mut(|log| log.push(entry));
    }
    fn take() -> Vec<String> {
        LOG.with_borrow_mut(std::mem::take)
    }
    /// The fake reactor's socket for an fd: dropping it takes it off.
    pub(crate) struct Socket(i32);

    impl Drop for Socket {
        fn drop(&mut self) {
            log(format!("remove {}", self.0));
        }
    }

    fn add(fd: i32, events: Events, task: Registered) -> Option<Socket> {
        log(format!("add {fd} {events}"));
        if fd == REFUSE.get() {
            return None;
        }
        TASK.set(Some(task));
        Some(Socket(fd))
    }
    /// The fake timer's id.
    const FAKE_TIMER: crate::timer::Held = crate::timer::Held::detached(7);
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the fake has PollOps::timer_add's type"
    )]
    fn timer_add(timeout: f64, _: Registered) -> Option<Timer> {
        log(format!("timer {timeout}"));
        Some(Timer(FAKE_TIMER))
    }
    fn timer_del(Timer(timer): Timer) {
        assert_eq!(timer, FAKE_TIMER);
        log("timer_del".into());
    }
    fn defer(task: Registered) {
        log("defer".into());
        DEFERRED.set(Some(task));
    }
    extern "C" fn current() -> *mut c_void {
        std::ptr::dangling_mut()
    }
    /// The reactor runs while parked: fire an event (or the timer), then the defer.
    fn park(waker: &WakerSlot) {
        log("park".into());
        waker.set(Some(Waker::NONE));
        let task = unsafe { TASK.get().unwrap().0.as_ref() };
        let co = match FIRE.get() {
            Some((fd, event)) => {
                ready(task, fd, event);
                ready(task, fd, event);
                completed(unsafe { DEFERRED.get().unwrap().0.as_ref() })
            }
            None => timeout(task),
        };
        resume(co.unwrap());
    }
    fn resume(_: Waker) {
        log("resume".into());
    }
    pub(super) const OPS: PollOps<Socket> = PollOps {
        add,
        timer_add,
        current,
        park,
        wake: Wake { timer_del, defer },
    };

    #[test]
    fn typed_failures_distinguish_registration_from_timeout() {
        assert!(matches!(
            super::socket_poll(&mut [], 0.0, &OPS),
            Err(PollError::Timeout)
        ));
        assert!(matches!(
            super::socket_poll(&mut [], 1.0, &OPS),
            Err(PollError::NoDescriptors)
        ));
        assert_eq!(take(), Vec::<String>::new());
    }

    /// Resuming the coroutine returns from the parked poll and pops the frame that
    /// holds its task (a box here), so no borrow of the task may live across it:
    /// Miri reports one that does.
    #[test]
    fn completion_borrows_no_task_across_the_resume() {
        let row = Cell::new(PollFd::default());
        let sockets: Vec<Cell<Option<Socket>>> = Vec::new();
        for wake in [completed, timeout] {
            let task = Box::into_raw(Box::new(Task {
                fds: std::slice::from_ref(&row),
                sockets: &sockets,
                waker: WakerSlot::new(None),
                timer: Cell::new(None),
                success: Cell::new(true),
                wait: Cell::new(false),
                wake: &OPS.wake,
            }));
            let co = wake(unsafe { &*task });
            // The resume.
            drop(unsafe { Box::from_raw(task) });
            assert!(co.is_none());
        }
    }

    #[test]
    fn readiness_wakes_once_and_cleans_up() {
        FIRE.set(Some((5, Events::ERROR)));
        REFUSE.set(6);
        let mut fds = [
            PollFd {
                fd: 5,
                events: Events::READ,
                revents: Events::NONE,
            },
            PollFd {
                fd: 6,
                events: Events::WRITE,
                revents: Events::NONE,
            },
        ];
        assert!(socket_poll(&mut fds, 1.5, &OPS));
        assert_eq!(
            fds[0].revents,
            Events::READ,
            "error readiness becomes the requested read"
        );
        assert_eq!(fds[1].revents, Events::NONE);
        assert_eq!(
            take(),
            [
                "add 5 512",
                "add 6 1024",
                "timer 1.5",
                "park",
                "timer_del",
                "defer",
                "remove 5",
                "resume"
            ]
        );
    }

    #[test]
    fn timeout_fails_and_negative_has_no_timer() {
        FIRE.set(None);
        REFUSE.set(-1);
        let mut fds = [PollFd {
            fd: 3,
            events: Events::READ | Events::ERROR,
            revents: Events::NONE,
        }];
        assert!(!socket_poll(&mut fds, -1.0, &OPS));
        assert_eq!(take(), ["add 3 2560", "park", "remove 3", "resume"]);
    }

    #[test]
    fn nothing_registered_fails_without_parking() {
        REFUSE.set(4);
        let mut fds = [PollFd {
            fd: 4,
            events: Events::READ,
            revents: Events::NONE,
        }];
        assert!(!socket_poll(&mut fds, 1.0, &OPS));
        assert_eq!(take(), ["add 4 512"]);
    }

    #[test]
    fn zero_timeout_polls_in_place() {
        let mut pair = [0; 2];
        assert_eq!(unsafe { libc::pipe(pair.as_mut_ptr()) }, 0);
        let mut fds = [
            PollFd {
                fd: pair[0],
                events: Events::READ,
                revents: Events::NONE,
            },
            PollFd {
                fd: pair[1],
                events: Events::WRITE,
                revents: Events::NONE,
            },
        ];
        assert!(socket_poll(&mut fds, 0.0, &OPS));
        assert_eq!(
            (fds[0].revents, fds[1].revents),
            (Events::NONE, Events::WRITE)
        );
        assert_eq!(take(), Vec::<String>::new());
        unsafe {
            libc::close(pair[0]);
            libc::close(pair[1]);
        }
    }

    #[test]
    fn hooked_poll_counts_a_repeated_fd_once() {
        FIRE.set(Some((9, Events::WRITE)));
        REFUSE.set(-1);
        let entry = |fd, events| libc::pollfd {
            fd,
            events,
            revents: -1,
        };
        let mut fds = [
            entry(9, libc::POLLOUT),
            entry(9, libc::POLLIN),
            entry(8, libc::POLLIN),
        ];
        assert_eq!(swr_v1_hook_poll(&mut fds, 2000, &OPS), 1);
        assert_eq!(fds.map(|polled| polled.revents), [libc::POLLOUT, -1, 0]);
        assert_eq!(
            take(),
            [
                "add 9 1024",
                "add 8 512",
                "timer 2",
                "park",
                "timer_del",
                "defer",
                "remove 9",
                "remove 8",
                "resume"
            ]
        );
    }

    /// The ordered gate's former scenarios 643..931: upstream's
    /// `socket_poll_trigger_event` transcribed, against [`ready`].
    #[test]
    fn ported_trigger_matrix() {
        const READ: i32 = Events::READ.bits();
        const WRITE: i32 = Events::WRITE.bits();
        const ERROR: i32 = Events::ERROR.bits();
        let requested = [0, READ, WRITE, READ | WRITE, ERROR, ERROR | READ];
        let received = [0, READ, WRITE, ERROR];
        let events = [READ, WRITE, ERROR];
        for k in 0..288 {
            let (wait, timer) = ((k / 72) % 2 == 1, (k / 144) % 2 == 1);
            // Upstream: revents |= error && !(requested & error) ? requested & rw : event;
            // then the first wait claims success, deletes the timer and defers.
            let mut expected = Vec::new();
            let (mut revents, mut waiting, mut success, mut pending) =
                (received[(k / 6) % 4], wait, false, timer);
            for event in [events[(k / 24) % 3], READ] {
                let row = requested[k % 6];
                revents |= if event == ERROR && row & ERROR == 0 {
                    row & (READ | WRITE)
                } else {
                    event
                };
                if waiting {
                    waiting = false;
                    success = true;
                    if pending {
                        pending = false;
                        expected.push("timer_del".to_string());
                    }
                    expected.push("defer".to_string());
                }
                expected.push(format!("{revents} {waiting} {success}"));
            }
            let row = Cell::new(PollFd {
                fd: 77,
                events: Events::from_bits(requested[k % 6]),
                revents: Events::from_bits(received[(k / 6) % 4]),
            });
            let sockets: Vec<Cell<Option<Socket>>> = Vec::new();
            let task = Task {
                fds: std::slice::from_ref(&row),
                sockets: &sockets,
                waker: WakerSlot::new(None),
                timer: Cell::new(timer.then_some(Timer(FAKE_TIMER))),
                success: Cell::new(false),
                wait: Cell::new(wait),
                wake: &OPS.wake,
            };
            for event in [events[(k / 24) % 3], READ] {
                ready(&task, 77, Events::from_bits(event));
                log(format!(
                    "{} {} {}",
                    row.get().revents,
                    task.wait.get(),
                    task.success.get()
                ));
            }
            assert_eq!(take(), expected, "scenario {}", k + 643);
        }
    }
}
