// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.2.4 src/coroutine/iouring.cc (Swoole contributors).
//! Swoole's `io_uring` engine over the `io-uring` crate: the ring, its submission and
//! completion queues, the per-request events, the wait queue for a full ring, and
//! every operation `Iouring` offers. crates/hooks/src/iouring.rs keeps the reactor registration,
//! the coroutine switches and the log lines, reached through [`Host`].
//!
//! An operation runs on the calling coroutine's stack: its [`Event`] lives in the
//! operation's frame while the coroutine is suspended. Its request is numbered by a
//! [`Slot`] of the engine's, the user data the completion handler ([`wakeup`]) finds
//! it by: the handler writes the result there before resuming the coroutine.

use crate::vector::{RecvMessage, SendMessage};
use io_uring::types::{Fd, FsyncFlags, Timespec};
use io_uring::{IoUring, Probe, opcode, squeue};
use std::cell::Cell;
use std::collections::VecDeque;
use std::ffi::{CStr, c_int, c_uint, c_void};
use std::io::{self, IoSlice};
use std::os::fd::AsRawFd;
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicPtr, Ordering};
use swoole_rs_corebase::coroutine::Waker;
use swoole_rs_corebase::lent::ReadVec;
use swoole_rs_corebase::locks::coroutine::LockWord;
use swoole_rs_corebase::net_types::SocketAddress;
use swoole_rs_corebase::set_errno;
use swoole_rs_corebase::sys::{self as os, ReadSlot};
use swoole_rs_corebase::{BoxCellExt, CCast, CellExt};

use swoole_rs_corebase::constants::{
    SW_IOURING_QUEUE_SIZE as QUEUE_SIZE, SW_IOURING_SQE_BATCH_SIZE,
};
/// User data of a linked timeout's own completion, which is ignored.
const TIMEOUT_EVENT: u64 = u64::MAX;
/// `IORING_SETUP_SQPOLL`, the one `SwooleG.iouring_flag` the engine honours.
const SETUP_SQPOLL: u32 = 2;
/// Upstream's `#define FUTEX2_SIZE_U32` and `FUTEX_BITSET_MATCH_ANY`.
const FUTEX2_SIZE_U32: u32 = 0x02;
const FUTEX_BITSET_MATCH_ANY: u64 = 0xffff_ffff;

/// What the engine needs from the coroutine scheduler, the reactor and the log.
pub struct Host {
    /// `Coroutine::get_current_safe()`.
    pub current: extern "C" fn() -> *mut c_void,
    /// The thread's engine, created on first use (none if it failed).
    pub instance: fn() -> Option<Rc<Uring>>,
    /// Suspend `coroutine`, the running one, until [`wakeup`] wakes it, handing the
    /// park's waker to `arm` first; cancelling it calls [`cancel`] with `event`.
    pub suspend: fn(coroutine: *mut c_void, event: u64, arm: &mut dyn FnMut(Waker)),
    /// `co->resume()` of a parked request's coroutine.
    pub resume: fn(Waker),
    /// `swoole_event_is_running()`.
    pub event_running: fn() -> bool,
    /// Logs "`io_uring_submit()` failed" with errno.
    pub submit_failed: fn(),
    /// Logs that the ring with this fd had no room for a timeout.
    pub timeout_full: fn(ring_fd: c_int),
}

/// `SwooleG.iouring_*` and the opcode probes this build requires.
#[derive(Clone, Copy, Debug, Default)]
pub struct Config {
    pub entries: u32,
    pub flag: u32,
    pub workers: u32,
    pub probe_futex: bool,
    pub probe_ftruncate: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenError {
    Create,
    Probe,
    Futex,
    Ftruncate,
    Workers,
}

/// A created ring remains owned even when its probe or worker setup failed.
pub struct Opened {
    pub uring: Option<Rc<Uring>>,
    pub status: Result<(), OpenError>,
}

/// A request, made in its operation's frame: the entry, and its linked timeout,
/// which the frame keeps in place for the ring until the completion.
struct Event {
    coroutine: *mut c_void,
    data: squeue::Entry,
    /// The linked timeout, when the operation has one.
    timeout: Option<Timespec>,
}

/// A request's entries, its user data the number of its [`Slot`], and its linked
/// timeout's when it has one: what the ring, or the wait queue, is given.
struct Request {
    entry: squeue::Entry,
    timeout: Option<squeue::Entry>,
}

/// A request in flight: the suspended operation's waker, which the completion takes,
/// and the completion's result, which the operation takes when it resumes. A request
/// whose operation stopped waiting first keeps its number until its completion
/// arrives, so that completion reaches no later request.
#[derive(Default)]
struct Slot {
    futex: Option<Arc<LockWord>>,
    id: u64,
    waker: Option<Waker>,
    result: Option<isize>,
    /// The operation resumed before the completion and no longer waits for it.
    abandoned: bool,
}

/// The requests in flight, each numbered by its index, and the numbers free again.
#[derive(Default)]
struct Slots {
    slots: Vec<Slot>,
    free: Vec<u64>,
}

impl Slots {
    /// Reuse the storage with a new request number. Late cancellation SQEs
    /// match the full number in the kernel, even after this slot is recycled.
    fn open(&mut self) -> io::Result<u64> {
        if let Some(id) = self.free.pop() {
            return Ok(id);
        }
        let index = u32::try_from(self.slots.len())
            .ok()
            .filter(|i| *i < u32::MAX)
            .ok_or_else(|| io::Error::from_raw_os_error(libc::EOVERFLOW))?;
        let id = u64::from(index);
        self.slots.push(Slot {
            id,
            ..Slot::default()
        });
        Ok(id)
    }

    fn slot(&mut self, id: u64) -> Option<&mut Slot> {
        self.slots
            .get_mut(id.c_cast::<u32>() as usize)
            .filter(|slot| slot.id == id)
    }

    fn release(&mut self, id: u64) {
        let Some(slot) = self.slot(id) else { return };
        // Retire exhausted slots. TIMEOUT_EVENT has a reserved low word.
        let next = id.checked_add(1 << 32);
        *slot = Slot {
            id: next.unwrap_or(TIMEOUT_EVENT),
            ..Slot::default()
        };
        if let Some(next) = next {
            self.free.push(next);
        }
    }

    /// Stores the completion's `result`: the waker to resume, if one is parked. An
    /// abandoned request's number is free again instead.
    fn complete(&mut self, id: u64, result: isize) -> Option<Waker> {
        let slot = self.slot(id)?;
        if slot.abandoned {
            self.release(id);
            return None;
        }
        slot.futex = None;
        slot.result = Some(result);
        slot.waker.take()
    }

    /// The operation's end: the completed request's result, its number free again,
    /// or none, the request abandoned, when it has not completed.
    fn close(&mut self, id: u64) -> Option<isize> {
        let slot = self.slot(id)?;
        slot.waker = None;
        let Some(result) = slot.result.take() else {
            slot.abandoned = true;
            return None;
        };
        self.release(id);
        Some(result)
    }
}

/// The ring and its bookkeeping. Resuming a request's coroutine may start another
/// request, so the engine is shared and its state sits in cells, each taken out
/// and put back with nothing in between that runs a coroutine or calls back.
pub struct Uring {
    /// Taken out within one queue operation. Boxed, so a
    /// take moves a pointer.
    ring: Cell<Option<Box<IoUring>>>,
    creator: u32,
    /// The ring's fd.
    fd: c_int,
    host: &'static Host,
    task_num: Cell<u32>,
    /// Each request takes the slot table to open, park, complete and close.
    /// Move a single pointer each time and keep both vectors in place.
    slots: Cell<Option<Box<Slots>>>,
    /// Requests waiting for room in the ring.
    waiting: Cell<VecDeque<Request>>,
    /// Completed requests' user data and results.
    ready: Cell<Vec<(u64, isize)>>,
}

impl Drop for Uring {
    fn drop(&mut self) {
        let Some(slots) = self.slots.get_mut() else {
            return;
        };
        if !slots.slots.iter().any(|slot| slot.futex.is_some()) {
            return;
        }
        for request in self.waiting.get_mut().drain(..) {
            if let Some(slot) = slots.slot(request.entry.get_user_data()) {
                slot.futex = None;
            }
        }
        // A fork inherits the parent's ring. Only its creator may consume its CQEs
        // or cancel its operations. Do not submit pending SQEs during shutdown.
        if self.creator == std::process::id()
            && let Some(ring) = self.ring.get_mut()
        {
            let reap = |slots: &mut Slots, ring: &mut IoUring| {
                for cqe in ring.completion() {
                    if let Some(slot) = slots.slot(cqe.user_data()) {
                        slot.futex = None;
                    }
                }
            };
            reap(slots, ring);
            for slot in &slots.slots {
                if slot.futex.is_some() {
                    // A zero deadline bounds teardown. Only the original CQE proves
                    // release, including when cancellation returns ENOENT or times out.
                    _ = ring.submitter().register_sync_cancel(
                        Some(Timespec::new()),
                        io_uring::types::CancelBuilder::user_data(slot.id),
                    );
                }
            }
            reap(slots, ring);
        }

        let words: Vec<_> = slots
            .slots
            .iter_mut()
            .filter_map(|slot| slot.futex.take())
            .collect();
        if !words.is_empty() {
            retain_unconfirmed(words);
        }
    }
}

/// Closing the ring can release kernel resources asynchronously. With no original
/// CQE and no reactor left to reap it, keep these addresses until process exit.
/// Link each batch to its predecessor without taking a lock inherited at fork.
fn retain_unconfirmed(words: Vec<Arc<LockWord>>) {
    struct Batch {
        _words: Vec<Arc<LockWord>>,
        previous: *mut Batch,
    }
    static LAST: AtomicPtr<Batch> = AtomicPtr::new(ptr::null_mut());
    let batch = Box::leak(Box::new(Batch {
        _words: words,
        previous: ptr::null_mut(),
    }));
    let address = ptr::from_mut(batch);
    LAST.update(Ordering::Release, Ordering::Relaxed, |previous| {
        batch.previous = previous;
        address
    });
}

use swoole_rs_corebase::sys::errno;

/// Upstream's `DOUBLE_TO_TIMESPEC`.
fn timespec(seconds: f64) -> libc::timespec {
    let (mut tv_sec, mut tv_nsec) = (
        seconds.trunc().c_cast::<i64>(),
        (seconds.fract() * 1_000_000_000.0).c_cast::<i64>(),
    );
    if tv_nsec >= 1_000_000_000 {
        tv_sec += 1;
        tv_nsec = 0;
    }
    libc::timespec { tv_sec, tv_nsec }
}

/// `ts` as the ring takes it. A negative field stays one the kernel refuses.
fn kernel_timespec(ts: libc::timespec) -> Timespec {
    // Nanoseconds are below a second's; a negative count stays out of range.
    let nsec = ts.tv_nsec.c_cast::<u32>();
    Timespec::new().sec(ts.tv_sec.cast_unsigned()).nsec(nsec)
}

/// `SwooleG.iouring_entries` rounded up to a power of two, at least 64.
fn ring_entries(configured: u32) -> u32 {
    if configured == 0 {
        return QUEUE_SIZE;
    }
    let mut shift = 6;
    while (1_u64 << shift) < u64::from(configured) {
        shift += 1;
    }
    (1_u64 << shift).c_cast::<u32>()
}

/// `siginfo_t`'s `_sigchld` member: the child, its user and its status (then its
/// times, which nothing reads). Its `long`s align it as the kernel's union is.
// `repr(C)`: the kernel's `siginfo_t` child fields, which `waitid` fills.
#[repr(C)]
#[derive(Default)]
struct Child {
    pid: libc::pid_t,
    uid: libc::uid_t,
    status: c_int,
    times: [std::ffi::c_long; 2],
}

/// The `siginfo_t` `IORING_OP_WAITID` fills, read as a waited child's: the code, then
/// the union as [`Child`], padded to the kernel's size, all plain integers.
// `repr(C)`: the kernel's `siginfo_t`, which `waitid` fills.
#[repr(C)]
#[derive(Default)]
struct ChildInfo {
    head: [c_int; 3],
    child: Child,
    tail: [std::ffi::c_long; CHILD_INFO_TAIL],
}

/// Where the union starts: after the three `int`s, at the union's alignment.
const CHILD_AT: usize = (3 * size_of::<c_int>()).next_multiple_of(align_of::<Child>());
const CHILD_INFO_TAIL: usize =
    (size_of::<libc::siginfo_t>() - CHILD_AT - size_of::<Child>()) / size_of::<std::ffi::c_long>();
const _: () = assert!(
    size_of::<ChildInfo>() == size_of::<libc::siginfo_t>()
        && align_of::<ChildInfo>() >= align_of::<libc::siginfo_t>()
        && std::mem::offset_of!(ChildInfo, child) == CHILD_AT,
    "siginfo_t's layout moved"
);

/// `siginfo_t` of a waited child as `waitpid`'s status word.
fn wait_status(code: c_int, status: c_int) -> c_int {
    match code {
        libc::CLD_EXITED => (status & 0xFF) << 8,
        libc::CLD_KILLED => status & 0x7F,
        libc::CLD_DUMPED => (status & 0x7F) | 0x80,
        libc::CLD_STOPPED => ((status & 0xFF) << 8) | 0x7F,
        libc::CLD_CONTINUED => 0xFFFF,
        _ => 0,
    }
}

/// Publish the kernel result in the resumed coroutine. A linked timeout and
/// explicit cancellation both complete with ECANCELED.
fn complete(result: isize, has_timeout: bool) -> io::Result<isize> {
    if result < 0 {
        // An io_uring result is an i32 `cqe.res`.
        let error = result.wrapping_neg().c_cast::<c_int>();
        let error = if error == libc::ECANCELED
            && has_timeout
            && swoole_rs_corebase::coroutine::current_resume_code()
                != Some(swoole_rs_corebase::coroutine::Resume::Canceled)
        {
            libc::ETIMEDOUT
        } else {
            error
        };
        set_errno(error);
        Err(io::Error::from_raw_os_error(error))
    } else {
        Ok(result)
    }
}

impl Event {
    /// Upstream's `INIT_EVENT`: the current coroutine, or a fatal error outside one.
    fn new(host: &Host, data: squeue::Entry) -> Self {
        Self {
            coroutine: (host.current)(),
            data,
            timeout: None,
        }
    }

    fn with_timeout(mut self, seconds: f64) -> Self {
        if seconds > 0.0 {
            self.timeout = Some(kernel_timespec(timespec(seconds)));
        }
        self
    }

    /// Submit and suspend until the completion; the result as upstream's `execute`.
    fn execute(self, host: &Host) -> io::Result<isize> {
        self.execute_owned(host, None)
    }

    fn execute_owned(self, host: &Host, futex: Option<Arc<LockWord>>) -> io::Result<isize> {
        let Some(engine) = (host.instance)() else {
            return Err(io::Error::last_os_error());
        };
        let id = engine.with_slots(|slots| {
            let id = slots.open()?;
            // New and recycled slots already have no futex owner.
            if let Some(word) = futex
                && let Some(slot) = slots.slot(id)
            {
                slot.futex = Some(word);
            }
            Ok::<_, io::Error>(id)
        })?;
        // The linked timeout's entry points into this frame, which keeps the event
        // until the completion.
        engine.dispatch(Request {
            entry: self.data.user_data(id),
            timeout: self.timeout.as_ref().map(|timeout| {
                opcode::LinkTimeout::new(timeout)
                    .build()
                    .user_data(TIMEOUT_EVENT)
            }),
        });
        engine.task_num.set(engine.task_num.get() + 1);
        // The park's waker goes to the slot, and the engine with it: the thread
        // keeps the engine. A weak reference identifies it across the switch.
        let original = Rc::downgrade(&engine);
        let mut engine = Some(engine);
        (host.suspend)(self.coroutine, id, &mut |waker| {
            if let Some(engine) = engine.take() {
                engine.with_slots(|slots| slots.slot(id).map(|slot| slot.waker = Some(waker)));
            }
        });
        // The wakeup handler stored the result before resuming this coroutine.
        let result = engine
            .or_else(|| original.upgrade())
            .and_then(|engine| engine.close_request(id))
            .unwrap_or(0);
        complete(result, self.timeout.is_some())
    }
}

impl Uring {
    /// Allocate the slot table on first use. Like the ring itself, the table
    /// is restored before invoking any coroutine or reactor callback.
    fn with_slots<R>(&self, f: impl FnOnce(&mut Slots) -> R) -> R {
        let mut slots = self.slots.take().unwrap_or_default();
        let result = f(&mut slots);
        self.slots.restore_box(slots);
        result
    }

    pub(crate) fn parked_request(&self, index: u32) -> Option<u64> {
        self.with_slots(|slots| {
            let slot = slots.slots.get(index as usize)?;
            slot.waker.map(|_| slot.id)
        })
    }

    fn close_request(&self, id: u64) -> Option<isize> {
        let result = self.with_slots(|slots| slots.close(id));
        if result.is_none() {
            // Only this queue is private to the engine. The kernel can already
            // see entries in the submission ring when SQPOLL is active.
            let removed = self.waiting.with_taken(|queue| {
                let index = queue
                    .iter()
                    .position(|request| request.entry.get_user_data() == id)?;
                queue.remove(index)
            });
            if removed.is_some() {
                // Both SQEs were discarded, so no completion can arrive.
                self.with_slots(|slots| slots.release(id));
                self.task_num.set(self.task_num.get() - 1);
            }
        }
        result
    }

    /// The submission queue's used slots and its size; a ring in use has no room.
    fn sq(&self) -> (usize, usize) {
        self.ring
            .with_box(|ring| {
                let queue = ring.submission();
                (queue.len(), queue.capacity())
            })
            .unwrap_or_default()
    }

    fn sq_space_left(&self) -> usize {
        let (used, capacity) = self.sq();
        capacity - used
    }

    /// Queue `entries` together, in the free slots the caller saw there are.
    fn push(&self, entries: &[squeue::Entry]) {
        let pushed = self.ring.with_box(|ring| {
            // SAFETY: a request's entry points into its operation's arguments and frame
            // (`request`'s contract), and its timeout's into the event in that frame:
            // all live until the completion, which the suspended operation waits for.
            unsafe { ring.submission().push_multiple(entries) }
        });
        debug_assert!(
            matches!(pushed, Some(Ok(()))),
            "the caller saw the free slots"
        );
    }

    /// Queue `request` in the ring, or in the wait queue when the ring is full. Its
    /// operation stays suspended until its completion, so every request the ring
    /// holds is of an event suspended in its operation.
    fn dispatch(&self, request: Request) {
        let space = self.sq_space_left();
        if space == 0 {
            self.waiting
                .with_taken(|waiting| waiting.push_back(request));
            return;
        }
        if request.timeout.is_some() && space < 2 {
            (self.host.timeout_full)(self.fd());
        }
        match request.timeout {
            Some(timeout) if space >= 2 => {
                self.push(&[request.entry.flags(squeue::Flags::IO_LINK), timeout]);
            }
            _ => self.push(&[request.entry]),
        }
        let mut ring = self;
        submit(&mut ring, false);
    }
}

/// The ring's side of a submit, so its order can be tested without one.
trait Submitter {
    fn event_running(&mut self) -> bool;
    fn sq_used(&mut self) -> usize;
    fn submit(&mut self) -> io::Result<()>;
    fn failed(&mut self);
}

impl Submitter for &Uring {
    fn event_running(&mut self) -> bool {
        (self.host.event_running)()
    }

    fn sq_used(&mut self) -> usize {
        self.sq().0
    }

    fn submit(&mut self) -> io::Result<()> {
        self.ring
            .with_box(|ring| {
                let queue = ring.submission();
                // As liburing's io_uring_submit: nothing to submit or flush, no system call.
                let idle = queue.is_empty() && !queue.cq_overflow();
                drop(queue);
                if idle {
                    return Ok(());
                }
                ring.submit().map(|_| ())
            })
            .unwrap_or(Ok(()))
    }

    fn failed(&mut self) {
        (self.host.submit_failed)();
    }
}

/// Submit queued requests; below the batch size, only at the end of the loop.
fn submit(ring: &mut impl Submitter, immediately: bool) {
    if !immediately && ring.event_running() && ring.sq_used() < SW_IOURING_SQE_BATCH_SIZE as usize {
        return;
    }
    loop {
        let Err(error) = ring.submit() else {
            return;
        };
        match error.raw_os_error() {
            // A busy ring may need completions drained before the next submit.
            Some(libc::EAGAIN | libc::EBUSY) => return,
            Some(libc::EINTR) => {}
            _ => {
                ring.failed();
                return;
            }
        }
    }
}

/// Create the thread's engine: size and create the ring, probe the opcodes this
/// build requires, and cap the async workers.
#[must_use]
pub fn open(config: Config, host: &'static Host) -> Opened {
    let mut builder: io_uring::Builder = IoUring::builder();
    if config.flag == SETUP_SQPOLL {
        // No idle time of its own: the kernel's default, as liburing asks for.
        builder.setup_sqpoll(0);
    }
    let ring = match builder.build(ring_entries(config.entries)) {
        Ok(ring) => ring,
        Err(error) => {
            set_errno(error.raw_os_error().unwrap_or(0));
            return Opened {
                uring: None,
                status: Err(OpenError::Create),
            };
        }
    };
    let status = probe(&ring, config).and_then(|()| {
        if config.workers == 0 {
            return Ok(());
        }
        ring.submitter()
            .register_iowq_max_workers(&mut [config.workers; 2])
            .map_err(|error| {
                set_errno(error.raw_os_error().unwrap_or(0));
                OpenError::Workers
            })
    });
    let engine = Uring {
        creator: std::process::id(),
        fd: ring.as_raw_fd(),
        ring: Cell::new(Some(Box::new(ring))),
        host,
        task_num: Cell::new(0),
        slots: Cell::default(),
        waiting: Cell::default(),
        ready: Cell::new(Vec::with_capacity(QUEUE_SIZE as usize)),
    };
    Opened {
        uring: Some(Rc::new(engine)),
        status,
    }
}

/// Whether the running kernel has the opcodes this build was configured with.
fn probe(ring: &IoUring, config: Config) -> Result<(), OpenError> {
    if !config.probe_futex && !config.probe_ftruncate {
        return Ok(());
    }
    let mut probe = Probe::new();
    if ring.submitter().register_probe(&mut probe).is_err() {
        return Err(OpenError::Probe);
    }
    if config.probe_futex
        && !(probe.is_supported(opcode::FutexWait::CODE)
            && probe.is_supported(opcode::FutexWake::CODE))
    {
        Err(OpenError::Futex)
    } else if config.probe_ftruncate && !probe.is_supported(opcode::Ftruncate::CODE) {
        Err(OpenError::Ftruncate)
    } else {
        Ok(())
    }
}

impl Uring {
    #[must_use]
    pub fn fd(&self) -> c_int {
        self.fd
    }

    /// Requests in flight.
    #[must_use]
    pub fn task_num(&self) -> u32 {
        self.task_num.get()
    }

    /// Requests waiting for room in the ring.
    #[must_use]
    pub fn waiting_num(&self) -> usize {
        self.waiting.with_taken(|waiting| waiting.len())
    }

    #[must_use]
    pub fn sq_usage_percent(&self) -> f32 {
        let (used, capacity) = self.sq();
        used.c_cast::<f32>() / capacity.max(1).c_cast::<f32>() * 100.0
    }

    /// Submit everything queued: the reactor's end-of-loop callback.
    pub fn submit_queued(&self) {
        let mut ring = self;
        submit(&mut ring, true);
    }
}

/// The ring fd is readable: harvest completions, move waiting requests into the
/// freed slots, then resume each completed request's coroutine.
pub fn wakeup(engine: &Uring) -> bool {
    // A resumed coroutine can itself wait for a completion from this batch.
    // Publish the queue before resuming and take only the next entry at a time.
    while let Some((id, result)) = engine.ready.with_taken(|ready| {
        while ready.is_empty() {
            if !harvest(engine, ready) {
                return None;
            }
        }
        ready.pop()
    }) {
        let waker = engine.with_slots(|slots| slots.complete(id, result));
        engine.task_num.set(engine.task_num.get() - 1);
        if let Some(waker) = waker {
            (engine.host.resume)(waker);
        }
    }
    true
}

fn harvest(engine: &Uring, ready: &mut Vec<(u64, isize)>) -> bool {
    let harvested = engine.ring.with_box(|ring| {
        let mut harvested = false;
        for cqe in ring.completion().take(QUEUE_SIZE as usize) {
            harvested = true;
            if cqe.user_data() != TIMEOUT_EVENT {
                ready.push((cqe.user_data(), cqe.result() as isize));
            }
        }
        harvested
    });
    if harvested != Some(true) {
        return false;
    }
    promote(engine, ready.len());
    // Pop completions in CQ order, including during a nested wakeup.
    ready.reverse();
    true
}

fn promote(engine: &Uring, limit: usize) {
    for _ in 0..limit {
        let waiting = engine.waiting.with_taken(|queue| {
            if queue.is_empty() || engine.sq_space_left() == 0 {
                return None;
            }
            queue.pop_front()
        });
        let Some(waiting) = waiting else {
            break;
        };
        engine.dispatch(waiting);
    }
}

/// A synchronous close cannot rely on the reactor's next end-of-loop submit.
/// A partial submit can free space for cancellation even without a completion.
pub(crate) fn submit_drain(engine: &Uring) -> bool {
    engine.submit_queued();
    if engine.waiting_num() > 0 {
        promote(engine, engine.waiting_num());
        engine.submit_queued();
    }
    engine.sq().0 > 0 || engine.waiting_num() > 0
}

/// Cancel the request numbered `event`, as a coroutine cancelling a suspended one
/// does. The kernel only compares the number with each request's user data.
#[must_use]
pub fn cancel(host: &Host, event: u64) -> bool {
    let cancel = opcode::AsyncCancel::new(event).build();
    matches!(Event::new(host, cancel).execute(host), Ok(0))
}

/// Queue cancellation from a reactor callback, which cannot park. The original
/// request still owns its buffers and wakes only when its completion arrives.
pub(crate) fn cancel_nowait(host: &Host, event: u64) -> bool {
    let Some(engine) = (host.instance)() else {
        return false;
    };
    engine.dispatch(Request {
        entry: opcode::AsyncCancel::new(event)
            .build()
            .user_data(TIMEOUT_EVENT),
        timeout: None,
    });
    true
}

/// One `io_uring` request, end to end.
///
/// # Safety
/// The entry's pointers stay valid until the request completes, which is before
/// this returns.
unsafe fn request(host: &Host, timeout: f64, entry: squeue::Entry) -> io::Result<isize> {
    Event::new(host, entry).with_timeout(timeout).execute(host)
}

/// An iovec count as an entry holds it: none of them when it does not fit an `int`.
fn iov_count(count: usize) -> u32 {
    c_int::try_from(count).unwrap_or(0).cast_unsigned()
}

fn byte_count(result: io::Result<isize>) -> io::Result<usize> {
    // Successful CQE values are nonnegative; complete rejects every negative one.
    result.map(isize::cast_unsigned)
}

fn file_status(result: io::Result<isize>) -> io::Result<()> {
    result.map(|_| ())
}

/// Wait on the owned word, for up to `timeout` seconds when positive. The slot keeps
/// its address live through completion.
/// # Errors
/// The ring or the futex operation failed, or the timeout passed (`ETIMEDOUT`).
pub fn futex_wait(host: &Host, word: &Arc<LockWord>, timeout: f64) -> io::Result<c_int> {
    let entry =
        opcode::FutexWait::new(word.as_ptr(), 1, FUTEX_BITSET_MATCH_ANY, FUTEX2_SIZE_U32).build();
    Event::new(host, entry)
        .with_timeout(timeout)
        .execute_owned(host, Some(Arc::clone(word)))
        .map(CCast::c_cast::<c_int>)
}

/// Wake a waiter on the owned word.
/// # Errors
/// The ring or the futex operation failed.
pub fn futex_wakeup(host: &Host, word: &Arc<LockWord>) -> io::Result<c_int> {
    let entry =
        opcode::FutexWake::new(word.as_ptr(), 1, FUTEX_BITSET_MATCH_ANY, FUTEX2_SIZE_U32).build();
    Event::new(host, entry)
        .execute_owned(host, Some(Arc::clone(word)))
        .map(CCast::c_cast::<c_int>)
}

/// One request per operation, whose entries carry no pointer but their borrowed
/// arguments' (a vector's include the buffers its iovecs name, in its direction).
macro_rules! safe_operations {
    ($(
        $(#[$doc:meta])*
        $vis:vis fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty, timeout $timeout:expr, $entry:expr, $convert:expr;
    )*) => {$(
        $(#[$doc])*
        ///
        /// # Errors
        /// Failure sets errno; typed operations also retain it in their Result.
        #[must_use = "check the operation result"]
        $vis fn $name(host: &Host, $($arg: $ty),*) -> $ret {
            let entry = $entry.build();
            // SAFETY: the entry's only pointers are the borrowed arguments', which
            // outlive the request: it completes before `request` returns.
            let result = unsafe { request(host, $timeout, entry) };
            $convert(result)
        }
    )*};
}

safe_operations! {
    pub fn recv(fd: c_int, buf: &mut [impl ReadSlot], flags: c_int, timeout: f64) -> io::Result<usize>,
        timeout timeout, opcode::Recv::new(Fd(fd), buf.as_mut_ptr().cast(), buf.len().c_cast::<u32>()).flags(flags), byte_count;
    pub fn send(fd: c_int, buf: &[u8], flags: c_int, timeout: f64) -> io::Result<usize>,
        timeout timeout, opcode::Send::new(Fd(fd), buf.as_ptr(), buf.len().c_cast::<u32>()).flags(flags), byte_count;
    pub fn close_fd(fd: c_int) -> io::Result<()>,
        timeout -1.0, opcode::Close::new(Fd(fd)), file_status;
    pub fn read(fd: c_int, buf: &mut [impl ReadSlot], timeout: f64) -> io::Result<usize>,
        timeout timeout, opcode::Read::new(Fd(fd), buf.as_mut_ptr().cast(), buf.len().c_cast::<c_uint>()).offset(u64::MAX), byte_count;
    pub fn write(fd: c_int, buf: &[u8], timeout: f64) -> io::Result<usize>,
        timeout timeout, opcode::Write::new(Fd(fd), buf.as_ptr(), buf.len().c_cast::<c_uint>()).offset(u64::MAX), byte_count;
    /// `IORING_OP_TIMEOUT` for `ts`.
    fn timer(ts: &Timespec) -> io::Result<()>,
        timeout -1.0, opcode::Timeout::new(ts), file_status;
    /// `IORING_OP_STATX` of `path` under `dfd` into `buf`.
    fn statx_into(dfd: c_int, path: &CStr, flags: c_int, buf: &mut libc::statx) -> io::Result<()>,
        timeout -1.0, opcode::Statx::new(Fd(dfd), path.as_ptr(), ptr::from_mut(buf).cast()).flags(flags).mask(libc::STATX_BASIC_STATS | libc::STATX_BTIME), file_status;
    /// `IORING_OP_WAITID` into `info`.
    fn waitid(idtype: libc::idtype_t, id: libc::id_t, options: c_int, info: &mut ChildInfo, timeout: f64) -> io::Result<()>,
        timeout timeout, opcode::WaitId::new(idtype, id, options).infop(ptr::from_mut(info).cast()), file_status;
    /// `IORING_OP_ACCEPT` on `fd`: the peer's address into `address`'s storage, at most
    /// `address.len` bytes of it (and no more than it holds), and its length into `address.len`.
    pub fn accept(fd: c_int, address: &mut SocketAddress, flags: c_int, timeout: f64) -> io::Result<c_int>,
        timeout timeout, {
            address.len = address.len.min(SocketAddress::CAPACITY);
            opcode::Accept::new(Fd(fd), (&raw mut address.addr).cast(), &raw mut address.len).flags(flags)
        }, |result: io::Result<isize>| result.map(CCast::c_cast::<c_int>);
    /// `IORING_OP_SEND` of `buf` to `address`, of which the kernel reads at most its storage.
    pub fn sendto(fd: c_int, buf: &[u8], address: &SocketAddress, timeout: f64) -> io::Result<usize>,
        timeout timeout, opcode::Send::new(Fd(fd), buf.as_ptr(), buf.len().c_cast::<u32>())
            .dest_addr((&raw const address.addr).cast())
            .dest_addr_len(address.len.min(SocketAddress::CAPACITY)), byte_count;
    /// `IORING_OP_CONNECT` of `fd` to `address`, of which the kernel reads at most its storage.
    pub fn connect(fd: c_int, address: &SocketAddress, timeout: f64) -> io::Result<()>,
        timeout timeout, opcode::Connect::new(
            Fd(fd),
            (&raw const address.addr).cast(),
            address.len.min(SocketAddress::CAPACITY),
        ), file_status;
    /// `IORING_OP_RECVMSG` into `message`'s buffers.
    pub fn recvmsg(fd: c_int, message: &mut RecvMessage<'_>, flags: c_int, timeout: f64) -> io::Result<usize>,
        timeout timeout, opcode::RecvMsg::new(Fd(fd), message.as_mut_ptr()).flags(flags.cast_unsigned()), byte_count;
    /// `IORING_OP_SENDMSG` of `message`'s buffers.
    pub fn sendmsg(fd: c_int, message: &SendMessage<'_>, flags: c_int, timeout: f64) -> io::Result<usize>,
        timeout timeout, opcode::SendMsg::new(Fd(fd), message.as_ptr()).flags(flags.cast_unsigned()), byte_count;
    /// `IORING_OP_POLL_ADD` of `fd`, which carries no pointer.
    fn poll_add(fd: c_int, events: u32, timeout: f64) -> io::Result<c_int>,
        timeout timeout, opcode::PollAdd::new(Fd(fd), events), |result: io::Result<isize>| result.map(CCast::c_cast::<c_int>);
    pub fn open_file(pathname: &CStr, flags: c_int, mode: libc::mode_t) -> io::Result<c_int>,
        timeout -1.0, opcode::OpenAt::new(Fd(libc::AT_FDCWD), pathname.as_ptr()).flags(flags | libc::O_CLOEXEC).mode(mode), |result: io::Result<isize>| result.map(CCast::c_cast::<c_int>);
    pub fn rename(oldpath: &CStr, newpath: &CStr) -> io::Result<()>,
        timeout -1.0, opcode::RenameAt::new(Fd(libc::AT_FDCWD), oldpath.as_ptr(), Fd(libc::AT_FDCWD), newpath.as_ptr()), file_status;
    pub fn mkdir(pathname: &CStr, mode: libc::mode_t) -> io::Result<()>,
        timeout -1.0, opcode::MkDirAt::new(Fd(libc::AT_FDCWD), pathname.as_ptr()).mode(mode), file_status;
    pub fn unlink(pathname: &CStr) -> io::Result<()>,
        timeout -1.0, opcode::UnlinkAt::new(Fd(libc::AT_FDCWD), pathname.as_ptr()), file_status;
    pub fn rmdir(pathname: &CStr) -> io::Result<()>,
        timeout -1.0, opcode::UnlinkAt::new(Fd(libc::AT_FDCWD), pathname.as_ptr()).flags(libc::AT_REMOVEDIR), file_status;
    pub fn fsync(fd: c_int) -> io::Result<()>,
        timeout -1.0, opcode::Fsync::new(Fd(fd)), file_status;
    pub fn fdatasync(fd: c_int) -> io::Result<()>,
        timeout -1.0, opcode::Fsync::new(Fd(fd)).flags(FsyncFlags::DATASYNC), file_status;
    pub fn ftruncate(fd: c_int, length: libc::off_t) -> io::Result<()>,
        timeout -1.0, opcode::Ftruncate::new(Fd(fd), length.cast_unsigned()), file_status;
    /// `IORING_OP_READV` into `vectors`' slots, in order.
    pub fn readv(fd: c_int, vectors: &mut [ReadVec<'_>], timeout: f64) -> io::Result<usize>,
        timeout timeout, opcode::Readv::new(Fd(fd), vectors.as_ptr().cast(), iov_count(vectors.len())).offset(u64::MAX), byte_count;
    /// `IORING_OP_WRITEV` of `vectors`' bytes, in order.
    pub fn writev(fd: c_int, vectors: &[IoSlice<'_>], timeout: f64) -> io::Result<usize>,
        timeout timeout, opcode::Writev::new(Fd(fd), vectors.as_ptr().cast(), iov_count(vectors.len())).offset(u64::MAX), byte_count;
}

/// Sleep `seconds` in the ring's timer.
/// # Errors
/// The ambient errno after the timer call, unless it is `ETIME`. This preserves
/// upstream's sleep contract, which ignores the request's result.
pub fn sleep(host: &Host, seconds: f64) -> io::Result<()> {
    sleep_timespec(host, timespec(seconds))
}

/// Upstream's `sleep(tv_sec, tv_nsec)`, which `sleep(seconds)` converts to.
fn sleep_timespec(host: &Host, ts: libc::timespec) -> io::Result<()> {
    // Iouring::sleep decides by errno after the timeout request.
    let _expired = timer(host, &kernel_timespec(ts));
    if errno() == libc::ETIME {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// `size` bytes of `in_fd` from `offset` (the file position without one) to
/// `out_fd`, spliced through a pipe. Upstream's zero-copy sendmsg needs
/// `MSG_SPLICE_PAGES`, which is kernel-internal: no build's headers have it.
/// # Errors
/// Pipe creation, a splice or a wait failed before any output was sent.
pub fn sendfile(
    host: &Host,
    out_fd: c_int,
    in_fd: c_int,
    offset: Option<&mut libc::off_t>,
    size: usize,
    timeout: f64,
) -> io::Result<usize> {
    if size == 0 {
        set_errno(0);
        return Ok(0);
    }
    let pipe = io::pipe()?;
    let (read_end, write_end) = (pipe.0.as_raw_fd(), pipe.1.as_raw_fd());
    // The next F_GETPIPE_SZ reads the effective capacity even when the resize failed.
    let _resized = os::fcntl(write_end, libc::F_SETPIPE_SZ, 1024 * 1024);
    let pipe_size = os::fcntl(read_end, libc::F_GETPIPE_SZ, 0).unwrap_or(-1);
    let pipe_size = usize::try_from(pipe_size).unwrap_or(65536);
    // Each splice completes before the next, and carries no pointers.
    let splice = |fd_in, off_in, fd_out, nbytes| {
        let splice = opcode::Splice::new(Fd(fd_in), off_in, Fd(fd_out), -1, nbytes).build();
        byte_count(Event::new(host, splice).with_timeout(timeout).execute(host))
    };
    let (sent, pending, error) = splice_copy(
        size,
        pipe_size,
        offset.as_deref().copied(),
        |from, count| splice(in_fd, from, write_end, count),
        |count| splice(read_end, -1, out_fd, count),
        || poll_add(host, out_fd, libc::POLLOUT.cast_unsigned().into(), timeout),
    );
    drop(pipe);
    if let Some(offset) = offset {
        *offset += libc::off_t::try_from(sent).unwrap_or(libc::off_t::MAX);
    } else if pending != 0 {
        unsafe extern "C" {
            safe fn lseek(fd: c_int, offset: libc::off_t, whence: c_int) -> libc::off_t;
        }
        // Undo read-ahead when the input is seekable and uses its own position.
        lseek(
            in_fd,
            -libc::off_t::try_from(pending).unwrap_or(libc::off_t::MAX),
            libc::SEEK_CUR,
        );
    }
    set_errno(error);
    if sent == 0 && error != 0 {
        return Err(io::Error::from_raw_os_error(error));
    }
    Ok(sent)
}

/// Drain each batch before refilling. Return bytes delivered, bytes still in
/// the pipe and the final errno, including when an error follows progress.
fn splice_copy(
    size: usize,
    pipe_size: usize,
    start: Option<libc::off_t>,
    mut read: impl FnMut(i64, c_uint) -> io::Result<usize>,
    mut write: impl FnMut(c_uint) -> io::Result<usize>,
    mut wait: impl FnMut() -> io::Result<c_int>,
) -> (usize, usize, c_int) {
    let mut total = 0_usize;
    let mut pending = 0_usize;
    while total < size {
        if pending == 0 {
            let from = start.map_or(-1, |start| start + i64::try_from(total).unwrap_or(i64::MAX));
            let count = c_uint::try_from((size - total).min(pipe_size)).unwrap_or(c_uint::MAX);
            match read(from, count) {
                Ok(0) => break,
                Ok(input) => pending = input,
                Err(error) => return (total, 0, error.raw_os_error().unwrap_or(libc::EIO)),
            }
        }
        match write(c_uint::try_from(pending).unwrap_or(c_uint::MAX)) {
            Ok(0) => return (total, pending, libc::EIO),
            Ok(n) => {
                pending -= n;
                total += n;
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => match wait() {
                Ok(1..) => {}
                Ok(_) => return (total, pending, libc::EIO),
                Err(error) => return (total, pending, error.raw_os_error().unwrap_or(libc::EIO)),
            },
            Err(error) => return (total, pending, error.raw_os_error().unwrap_or(libc::EIO)),
        }
    }
    (total, 0, 0)
}

fn device(major: u32, minor: u32) -> libc::dev_t {
    // Upstream's ((unsigned int) major << 8) | minor, in unsigned int.
    libc::dev_t::from((major << 8) | minor)
}

/// Upstream's `swoole_statx_to_stat`: the fields it copies, the rest untouched.
fn statx_to_stat(statx: &libc::statx, stat: &mut libc::stat) {
    stat.st_dev = device(statx.stx_dev_major, statx.stx_dev_minor);
    stat.st_mode = statx.stx_mode.into();
    #[cfg_attr(
        target_arch = "aarch64",
        expect(clippy::useless_conversion, reason = "nlink_t is u32 on aarch64")
    )]
    let nlink = statx.stx_nlink.into();
    stat.st_nlink = nlink;
    stat.st_uid = statx.stx_uid;
    stat.st_gid = statx.stx_gid;
    stat.st_rdev = device(statx.stx_rdev_major, statx.stx_rdev_minor);
    stat.st_ino = statx.stx_ino;
    stat.st_size = statx.stx_size.cast_signed();
    // blksize_t is i64 on x86_64 and i32 on aarch64; the value is a block size.
    #[cfg(target_arch = "x86_64")]
    let blksize = libc::blksize_t::from(statx.stx_blksize);
    #[cfg(not(target_arch = "x86_64"))]
    let blksize = libc::blksize_t::try_from(statx.stx_blksize).unwrap_or(libc::blksize_t::MAX);
    stat.st_blksize = blksize;
    stat.st_blocks = statx.stx_blocks.cast_signed();
    stat.st_atime = statx.stx_atime.tv_sec;
    stat.st_atime_nsec = statx.stx_atime.tv_nsec.into();
    stat.st_mtime = statx.stx_mtime.tv_sec;
    stat.st_mtime_nsec = statx.stx_mtime.tv_nsec.into();
    stat.st_ctime = statx.stx_ctime.tv_sec;
    stat.st_ctime_nsec = statx.stx_ctime.tv_nsec.into();
}

fn statx(
    host: &Host,
    dfd: c_int,
    path: &CStr,
    flags: c_int,
    stat: &mut libc::stat,
) -> io::Result<()> {
    let mut buf: libc::statx = swoole_rs_corebase::sys::zeroed();
    statx_into(host, dfd, path, flags, &mut buf)?;
    statx_to_stat(&buf, stat);
    Ok(())
}

/// `fstat(2)` of `fd` into `stat`.
/// # Errors
/// The ring could not read the file metadata; `stat` is unchanged.
pub fn fstat(host: &Host, fd: c_int, stat: &mut libc::stat) -> io::Result<()> {
    statx(host, fd, c"", libc::AT_EMPTY_PATH, stat)
}

/// `stat(2)` of `path` into `stat`; upstream's ring `lstat` is this too.
/// # Errors
/// The ring could not read the file metadata; `stat` is unchanged.
pub fn stat(host: &Host, path: &CStr, stat: &mut libc::stat) -> io::Result<()> {
    statx(host, libc::AT_FDCWD, path, libc::AT_SYMLINK_NOFOLLOW, stat)
}

/// Translate a blocking waitpid to waitid. Stop and continue notifications
/// supplement exit notifications. Waitid-only flags are not waitpid options.
fn wait_request(
    pid: libc::pid_t,
    options: c_int,
) -> Result<(libc::idtype_t, libc::id_t, c_int), c_int> {
    const ALLOWED: c_int =
        libc::WUNTRACED | libc::WCONTINUED | libc::__WNOTHREAD | libc::__WCLONE | libc::__WALL;
    if options & !ALLOWED != 0 {
        return Err(libc::EINVAL);
    }
    let (kind, id) = match pid {
        1.. => (libc::P_PID, pid.cast_unsigned()),
        -1 => (libc::P_ALL, 0),
        libc::pid_t::MIN => return Err(libc::ESRCH),
        // Group zero means the caller's process group.
        _ => (libc::P_PGID, pid.unsigned_abs()),
    };
    Ok((kind, id, options | libc::WEXITED))
}

/// `waitpid` through `IORING_OP_WAITID`; `WNOHANG` stays a plain waitpid(2).
/// # Errors
/// The wait failed; the status word is unchanged.
pub fn waitpid(
    host: &Host,
    pid: libc::pid_t,
    stat_loc: Option<&mut c_int>,
    options: c_int,
    timeout: f64,
) -> io::Result<libc::pid_t> {
    if options & libc::WNOHANG != 0 {
        return os::waitpid(pid, stat_loc, options).map(|child| child.unwrap_or(0));
    }
    let (idtype, id, options) = wait_request(pid, options).map_err(|error| {
        set_errno(error);
        io::Error::from_raw_os_error(error)
    })?;
    let mut info = ChildInfo::default();
    waitid(host, idtype, id, options, &mut info, timeout)?;
    // The kernel filled `info` for a waited child.
    let [_, _, code] = info.head;
    if let Some(stat_loc) = stat_loc {
        *stat_loc = wait_status(code, info.child.status);
    }
    Ok(info.child.pid)
}

/// poll(2) of one descriptor; `timeout` 0 polls without the ring.
/// # Errors
/// The poll failed, including a linked timeout expiring.
pub fn poll(host: &Host, pollfd: &mut libc::pollfd, timeout: c_int) -> io::Result<c_int> {
    if timeout == 0 {
        return os::poll(core::slice::from_mut(pollfd), timeout);
    }
    let (descriptor, events) = (pollfd.fd, pollfd.events);
    let rc = poll_add(
        host,
        descriptor,
        events.cast_unsigned().into(),
        f64::from(timeout) / 1000.0,
    )?;
    if rc > 0 {
        let revents = rc.c_cast::<libc::c_short>();
        pollfd.revents = revents;
        return Ok(1);
    }
    Ok(rc)
}

#[cfg(test)]
mod ported;

/// A ring host for tests, shared with the TLS transport's.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use std::cell::RefCell;

    pub(crate) const TEST_HTTP_DOMAIN: &str = "www.gov.cn";
    pub(crate) const TEST_HTTP_EXPECT: &str = "Location: https://www.gov.cn/";
    /// The request generated by upstream's `http_get_request(TEST_HTTP_DOMAIN, "/")`.
    pub(crate) const HTTP_REQUEST: &str = "GET / HTTP/1.1\r\nHost: www.gov.cn\r\nConnection: close\r\nUser-Agent: Mozilla/5.0 (Windows NT \
        10.0; WOW64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/51.0.2704.106 Safari/537.36\r\n\r\n";

    /// A loopback HTTP origin for the upstream redirect cases.
    pub(crate) fn redirect_origin() -> (u16, std::thread::JoinHandle<()>) {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let peer = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut headers = BufReader::new(&stream).lines().map(Result::unwrap);
            assert_eq!(headers.next().unwrap(), "GET / HTTP/1.1");
            let host = headers
                .take_while(|line| !line.is_empty())
                .filter_map(|line| line.strip_prefix("Host: ").map(str::to_owned))
                .last()
                .unwrap();
            let response = format!(
                "HTTP/1.1 301 Moved Permanently\r\nLocation: https://{host}/\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
            );
            stream.write_all(response.as_bytes()).unwrap();
        });
        (port, peer)
    }

    // A host without coroutines: "suspending" drives the ring until the event
    // completes, which is what the reactor and the scheduler do together.
    thread_local! {
        static ENGINE: RefCell<Option<Rc<Uring>>> = const { RefCell::new(None) };
    }
    extern "C" fn current() -> *mut c_void {
        ptr::dangling_mut()
    }
    fn instance() -> Option<Rc<Uring>> {
        ENGINE.with_borrow(Clone::clone)
    }
    fn suspend(_coroutine: *mut c_void, _event: u64, _arm: &mut dyn FnMut(Waker)) {
        let engine = instance().expect("a test engine");
        engine.submit_queued();
        while engine.task_num() > 0 {
            if let Err(error) = engine
                .ring
                .with_box(|ring| ring.submit_and_wait(1))
                .expect("live test ring")
            {
                assert_eq!(
                    error.kind(),
                    io::ErrorKind::Interrupted,
                    "wait for a test completion: {error}"
                );
            }
            wakeup(&engine);
        }
    }
    fn resume(_waker: Waker) {}
    fn event_running() -> bool {
        false
    }
    fn submit_failed() {}
    fn timeout_full(_fd: c_int) {}
    pub(crate) static HOST: Host = Host {
        current,
        instance,
        suspend,
        resume,
        event_running,
        submit_failed,
        timeout_full,
    };

    pub(crate) fn with_engine(test: impl FnOnce()) {
        with_config(Config::default(), test);
    }

    /// An engine as `SwooleG.iouring_*` configures it, for `test`.
    pub(crate) fn with_config(config: Config, test: impl FnOnce()) {
        with_host(config, &HOST, test);
    }

    pub(super) fn with_host(config: Config, host: &'static Host, test: impl FnOnce()) {
        let opened = open(config, host);
        assert_eq!(opened.status, Ok(()), "io_uring is available");
        ENGINE.set(opened.uring);
        test();
        ENGINE.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        running: bool,
        used: usize,
        results: Vec<c_int>,
        trace: Vec<String>,
    }

    impl Submitter for Recorder {
        fn event_running(&mut self) -> bool {
            self.trace.push("running".into());
            self.running
        }
        fn sq_used(&mut self) -> usize {
            self.trace.push("sq:used".into());
            self.used
        }
        fn submit(&mut self) -> io::Result<()> {
            self.trace.push("submit".into());
            let result = self.results.remove(0);
            if result < 0 {
                Err(io::Error::from_raw_os_error(-result))
            } else {
                Ok(())
            }
        }
        fn failed(&mut self) {
            self.trace.push("submit:error".into());
        }
    }

    fn submitted(running: bool, used: usize, results: &[c_int], immediately: bool) -> Vec<String> {
        let mut ring = Recorder {
            running,
            used,
            results: results.to_vec(),
            ..Recorder::default()
        };
        submit(&mut ring, immediately);
        ring.trace
    }

    // The hooks unit-test binary does not link native/corebase/switches.cc.
    // Supply its one u64 for these tests, selecting stack contexts.
    #[unsafe(export_name = "swr_cpp_switches")]
    static TEST_SWITCHES: u64 = 0;

    // Keep close(-1) on its own coroutine stack until the reactor reaps it.
    // This host batches like a running reactor over the test thread's real ring.
    static BATCH: Host = Host {
        current: crate::iouring::HOST.current,
        suspend: crate::iouring::HOST.suspend,
        resume: Waker::wake,
        event_running: || true,
        ..testing::HOST
    };

    thread_local! {
        static COMPLETIONS: Cell<Vec<(usize, Option<c_int>, c_int)>> = const { Cell::new(Vec::new()) };
    }

    fn enqueue_close(index: usize) {
        let id = swoole_rs_corebase::coroutine::spawn(move || {
            let result = close_fd(&BATCH, -1);
            let error = errno();
            let code = result.err().and_then(|e| e.raw_os_error());
            COMPLETIONS.with(|done| done.with_taken(|v| v.push((index, code, error))));
        });
        assert!(id > 0);
    }

    fn check_batch(count: usize, enqueue: impl FnOnce(&Uring)) {
        let config = Config {
            entries: 64,
            ..Config::default()
        };
        testing::with_host(config, &BATCH, || {
            let engine = (BATCH.instance)().unwrap();
            enqueue(&engine);
            assert!(
                COMPLETIONS.take().is_empty(),
                "all requests must be queued before resuming"
            );
            assert_eq!(engine.task_num() as usize, count);

            let started = std::time::Instant::now();
            let mut fds = [libc::pollfd {
                fd: engine.fd(),
                events: libc::POLLIN,
                revents: 0,
            }];
            while engine.task_num() > 0 {
                assert!(
                    started.elapsed().as_secs() < 5,
                    "reactor stopped making progress"
                );
                engine.submit_queued();
                if let Err(error) = os::poll(&mut fds, 1) {
                    assert_eq!(error.kind(), io::ErrorKind::Interrupted);
                }
                wakeup(&engine);
            }
            let mut seen = vec![0; count];
            for (index, result, error) in COMPLETIONS.take() {
                assert_eq!(result, Some(libc::EBADF));
                assert_eq!(error, libc::EBADF);
                seen[index] += 1;
            }
            assert_eq!(seen, vec![1; count]);
            assert_eq!(engine.waiting_num(), 0);
        });
    }

    #[test]
    fn submit_completion_backpressure() {
        check_batch(512, |_| {
            for i in 0..512 {
                enqueue_close(i);
            }
        });
    }

    #[test]
    fn submit_busy_returns_to_reactor() {
        check_batch(2, |engine| {
            enqueue_close(0);
            let queued = engine.sq().0;
            assert_eq!(queued, 1);
            // Inject EBUSY at the submit boundary for the single-entry batch.
            // A retry on this turn would exhaust the recorder's one result.
            assert_eq!(submitted(true, queued, &[-libc::EBUSY], true), ["submit"]);
            assert_eq!(engine.sq().0, 1);
            enqueue_close(1);
            assert_eq!(engine.sq().0, 2);
        });
    }

    // The hooks ordered gate's io_uring submit scenarios, against upstream's order.
    #[test]
    fn submit_batches_and_retries_in_upstream_order() {
        let (busy, intr, again) = (-libc::EBUSY, -libc::EINTR, -libc::EAGAIN);
        assert_eq!(
            submitted(true, 16, &[0], false),
            ["running", "sq:used", "submit"],
            "a full batch"
        );
        assert_eq!(
            submitted(true, 15, &[0], false),
            ["running", "sq:used"],
            "deferred"
        );
        assert_eq!(
            submitted(false, 15, &[0], false),
            ["running", "submit"],
            "loop not running"
        );
        assert_eq!(
            submitted(true, 16, &[again], true),
            ["submit"],
            "EAGAIN waits"
        );
        assert_eq!(
            submitted(true, 16, &[busy, 1], true),
            ["submit"],
            "EBUSY leaves the request for the next reactor turn"
        );
        assert_eq!(
            submitted(true, 16, &[intr, 1], true),
            ["submit", "submit"],
            "EINTR retries"
        );
        assert_eq!(
            submitted(true, 16, &[-libc::EINVAL], true),
            ["submit", "submit:error"],
            "other errors log"
        );
        assert_eq!(
            submitted(true, 16, &[intr, intr, again], true),
            ["submit", "submit", "submit"],
            "retries end at EAGAIN"
        );
        assert_eq!(
            submitted(true, 16, &[intr, intr, 2], true),
            ["submit", "submit", "submit"],
            "retries end at success"
        );
        assert_eq!(
            submitted(true, 16, &[intr, busy, 2], false),
            ["running", "sq:used", "submit", "submit"],
            "even a full batch yields after EINTR then EBUSY"
        );
        assert_eq!(submitted(true, 16, &[0], true), ["submit"], "immediately");
    }

    #[test]
    fn timespec_matches_double_to_timespec() {
        let ts = timespec(1.5);
        assert_eq!((ts.tv_sec, ts.tv_nsec), (1, 500_000_000), "1.5s");
        let ts = timespec(0.001);
        assert_eq!(ts.tv_sec, 0, "whole seconds");
        assert!((999_999..=1_000_000).contains(&ts.tv_nsec), "1ms in ns");
    }

    #[test]
    fn entries_round_up_to_a_power_of_two() {
        assert_eq!(ring_entries(0), QUEUE_SIZE, "unset keeps the default");
        assert_eq!(ring_entries(1), 64, "at least 64");
        assert_eq!(ring_entries(65), 128, "rounded up");
        assert_eq!(ring_entries(4096), 4096, "a power of two stays");
    }

    #[test]
    fn wait_status_matches_the_wait_macros() {
        let exited = wait_status(libc::CLD_EXITED, 3);
        assert!(
            libc::WIFEXITED(exited) && libc::WEXITSTATUS(exited) == 3,
            "exited"
        );
        let killed = wait_status(libc::CLD_KILLED, libc::SIGKILL);
        assert!(
            libc::WIFSIGNALED(killed) && libc::WTERMSIG(killed) == libc::SIGKILL,
            "killed"
        );
        assert!(
            libc::WCOREDUMP(wait_status(libc::CLD_DUMPED, libc::SIGSEGV)),
            "dumped"
        );
        assert!(
            libc::WIFSTOPPED(wait_status(libc::CLD_STOPPED, libc::SIGSTOP)),
            "stopped"
        );
        assert!(
            libc::WIFCONTINUED(wait_status(libc::CLD_CONTINUED, 0)),
            "continued"
        );
    }

    #[test]
    fn wait_creation_failure_retains_error_and_outputs() {
        let host = Host {
            instance: || None,
            ..testing::HOST
        };
        let mut status = 123;
        let mut fd = libc::pollfd {
            fd: -1,
            events: libc::POLLIN,
            revents: libc::POLLOUT,
        };
        let word = Arc::new(LockWord::Private(std::sync::atomic::AtomicU32::new(1)));
        set_errno(libc::EPERM);
        let errors = [
            waitpid(&host, -1, Some(&mut status), 0, 1.0).unwrap_err(),
            poll(&host, &mut fd, 1000).unwrap_err(),
            futex_wait(&host, &word, -1.0).unwrap_err(),
            futex_wakeup(&host, &word).unwrap_err(),
        ];
        set_errno(libc::EINTR);
        for error in errors {
            assert_eq!(error.raw_os_error(), Some(libc::EPERM));
        }
        assert_eq!(status, 123);
        assert_eq!(fd.revents, libc::POLLOUT);
        assert_eq!(word.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    #[test]
    fn blocking_waits_select_the_requested_children_and_always_report_exit() {
        for (pid, kind, id) in [
            (23, libc::P_PID, 23),
            (-1, libc::P_ALL, 0),
            (0, libc::P_PGID, 0),
            (-23, libc::P_PGID, 23),
        ] {
            for flags in [
                0,
                libc::WUNTRACED | libc::WCONTINUED,
                libc::__WCLONE | libc::__WNOTHREAD | libc::__WALL,
            ] {
                assert_eq!(
                    wait_request(pid, flags),
                    Ok((kind, id, flags | libc::WEXITED))
                );
            }
        }
    }

    #[test]
    fn invalid_waits_return_before_opening_the_ring() {
        let host = Host {
            instance: || panic!("invalid waits must not create a ring"),
            ..testing::HOST
        };
        for (pid, options, expected) in [
            (-1, libc::WEXITED, libc::EINVAL),
            (0, libc::WNOWAIT, libc::EINVAL),
            (libc::pid_t::MIN, libc::WNOWAIT, libc::EINVAL),
            (libc::pid_t::MIN, 0, libc::ESRCH),
        ] {
            let mut status = 0x9501;
            let error = waitpid(&host, pid, Some(&mut status), options, 2.0).unwrap_err();
            assert_eq!(error.raw_os_error(), Some(expected));
            assert_eq!(errno(), expected);
            assert_eq!(status, 0x9501);
        }
    }

    #[test]
    fn immediate_waits_bypass_the_ring_and_retain_results() {
        let host = Host {
            instance: || panic!("immediate waits must not create a ring"),
            ..testing::HOST
        };
        let mut fd = libc::pollfd {
            fd: -1,
            events: libc::POLLIN,
            revents: libc::POLLOUT,
        };
        assert_eq!(poll(&host, &mut fd, 0).unwrap(), 0);
        assert_eq!(fd.revents, 0);
        let mut status = 123;
        let error = waitpid(
            &host,
            libc::pid_t::MAX,
            Some(&mut status),
            libc::WNOHANG,
            -1.0,
        )
        .unwrap_err();
        assert_eq!(status, 123);
        set_errno(libc::EINTR);
        assert_eq!(error.raw_os_error(), Some(libc::ECHILD));
    }

    #[test]
    fn transfer_creation_errors_retain_errno_and_buffers() {
        let host = Host {
            instance: || {
                set_errno(libc::EPERM);
                None
            },
            ..testing::HOST
        };
        let mut buffer = [7_u8, 8];
        let mut message_buffer = [9_u8, 10];
        let output = [std::io::IoSlice::new(b"xy")];
        let mut input = [std::io::IoSliceMut::new(&mut message_buffer)];
        let message = SendMessage::new(&output);
        let mut received = RecvMessage::new(&mut input);
        let mut address = SocketAddress {
            len: 16,
            ..SocketAddress::default()
        };
        let errors = [
            read(&host, -1, &mut buffer, -1.0).unwrap_err(),
            recv(&host, -1, &mut buffer, 0, -1.0).unwrap_err(),
            write(&host, -1, b"xy", -1.0).unwrap_err(),
            send(&host, -1, b"xy", 0, -1.0).unwrap_err(),
            sendto(&host, -1, b"xy", &address, -1.0).unwrap_err(),
            sendmsg(&host, -1, &message, 0, -1.0).unwrap_err(),
            recvmsg(&host, -1, &mut received, 0, -1.0).unwrap_err(),
            writev(&host, -1, &output, -1.0).unwrap_err(),
            readv(&host, -1, &mut [ReadVec::new(&mut buffer)], -1.0).unwrap_err(),
            accept(&host, -1, &mut address, 0, -1.0).unwrap_err(),
            connect(&host, -1, &address, -1.0).unwrap_err(),
        ];
        set_errno(libc::EINTR);
        for error in errors {
            assert_eq!(error.raw_os_error(), Some(libc::EPERM));
        }
        assert_eq!(buffer, [7, 8]);
        assert_eq!(message_buffer, [9, 10]);
        assert_eq!(address.len, 16);
    }

    #[test]
    fn byte_counts_keep_eof_partial_success_and_completion_errors() {
        set_errno(libc::EINTR);
        assert_eq!(byte_count(complete(0, true)).unwrap(), 0);
        assert_eq!(byte_count(complete(3, true)).unwrap(), 3);
        assert_eq!(errno(), libc::EINTR);
        let error = byte_count(complete(-(libc::ECANCELED as isize), true)).unwrap_err();
        set_errno(libc::EBADF);
        assert_eq!(error.raw_os_error(), Some(libc::ETIMEDOUT));
    }

    #[test]
    fn filesystem_creation_failure_retains_error() {
        let host = Host {
            instance: || None,
            ..testing::HOST
        };
        set_errno(libc::EPERM);
        let error = open_file(&host, c"unused", libc::O_RDONLY, 0).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::EPERM));
        let mut metadata: libc::stat = os::zeroed();
        metadata.st_size = 123;
        let error = fstat(&host, -1, &mut metadata).unwrap_err();
        assert_eq!(metadata.st_size, 123);
        set_errno(libc::EINTR);
        assert_eq!(error.raw_os_error(), Some(libc::EPERM));
    }

    #[test]
    fn filesystem_errors_retain_errno_and_leave_stat_untouched() {
        testing::with_engine(|| {
            set_errno(0);
            let error = fsync(&testing::HOST, -1).unwrap_err();
            assert_eq!(error.raw_os_error(), Some(libc::EBADF));
            assert_eq!(errno(), libc::EBADF);
            let mut metadata: libc::stat = os::zeroed();
            metadata.st_size = 123;
            metadata.st_mode = 0o640;
            let error = fstat(&testing::HOST, -1, &mut metadata).unwrap_err();
            assert_eq!(error.raw_os_error(), Some(libc::EBADF));
            assert_eq!(metadata.st_size, 123);
            assert_eq!(metadata.st_mode, 0o640);
            set_errno(libc::EINTR);
            assert_eq!(error.raw_os_error(), Some(libc::EBADF));
        });
    }

    #[test]
    fn completion_error_survives_errno_changes() {
        for (completion, expected) in [
            (-libc::EBADF, libc::EBADF),
            (-libc::ECANCELED, libc::ETIMEDOUT),
            (-libc::ETIME, libc::ETIME),
        ] {
            let result = complete(completion as isize, true);
            assert_eq!(errno(), expected);
            set_errno(libc::EINTR);
            assert_eq!(
                file_status(result).unwrap_err().raw_os_error(),
                Some(expected)
            );
        }
        set_errno(libc::EINTR);
        assert_eq!(complete(0, true).unwrap(), 0);
        assert_eq!(complete(123, true).unwrap(), 123);
        assert_eq!(errno(), libc::EINTR);
    }

    /// A completion reaches its request's slot by number: it takes the parked waker
    /// and leaves the result, which closing takes and frees the storage for reuse. A
    /// number closed before its completion stays taken until that arrives. An unknown
    /// number reaches nothing.
    #[test]
    fn slots_number_requests_until_closed() {
        let mut slots = Slots::default();
        let (first, second) = (slots.open().unwrap(), slots.open().unwrap());
        assert_ne!(first, second);
        if let Some(slot) = slots.slot(second) {
            slot.waker = Some(Waker::NONE);
        }
        assert_eq!(slots.complete(second, 7), Some(Waker::NONE));
        assert_eq!(slots.complete(first, 3), None, "nothing parked");
        assert_eq!(slots.complete(99, 1), None, "an unknown number");
        assert_eq!(slots.close(second), Some(7));
        let recycled = slots.open().unwrap();
        assert_ne!(
            recycled, second,
            "late cancellation cannot match a new request"
        );
        assert!(slots.slot(second).is_none());
        assert!(
            slots.close(recycled).is_none(),
            "closed before its completion"
        );
        let third = slots.open().unwrap();
        assert!(
            third != first && third != second,
            "an abandoned number stays taken"
        );
        assert_eq!(
            slots.complete(recycled, 9),
            None,
            "its completion wakes nothing"
        );
        assert_ne!(
            slots.open().unwrap(),
            recycled,
            "the next use has a fresh number"
        );
        assert_eq!(slots.close(first), Some(3));
    }

    #[test]
    fn abandoned_futex_wait_keeps_its_word_until_the_original_completion() {
        testing::with_config(
            Config {
                probe_futex: true,
                ..Config::default()
            },
            || {
                let engine = (testing::HOST.instance)().unwrap();
                let early = Host {
                    suspend: |_, _, _| {},
                    ..testing::HOST
                };
                let word = Arc::new(LockWord::Private(std::sync::atomic::AtomicU32::new(1)));
                let owner = Arc::downgrade(&word);
                assert_eq!(futex_wait(&early, &word, -1.0).unwrap(), 0);
                drop(word);
                let id = engine.with_slots(|slots| {
                    slots
                        .slots
                        .iter()
                        .find(|slot| slot.abandoned && slot.futex.is_some())
                        .unwrap()
                        .id
                });
                assert_eq!(
                    owner.strong_count(),
                    1,
                    "the original request owns the word"
                );
                engine.push(&[opcode::AsyncCancel::new(id)
                    .build()
                    .user_data(TIMEOUT_EVENT)]);
                let results = engine
                    .ring
                    .with_box(|ring| {
                        ring.submit_and_wait(2).unwrap();
                        ring.completion()
                            .map(|entry| (entry.user_data(), entry.result()))
                            .collect::<Vec<_>>()
                    })
                    .unwrap();
                assert!(results.contains(&(id, -libc::ECANCELED)), "{results:?}");
                assert!(
                    results
                        .iter()
                        .any(|&(event, result)| event == TIMEOUT_EVENT && result >= 0),
                    "{results:?}"
                );
                assert_eq!(owner.strong_count(), 1);
                engine.with_slots(|slots| slots.complete(id, -(libc::ECANCELED as isize)));
                assert_eq!(owner.strong_count(), 0, "the original CQE released it");
            },
        );
    }

    #[test]
    fn forced_shutdown_drops_only_confirmed_or_unpublished_futex_owners() {
        let word = || Arc::new(LockWord::Private(std::sync::atomic::AtomicU32::new(0)));
        let (queued, finished, unconfirmed) = (word(), word(), word());
        testing::with_engine(|| {
            let engine = (testing::HOST.instance)().unwrap();
            let slot = |word: &Arc<LockWord>| {
                engine.with_slots(|slots| {
                    let id = slots.open().unwrap();
                    slots.slot(id).unwrap().futex = Some(Arc::clone(word));
                    id
                })
            };
            let id = slot(&queued);
            engine.waiting.with_taken(|queue| {
                queue.push_back(Request {
                    entry: opcode::Nop::new().build().user_data(id),
                    timeout: None,
                });
            });
            engine.push(&[opcode::FutexWake::new(
                finished.as_ptr(),
                1,
                FUTEX_BITSET_MATCH_ANY,
                FUTEX2_SIZE_U32,
            )
            .build()
            .user_data(slot(&finished))]);
            engine
                .ring
                .with_box(|ring| ring.submit_and_wait(1))
                .unwrap()
                .unwrap();
            // This SQE has no CQE. Teardown must not submit it to infer completion.
            engine.push(&[opcode::FutexWake::new(
                unconfirmed.as_ptr(),
                1,
                FUTEX_BITSET_MATCH_ANY,
                FUTEX2_SIZE_U32,
            )
            .build()
            .user_data(slot(&unconfirmed))]);
        });
        assert_eq!(Arc::strong_count(&queued), 1);
        assert_eq!(Arc::strong_count(&finished), 1);
        assert_eq!(Arc::strong_count(&unconfirmed), 2);
    }

    #[test]
    fn closing_a_waiting_request_discards_only_its_unpublished_entries() {
        testing::with_engine(|| {
            let engine = (testing::HOST.instance)().unwrap();
            let queued = engine.with_slots(Slots::open).unwrap();
            let published = engine.with_slots(Slots::open).unwrap();
            engine.waiting.with_taken(|queue| {
                queue.push_back(Request {
                    entry: opcode::Nop::new().build().user_data(queued),
                    timeout: Some(opcode::Nop::new().build().user_data(TIMEOUT_EVENT)),
                });
            });
            engine.push(&[opcode::Nop::new().build().user_data(published)]);
            engine.task_num.set(2);
            assert!(engine.close_request(published).is_none());
            assert_eq!(engine.waiting_num(), 1);
            assert_eq!(engine.task_num(), 2, "a published request awaits its CQE");
            assert!(engine.close_request(queued).is_none());
            assert_eq!(engine.waiting_num(), 0);
            assert_eq!(engine.task_num(), 1);
            let reused = engine.with_slots(Slots::open).unwrap();
            assert_eq!(reused.c_cast::<u32>(), queued.c_cast::<u32>());
            assert_ne!(reused, queued, "a pending cancel still targets the old id");
            engine
                .ring
                .with_box(|ring| ring.submit_and_wait(1))
                .unwrap()
                .unwrap();
            assert!(wakeup(&engine));
            assert_eq!(
                engine.task_num(),
                0,
                "only the original CQE retires the published operation"
            );
            assert!(engine.with_slots(|slots| slots.slot(published).is_none()));
        });
    }

    #[test]
    fn completion_maps_cancel_to_timeout() {
        assert_eq!(complete(5, true).unwrap_or(-1), 5, "success passes through");
        assert_eq!(
            complete(-(libc::ECANCELED as isize), true).unwrap_or(-1),
            -1,
            "failure is -1"
        );
        assert_eq!(errno(), libc::ETIMEDOUT, "linked timeout");
        assert_eq!(
            complete(-(libc::ECANCELED as isize), false)
                .unwrap_err()
                .raw_os_error(),
            Some(libc::ECANCELED)
        );
        assert_eq!(
            complete(-(libc::EBADF as isize), true).unwrap_or(-1),
            -1,
            "failure is -1"
        );
        assert_eq!(errno(), libc::EBADF, "other errors pass through");
    }

    #[test]
    fn sleep_retains_the_ambient_errno_contract() {
        let host = Host {
            instance: || None,
            ..testing::HOST
        };
        for code in [libc::ETIME, 0, libc::EPERM, libc::ETIMEDOUT] {
            set_errno(code);
            let result = sleep(&host, 0.1);
            assert_eq!(errno(), code);
            set_errno(libc::EINTR);
            if code == libc::ETIME {
                assert!(result.is_ok());
            } else {
                assert_eq!(result.unwrap_err().raw_os_error(), Some(code));
            }
        }
    }

    #[test]
    fn sendfile_empty_and_creation_failure_leave_offset_unchanged() {
        let host = Host {
            instance: || {
                set_errno(libc::EPERM);
                None
            },
            ..testing::HOST
        };
        let mut offset = 9;
        set_errno(libc::EINTR);
        assert_eq!(
            sendfile(&host, -1, -1, Some(&mut offset), 0, 1.0).unwrap(),
            0
        );
        assert_eq!(errno(), 0);
        let error = sendfile(&host, -1, -1, Some(&mut offset), 1, 1.0).unwrap_err();
        assert_eq!(errno(), libc::EPERM);
        set_errno(libc::EBADF);
        assert_eq!(error.raw_os_error(), Some(libc::EPERM));
        assert_eq!(offset, 9);
    }

    #[test]
    fn splice_copy_retains_chunk_offsets_and_short_output() {
        let mut reads = Vec::new();
        let mut writes = Vec::new();
        let mut waits = 0;
        let copied = splice_copy(
            9,
            4,
            Some(7),
            |from, count| {
                reads.push((from, count));
                Ok(count as usize)
            },
            |count| {
                writes.push(count);
                match writes.len() {
                    1 => Ok(3),
                    2 => Err(io::Error::from_raw_os_error(libc::EAGAIN)),
                    _ => Ok(count as usize),
                }
            },
            || {
                waits += 1;
                Ok(1)
            },
        );
        assert_eq!(copied, (9, 0, 0));
        assert_eq!(reads, [(7, 4), (11, 4), (15, 1)]);
        assert_eq!(writes, [4, 1, 1, 4, 1]);
        assert_eq!(waits, 1);
    }

    #[test]
    fn splice_copy_keeps_progress_on_wait_failure() {
        let mut first = true;
        let result = splice_copy(
            8,
            4,
            None,
            |from, count| {
                assert_eq!((from, count), (-1, 4));
                Ok(4)
            },
            |_| {
                if std::mem::take(&mut first) {
                    Ok(2)
                } else {
                    Err(io::Error::from_raw_os_error(libc::EAGAIN))
                }
            },
            || Err(io::Error::from_raw_os_error(libc::ETIMEDOUT)),
        );
        assert_eq!(result, (2, 2, libc::ETIMEDOUT));
    }

    #[test]
    fn splice_copy_preserves_first_errors_and_later_progress() {
        for write_fails in [false, true] {
            for first in [false, true] {
                for eof in [false, true] {
                    let mut read_calls = 0;
                    let mut write_calls = 0;
                    let failure = || {
                        set_errno(libc::EIO);
                        if eof {
                            Ok(0)
                        } else {
                            Err(io::Error::last_os_error())
                        }
                    };
                    let result = splice_copy(
                        8,
                        4,
                        None,
                        |_, _| {
                            read_calls += 1;
                            if !write_fails && (first || read_calls > 1) {
                                failure()
                            } else {
                                Ok(4)
                            }
                        },
                        |_| {
                            write_calls += 1;
                            if write_fails && (first || write_calls > 1) {
                                failure()
                            } else {
                                Ok(4)
                            }
                        },
                        || unreachable!(),
                    );
                    let error = if eof && !write_fails { 0 } else { libc::EIO };
                    assert_eq!(
                        result,
                        (
                            if first { 0 } else { 4 },
                            if write_fails { 4 } else { 0 },
                            error
                        )
                    );
                    assert_eq!(read_calls, if first { 1 } else { 2 });
                    assert_eq!(
                        write_calls,
                        if write_fails {
                            read_calls
                        } else {
                            read_calls - 1
                        }
                    );
                }
            }
        }
    }
}
