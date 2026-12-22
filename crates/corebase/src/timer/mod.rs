//! Thread-confined indexed timer queue; native code retains callbacks and tokens.
#![expect(
    clippy::disallowed_types,
    reason = "existing uses; tools/budget.py counts them down (docs/migration.md#data-layout)"
)]
mod heap;
mod runtime;
pub use runtime::*;
mod owner;
mod wrapper;
pub use crate::sys::Deadline;
pub use owner::Owner;
use std::collections::HashMap;
use std::ffi::c_void;
use std::hash::{BuildHasherDefault, Hasher};
use std::{mem, ptr};
pub use wrapper::{
    Held, add_fn, add_fn_sec, add_owned, cancel_held, cancel_issued, del_disarmed, del_id,
    delay_held, delete_held, firing, owner_reinit, php, schedule_owned, swoole_timer_clear,
    swoole_timer_create, swoole_timer_free, swoole_timer_get_next_msec, swoole_timer_is_available,
    swoole_timer_select, thread_timer_count, thread_timer_detached, thread_timer_reinit,
};
pub use wrapper::{swoole_timer_exists, swoole_timer_get};

/// A system timer can predate a temporary reactor and outlive it.
pub(crate) fn owns_alarm() -> bool {
    wrapper::current().is_some_and(Owner::owns_alarm)
}

/// Disarm `ITIMER_REAL` before resetting signals, even if another handler took `SIGALRM`.
pub(crate) fn free_system_timer() {
    if wrapper::current().is_some_and(Owner::uses_system_timer) {
        swoole_timer_free();
    }
}

/// Smallest interval accepted by Swoole's millisecond timers.
pub const MIN_MS: i32 = 1;
pub const MIN_SEC: f64 = MIN_MS as f64 / 1000.0;

/// What a queue operation did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Empty,
    Deferred,
    Release,
    ReleaseOverflow,
    Invalid,
    Overflow,
    NoMem,
    Busy,
    NotFound,
    Closing,
    #[cfg(test)]
    Capacity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimerView {
    pub id: i64,
    pub deadline: i64,
    pub interval: i64,
    pub exec_count: u64,
    pub birth_round: u64,
    pub removed: bool,
    /// Upstream's `type == TYPE_PHP`: a PHP callable node. In the padding after
    /// `removed`, so the heap entry stays 56 bytes.
    pub php: bool,
    pub token: *mut c_void,
}

const _: () = assert!(
    mem::size_of::<TimerView>() == 56,
    "a heap entry stays 56 bytes"
);
impl Default for TimerView {
    fn default() -> Self {
        Self {
            id: 0,
            deadline: 0,
            interval: 0,
            exec_count: 0,
            birth_round: 0,
            removed: false,
            php: false,
            token: ptr::null_mut(),
        }
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TimerStats {
    pub count: usize,
    pub round: u64,
    pub active_id: i64,
    pub selecting: bool,
    pub closing: bool,
}

// Keys are internally allocated monotonic IDs, never caller-selected hash keys.
// A multiplicative integer hash distributes both bucket and control-byte bits
// without SipHash's byte-message machinery. This is not a general-purpose hasher.
#[derive(Default)]
struct TimerIdHasher(u64);
impl Hasher for TimerIdHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(byte);
        }
    }
    fn write_i64(&mut self, id: i64) {
        self.0 = id.cast_unsigned();
    }
    fn finish(&self) -> u64 {
        self.0.wrapping_mul(0x9e37_79b9_7f4a_7c15)
    }
}

#[derive(Default)]
pub struct Timer {
    heap: heap::Heap,
    positions: HashMap<i64, usize, BuildHasherDefault<TimerIdHasher>>,
    last_id: i64,
    round: u64,
    last_time: i64,
    captured: i64,
    active_id: i64,
    selecting: bool,
    closing: bool,
}
impl Timer {
    fn index(&self, id: i64) -> Option<usize> {
        self.positions
            .get(&id)
            .and_then(|&slot| self.heap.position(slot))
    }
    fn find(&self, id: i64) -> Option<(usize, TimerView)> {
        let index = self.index(id)?;
        Some((index, *self.heap.get(index)?))
    }
    fn detach(&mut self, index: usize) -> Option<TimerView> {
        let entry = self.heap.swap_remove(index)?;
        self.positions.remove(&entry.id);
        Some(entry)
    }
}

/// The queue's operations, which `corebase::timer`'s owner calls directly
/// (docs/timer-abi-v1.md). One whose only success is `Status::Ok` returns a `Result`;
/// the others return a status and, where the operation has one, a view (the default
/// when it has none).
impl Timer {
    /// Adds a node due `delay` after `now`, repeating when `persistent`, whose token
    /// `token` makes once the queue has room for it: a refused add makes none.
    /// # Errors
    /// `Invalid`, `Closing`, `Overflow` or `NoMem`, adding nothing.
    pub fn add(
        &mut self,
        now: i64,
        delay: i64,
        persistent: bool,
        token: impl FnOnce() -> *mut c_void,
    ) -> Result<TimerView, Status> {
        self.add_marked(now, delay, persistent, false, self.round, token)
    }

    /// [`Self::add`] of a node whose view says whether it is a PHP callable's.
    /// # Errors
    /// As [`Self::add`].
    pub(crate) fn add_marked(
        &mut self,
        now: i64,
        delay: i64,
        persistent: bool,
        php: bool,
        birth_round: u64,
        token: impl FnOnce() -> *mut c_void,
    ) -> Result<TimerView, Status> {
        if now < 0 || delay <= 0 {
            return Err(Status::Invalid);
        }
        if self.closing {
            return Err(Status::Closing);
        }
        if now < self.last_time {
            return Err(Status::Invalid);
        }
        let Some(deadline) = now.checked_add(delay) else {
            return Err(Status::Overflow);
        };
        let Some(id) = self.last_id.checked_add(1) else {
            return Err(Status::Overflow);
        };
        if self.heap.len() >= (isize::MAX as usize) / mem::size_of::<TimerView>() {
            return Err(Status::Overflow);
        }
        if self.heap.try_reserve(1).is_err() || self.positions.try_reserve(1).is_err() {
            return Err(Status::NoMem);
        }
        let token = token();
        if token.is_null() {
            return Err(Status::Invalid);
        }
        let view = TimerView {
            id,
            deadline,
            interval: if persistent { delay } else { 0 },
            birth_round,
            php,
            token,
            ..TimerView::default()
        };
        let slot = self.heap.push(view);
        self.positions.insert(id, slot);
        self.last_id = id;
        self.last_time = now;
        Ok(view)
    }

    /// The node `id`'s view.
    /// # Errors
    /// `Invalid` for a non-positive id, `NotFound` for one not queued.
    pub fn get(&self, id: i64) -> Result<TimerView, Status> {
        if id <= 0 {
            return Err(Status::Invalid);
        }
        self.find(id).map(|(_, view)| view).ok_or(Status::NotFound)
    }

    /// The token `id` was added with, or null.
    #[must_use]
    pub fn token(&self, id: i64) -> *mut c_void {
        self.index(id)
            .and_then(|index| self.heap.get(index))
            .map_or(ptr::null_mut(), |view| view.token)
    }

    /// Node `id` falls due at `deadline`.
    /// # Errors
    /// `Invalid`, `Closing`, or `NotFound` for a node not queued or removed.
    pub fn update(&mut self, id: i64, deadline: i64) -> Result<TimerView, Status> {
        if deadline < 0 {
            return Err(Status::Invalid);
        }
        self.reschedule(id, |_| Some(deadline))
    }

    /// Node `id` falls due at `deadline(its deadline)`, or stays put for `None`.
    /// # Errors
    /// As [`Self::update`]; `NotFound` for `None` too.
    pub fn reschedule(
        &mut self,
        id: i64,
        deadline: impl FnOnce(i64) -> Option<i64>,
    ) -> Result<TimerView, Status> {
        if id <= 0 {
            return Err(Status::Invalid);
        }
        if self.closing {
            return Err(Status::Closing);
        }
        let (index, mut view) = self
            .find(id)
            .filter(|(_, view)| !view.removed)
            .ok_or(Status::NotFound)?;
        view.deadline = deadline(view.deadline).ok_or(Status::NotFound)?;
        if view.deadline < 0 {
            return Err(Status::Invalid);
        }
        self.heap.update(index, view);
        Ok(view)
    }

    /// Removes node `id`; only `Status::Release` hands the token back.
    pub fn remove(&mut self, id: i64) -> (Status, TimerView) {
        self.remove_if(id, |_| true)
    }

    fn remove_if(
        &mut self,
        id: i64,
        predicate: impl FnOnce(&TimerView) -> bool,
    ) -> (Status, TimerView) {
        let none = TimerView::default();
        if id <= 0 {
            return (Status::Invalid, none);
        }
        // HashMap::entry reserves for a missing key. Removal must not allocate,
        // even when the index is full or empty.
        if self.positions.len() == self.positions.capacity() && !self.positions.contains_key(&id) {
            return (Status::NotFound, none);
        }
        let std::collections::hash_map::Entry::Occupied(entry) = self.positions.entry(id) else {
            return (Status::NotFound, none);
        };
        let Some(index) = self.heap.position(*entry.get()) else {
            return (Status::NotFound, none);
        };
        let Some(mut view) = self.heap.get(index).copied().filter(|view| !view.removed) else {
            return (Status::NotFound, none);
        };
        if !predicate(&view) {
            return (Status::NotFound, none);
        }
        if self.active_id == id {
            view.removed = true;
            self.heap.update(index, view);
            (Status::Deferred, view)
        } else if let Some(view) = self.heap.swap_remove(index) {
            // The occupied entry removes the id without hashing it a second time.
            entry.remove();
            (Status::Release, view)
        } else {
            (Status::NotFound, none)
        }
    }

    /// A selection at `now` that finds nothing due, in one step: [`Self::begin`], an
    /// `Status::Empty` [`Self::select_next`] and [`Self::end`], with `end`'s delay. `None`, and
    /// nothing changed, when a node is due or `begin` would refuse.
    pub fn select_idle(&mut self, now: i64) -> Option<i64> {
        self.select_idle_at(now, Some(self.round))
    }

    /// Select against the attached reactor's poll round when it owns the clock.
    pub(crate) fn select_idle_at(&mut self, now: i64, reactor_round: Option<u64>) -> Option<i64> {
        if let Some(round) = reactor_round.filter(|_| !self.selecting) {
            self.round = round;
        }
        let head = self.heap.first();
        let due = head
            .is_some_and(|head| head.deadline <= now && Some(head.birth_round) != reactor_round);
        if due
            || self.closing
            || self.selecting
            || self.active_id != 0
            || now < self.last_time.max(0)
        {
            return None;
        }
        let delay = head.map_or(-1, |head| (head.deadline - now).max(1));
        self.round = self.round.checked_add(1)?;
        self.last_time = now;
        self.captured = now;
        Some(delay)
    }

    /// Begins a selection at `now`.
    /// # Errors
    /// `Invalid`, `Closing`, `Busy` during a selection, or `Overflow` of the round.
    pub fn begin(&mut self, now: i64) -> Result<(), Status> {
        if now < 0 {
            return Err(Status::Invalid);
        }
        if self.closing {
            return Err(Status::Closing);
        }
        if self.selecting {
            return Err(Status::Busy);
        }
        if now < self.last_time {
            return Err(Status::Invalid);
        }
        if self.round == u64::MAX {
            return Err(Status::Overflow);
        }
        self.last_time = now;
        self.captured = now;
        self.selecting = true;
        Ok(())
    }

    /// The selection's next due node, which becomes the active one.
    pub fn select_next(&mut self) -> (Status, TimerView) {
        self.select_next_at(Some(self.round))
    }

    fn select_next_at(&mut self, reactor_round: Option<u64>) -> (Status, TimerView) {
        let none = TimerView::default();
        if !self.selecting {
            return (Status::Invalid, none);
        }
        if self.active_id != 0 {
            return (Status::Busy, none);
        }
        if self.closing {
            return (Status::Closing, none);
        }
        let Some(view) = self.heap.first().copied() else {
            return (Status::Empty, none);
        };
        if view.deadline > self.captured || Some(view.birth_round) == reactor_round {
            return (Status::Empty, none);
        }
        self.active_id = view.id;
        (Status::Ok, view)
    }

    /// The active node `id` ran.
    pub fn complete(&mut self, id: i64) -> (Status, TimerView) {
        let none = TimerView::default();
        if id <= 0 || !self.selecting || self.active_id != id {
            return (Status::Invalid, none);
        }
        let Some((index, mut view)) = self.find(id) else {
            return (Status::Invalid, none);
        };
        let mut next = Some(view.deadline);
        if view.deadline <= self.captured && view.interval > 0 {
            next = (self.captured - view.deadline)
                .checked_div(view.interval)
                .and_then(|n| n.checked_add(1))
                .and_then(|n| n.checked_mul(view.interval))
                .and_then(|n| view.deadline.checked_add(n));
        }
        let executions = view.exec_count.checked_add(1);
        self.active_id = 0;
        let status = if view.removed || self.closing || view.interval == 0 {
            Status::Release
        } else if next.is_none() || executions.is_none() {
            Status::ReleaseOverflow
        } else {
            Status::Ok
        };
        if status == Status::Ok {
            // Both values were checked above; matching avoids fallible unwraps.
            if let (Some(deadline), Some(exec_count)) = (next, executions) {
                view.deadline = deadline;
                view.exec_count = exec_count;
            }
            self.heap.update(index, view);
        } else if let Some(entry) = self.detach(index) {
            view = entry;
        }
        (status, view)
    }

    /// The selection ends; the delay to the next deadline, or -1 (native's "none").
    /// # Errors
    /// `Invalid` outside a selection, `Busy` with a node active, or `Overflow`.
    pub fn end(&mut self) -> Result<i64, Status> {
        if !self.selecting {
            return Err(Status::Invalid);
        }
        if self.active_id != 0 {
            return Err(Status::Busy);
        }
        let round = self.round.checked_add(1).ok_or(Status::Overflow)?;
        self.selecting = false;
        self.round = round;
        let delay = match self.heap.first() {
            Some(head) if !self.closing => (head.deadline - self.captured).max(1),
            _ => -1,
        };
        Ok(delay)
    }

    /// The count, round, active node and flags.
    #[must_use]
    pub fn stats(&self) -> TimerStats {
        TimerStats {
            count: self.heap.len(),
            round: self.round,
            active_id: self.active_id,
            selecting: self.selecting,
            closing: self.closing,
        }
    }

    /// Every live ID into the front of `ids`, and the status and the count: `Status::Capacity`,
    /// writing nothing, when `ids` is shorter than the count.
    #[cfg(test)]
    fn ids(&self, ids: &mut [i64]) -> (Status, usize) {
        let count = self.heap.len();
        let Some(slots) = ids.get_mut(..count) else {
            return (Status::Capacity, count);
        };
        for (slot, entry) in slots.iter_mut().zip(self.heap.iter()) {
            *slot = entry.id;
        }
        (Status::Ok, count)
    }

    /// Closes the queue: nothing is added, updated or selected after it, and the
    /// active node is marked removed.
    pub fn close(&mut self) {
        self.closing = true;
        if let Some((index, mut view)) = self.find(self.active_id) {
            view.removed = true;
            self.heap.update(index, view);
        }
    }

    /// A closed queue's next node to dispose of (`Status::Release`), or `Status::Deferred` when only
    /// the active one is left.
    pub fn drain(&mut self) -> (Status, TimerView) {
        let none = TimerView::default();
        if !self.closing {
            return (Status::Invalid, none);
        }
        let Some(head) = self.heap.first() else {
            return (Status::Empty, none);
        };
        self.detach(usize::from(head.id == self.active_id))
            .map_or((Status::Deferred, none), |view| (Status::Release, view))
    }

    /// Whether the queue may be freed: no node and no selection.
    #[must_use]
    pub fn idle(&self) -> bool {
        self.heap.is_empty() && !self.selecting
    }
}

/// The (status, value) pair the queue's C ABI answered, for tests written against it.
#[cfg(test)]
trait Pair<T> {
    fn pair(self) -> (Status, T);
    fn status(self) -> Status;
}

#[cfg(test)]
impl<T: Default> Pair<T> for Result<T, Status> {
    fn pair(self) -> (Status, T) {
        match self {
            Ok(value) => (Status::Ok, value),
            Err(status) => (status, T::default()),
        }
    }

    fn status(self) -> Status {
        self.err().unwrap_or(Status::Ok)
    }
}

#[cfg(test)]
mod kernel;

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "tests wake their own waits")]
mod tests {
    use super::*;
    use crate::test_allocator::FAIL_ONCE_AFTER as FAIL_AFTER;
    use std::cell::{RefCell, RefMut};

    /// A queue the test owns, closed, drained and checked idle when it drops.
    struct Owned(RefCell<Timer>);
    impl Owned {
        fn new() -> Self {
            Self(RefCell::new(Timer::default()))
        }
        fn q(&self) -> RefMut<'_, Timer> {
            self.0.borrow_mut()
        }
        fn add(&self, now: i64, delay: i64, persistent: bool, token: usize) -> TimerView {
            let (status, view) = self
                .q()
                .add(now, delay, persistent, || {
                    ptr::without_provenance_mut(token)
                })
                .pair();
            assert_eq!(status, Status::Ok);
            view
        }
        fn get(&self, id: i64) -> TimerView {
            let (status, view) = self.q().get(id).pair();
            assert_eq!(status, Status::Ok);
            view
        }
        fn stats(&self) -> TimerStats {
            self.q().stats()
        }
        fn begin(&self, now: i64) -> Result<(), Status> {
            self.q().begin(now)
        }
        fn next(&self, expected: Status) -> TimerView {
            let (status, view) = self.q().select_next();
            assert_eq!(status, expected);
            view
        }
        fn complete(&self, id: i64, expected: Status) -> TimerView {
            let (status, view) = self.q().complete(id);
            assert_eq!(status, expected);
            view
        }
        fn end(&self) -> i64 {
            let (status, delay) = self.q().end().pair();
            assert_eq!(status, Status::Ok);
            delay
        }
        fn prime(&self) {
            assert_eq!(self.begin(0).status(), Status::Ok);
            self.end();
        }
        fn invariant(&self) {
            let state = self.0.borrow();
            assert_eq!(state.heap.len(), state.positions.len());
            for (i, entry) in state.heap.iter().enumerate() {
                assert_eq!(state.positions.get(&entry.id), state.heap.slot(i).as_ref());
                assert_eq!(state.index(entry.id), Some(i));
                if i != 0 {
                    assert!(state.heap.get((i - 1) / 2).unwrap().deadline <= entry.deadline);
                }
            }
        }
    }
    impl Drop for Owned {
        fn drop(&mut self) {
            self.q().close();
            let stats = self.stats();
            if stats.active_id != 0 {
                self.complete(stats.active_id, Status::Release);
            }
            if stats.selecting {
                self.end();
            }
            while self.q().drain().0 == Status::Release {}
            assert!(self.q().idle());
        }
    }

    #[test]
    fn equal_deadlines_fire_in_upstream_heap_order_and_birth_round_blocks_head() {
        let q = Owned::new();
        let a = q.add(0, 1, false, 1);
        let b = q.add(0, 1, false, 2);
        let c = q.add(0, 1, false, 3);
        assert_eq!(q.begin(1).status(), Status::Ok);
        assert_eq!(q.next(Status::Empty), TimerView::default());
        assert_eq!(q.end(), 1);
        assert_eq!(q.begin(1).status(), Status::Ok);
        for expected in [a, c, b] {
            assert_eq!(q.next(Status::Ok), expected);
            assert_eq!(q.complete(expected.id, Status::Release), expected);
            q.invariant();
        }
        q.next(Status::Empty);
        assert_eq!(q.end(), -1);
        // A callback-born head blocks an older due entry behind it.
        let old = q.add(1, 10, false, 4);
        assert_eq!(q.begin(20).status(), Status::Ok);
        let young = q.add(20, 1, false, 5);
        assert_eq!(q.q().update(young.id, 0).status(), Status::Ok);
        q.next(Status::Empty);
        q.end();
        assert_eq!(q.begin(20).status(), Status::Ok);
        assert_eq!(q.next(Status::Ok).id, young.id);
        q.complete(young.id, Status::Release);
        assert_eq!(q.next(Status::Ok).id, old.id);
        q.complete(old.id, Status::Release);
        q.end();
    }

    #[test]
    fn an_idle_selection_is_begin_an_empty_next_and_end() {
        // Each case on two equal queues: the three steps on one, the one step on the other.
        for (now, due) in [(0, false), (3, false), (10, true)] {
            let (steps, idle) = (Owned::new(), Owned::new());
            for q in [&steps, &idle] {
                q.add(0, 10, false, 1);
                q.prime();
            }
            let before = idle.stats();
            let delay = idle.q().select_idle(now);
            assert_eq!(delay.is_none(), due);
            if let Some(delay) = delay {
                assert_eq!(steps.begin(now).status(), Status::Ok);
                steps.next(Status::Empty);
                assert_eq!(steps.end(), delay);
                assert_eq!(idle.stats(), steps.stats());
                // Both refuse a time before the selection's.
                assert_eq!(idle.q().select_idle(now - 1), None);
            } else {
                assert_eq!(idle.stats(), before, "a refusal changes nothing");
            }
        }
        // The first turn's birth round blocks a due head, as `select_next` does.
        let q = Owned::new();
        q.add(0, 1, false, 1);
        assert_eq!(q.q().select_idle(5), Some(1));
        assert_eq!(q.q().select_idle(5), None);
        // An open selection or an active node leaves the queue to the full path.
        assert_eq!(q.begin(5).status(), Status::Ok);
        assert_eq!(q.q().select_idle(5), None);
    }

    #[test]
    fn exact_id_completion_survives_active_updates() {
        for persistent in [false, true] {
            let q = Owned::new();
            let a = q.add(0, 5, persistent, 1);
            let b = q.add(0, 6, false, 2);
            q.prime();
            assert_eq!(q.begin(10).status(), Status::Ok);
            assert_eq!(q.next(Status::Ok).id, a.id);
            assert_eq!(q.complete(b.id, Status::Invalid), TimerView::default());
            assert_eq!(q.stats().active_id, a.id);
            assert_eq!(q.q().update(a.id, 100).status(), Status::Ok);
            let completed = q.complete(
                a.id,
                if persistent {
                    Status::Ok
                } else {
                    Status::Release
                },
            );
            assert_eq!(completed.id, a.id);
            assert_eq!(completed.deadline, 100);
            if persistent {
                assert_eq!(completed.exec_count, 1);
                assert_eq!(completed.interval, 5);
            }
            assert_eq!(q.next(Status::Ok).id, b.id);
            q.complete(b.id, Status::Release);
            q.end();
            q.invariant();
        }
    }

    #[test]
    fn repeat_coalesces_captured_time_and_callback_clock_advances() {
        let q = Owned::new();
        let a = q.add(0, 5, true, 1);
        let b = q.add(0, 50, false, 2);
        q.prime();
        assert_eq!(q.begin(23).status(), Status::Ok);
        assert_eq!(q.next(Status::Ok).id, a.id);
        let c = q.add(100, 1, false, 3); // Accepted add time does not alter captured 23.
        assert_eq!(q.complete(a.id, Status::Ok).deadline, 25);
        q.next(Status::Empty);
        assert_eq!(q.end(), 2);
        assert_eq!(q.begin(99).status(), Status::Invalid);
        assert_eq!(q.begin(100).status(), Status::Ok);
        assert_eq!(q.next(Status::Ok).id, a.id);
        let out = q.complete(a.id, Status::Ok);
        assert_eq!(out.deadline, 105);
        assert_eq!(out.exec_count, 2);
        assert_eq!(q.next(Status::Ok).id, b.id);
        q.complete(b.id, Status::Release);
        q.next(Status::Empty);
        q.end();
        assert_eq!(q.get(c.id).deadline, 101);
        q.invariant();
    }

    #[test]
    fn close_remove_and_drain_defer_only_the_active_token() {
        let q = Owned::new();
        let a = q.add(0, 1, true, 1);
        let b = q.add(0, 2, false, 2);
        q.prime();
        assert_eq!(q.begin(10).status(), Status::Ok);
        q.next(Status::Ok);
        assert_eq!(q.q().remove(a.id).0, Status::Deferred);
        assert!(q.get(a.id).removed);
        assert_eq!(q.q().remove(a.id), (Status::NotFound, TimerView::default()));
        assert!(!q.q().idle(), "release would be PENDING");
        q.q().close();
        q.next(Status::Busy);
        let (status, out) = q.q().drain();
        assert_eq!(status, Status::Release);
        assert_eq!(out.id, b.id);
        assert_eq!(q.q().drain(), (Status::Deferred, TimerView::default()));
        assert_eq!(q.complete(a.id, Status::Release).token, a.token);
        q.next(Status::Closing);
        assert_eq!(q.end(), -1);
        assert_eq!(q.q().drain().0, Status::Empty);
        assert_eq!(q.begin(10).status(), Status::Closing);
    }

    #[test]
    fn ids_snapshot_never_partially_writes_and_survives_removal() {
        let q = Owned::new();
        let a = q.add(0, 2, false, 1);
        let b = q.add(0, 1, false, 2);
        let mut ids = [99, 99];
        assert_eq!(q.0.borrow().ids(&mut []), (Status::Capacity, 2));
        assert_eq!(q.0.borrow().ids(&mut ids[..1]), (Status::Capacity, 2));
        assert_eq!(ids, [99, 99]);
        assert_eq!(q.0.borrow().ids(&mut ids), (Status::Ok, 2));
        ids.sort_unstable();
        assert_eq!(ids, [a.id, b.id]);
        for id in ids {
            assert_eq!(q.q().remove(id).0, Status::Release);
            q.invariant();
        }
        assert_eq!(q.0.borrow().ids(&mut []), (Status::Ok, 0));
    }

    #[test]
    fn checked_id_round_and_repeat_limits_are_terminal_without_wrap() {
        let q = Owned::new();
        q.q().last_id = i64::MAX - 1;
        assert_eq!(q.add(0, 1, false, 1).id, i64::MAX);
        let before = q.stats();
        assert_eq!(
            q.q().add(5, 1, false, ptr::dangling_mut).pair(),
            (Status::Overflow, TimerView::default())
        );
        assert_eq!(q.stats(), before);
        assert_eq!(q.q().last_time, 0);
        let rounds = Owned::new();
        rounds.q().round = u64::MAX - 1;
        assert_eq!(rounds.begin(0).status(), Status::Ok);
        rounds.end();
        assert_eq!(rounds.stats().round, u64::MAX);
        assert_eq!(rounds.begin(1).status(), Status::Overflow);
        assert_eq!(rounds.q().last_time, 0);
        for execution_limit in [false, true] {
            let queue = Owned::new();
            let a = queue.add(0, 1, true, 1);
            queue.prime();
            if execution_limit {
                let heap = &mut queue.q().heap;
                let view = TimerView {
                    exec_count: u64::MAX,
                    ..*heap.first().unwrap()
                };
                heap.update(0, view);
            }
            assert_eq!(
                queue
                    .begin(if execution_limit { 1 } else { i64::MAX })
                    .status(),
                Status::Ok
            );
            queue.next(Status::Ok);
            let released = queue.complete(a.id, Status::ReleaseOverflow);
            assert_eq!(released.token, a.token);
            assert_eq!(queue.stats().count, 0);
            queue.end();
        }
    }

    #[test]
    fn indexed_heap_remains_consistent_under_seeded_updates_and_removals() {
        let q = Owned::new();
        let mut seed = 42u64;
        for step in 0..500 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            if step % 3 == 0 || q.stats().count == 0 {
                q.add(0, i64::try_from(seed % 100 + 1).unwrap(), false, step + 1);
            } else {
                let ids: Vec<i64> = q.0.borrow().positions.keys().copied().collect();
                let id = ids[usize::try_from(seed % ids.len() as u64).unwrap()];
                if step % 3 == 1 {
                    let deadline = i64::try_from(seed % 100).unwrap();
                    assert_eq!(q.q().update(id, deadline).status(), Status::Ok);
                } else {
                    assert_eq!(q.q().remove(id).0, Status::Release);
                }
            }
            q.invariant();
        }
    }

    #[test]
    fn allocation_failures_preserve_id_time_entries_and_existing_views() {
        for nth in 0..=3 {
            let q = Owned::new();
            let mut queue = q.q();
            FAIL_AFTER.set(Some(nth));
            let (status, out) = queue.add(10, 5, false, ptr::dangling_mut).pair();
            FAIL_AFTER.set(None);
            if nth < 3 {
                assert_eq!(status, Status::NoMem);
                assert_eq!(out, TimerView::default());
                assert_eq!(queue.stats().count, 0);
                assert_eq!(queue.last_id, 0);
                assert_eq!(queue.last_time, 0);
            } else {
                assert_eq!(status, Status::Ok);
                assert_eq!(out.id, 1);
            }
        }
        // Force hash-table growth while retaining an existing timer and a heap slot.
        let q = Owned::new();
        let first = q.add(0, 1, false, 1);
        while q.0.borrow().positions.len() < q.0.borrow().positions.capacity() {
            let token = usize::try_from(q.0.borrow().last_id).unwrap() + 1;
            q.add(0, 2, false, token);
        }
        q.q().heap.try_reserve(1).unwrap();
        let stats = q.stats();
        let last_id = q.q().last_id;
        FAIL_AFTER.set(Some(0));
        let added = q.q().add(99, 1, false, || ptr::without_provenance_mut(999));
        FAIL_AFTER.set(None);
        assert_eq!(added.pair(), (Status::NoMem, TimerView::default()));
        assert_eq!(q.stats(), stats);
        assert_eq!(q.get(first.id), first);
        assert_eq!(q.q().last_id, last_id);
        assert_eq!(q.q().last_time, 0);
        q.invariant();
    }

    #[test]
    fn repairs_and_removals_do_not_allocate_at_full_index_capacity() {
        let q = Owned::new();
        q.add(0, 10, false, 1);
        while q.0.borrow().positions.len() < q.0.borrow().positions.capacity() {
            let token = usize::try_from(q.0.borrow().last_id).unwrap() + 1;
            q.add(0, 20, false, token);
        }
        let last = q.q().last_id;
        let mut queue = q.q();
        FAIL_AFTER.set(Some(0));
        let updated = queue.update(last, 0).status();
        let missing = queue.remove(last + 1).0;
        let removed = queue.remove(1).0;
        let allocation_not_attempted = FAIL_AFTER.replace(None);
        drop(queue);
        assert_eq!(updated, Status::Ok);
        assert_eq!(missing, Status::NotFound);
        assert_eq!(removed, Status::Release);
        assert_eq!(allocation_not_attempted, Some(0));
        q.invariant();
    }

    #[test]
    fn seeded_lifecycle_matches_independent_ordered_map() {
        use std::collections::BTreeMap;
        let q = Owned::new();
        let mut model = BTreeMap::<i64, TimerView>::new();
        let mut seed = 0x5eed_u64;
        let (mut now, mut round) = (0, 0);
        for step in 0..8000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            match seed % 4 {
                0 => {
                    let delay = i64::try_from(seed % 47 + 1).unwrap();
                    let view = q.add(now, delay, seed & 16 != 0, step + 1);
                    assert_eq!(view.deadline, now + delay);
                    assert_eq!(view.birth_round, round);
                    model.insert(view.id, view);
                }
                1 | 2 if !model.is_empty() => {
                    let id = *model
                        .keys()
                        .nth(usize::try_from(seed % model.len() as u64).unwrap())
                        .unwrap();
                    if seed % 4 == 1 {
                        let (status, out) = q.q().remove(id);
                        assert_eq!(status, Status::Release);
                        assert_eq!(out, model.remove(&id).unwrap());
                    } else {
                        let deadline = now + i64::try_from(seed % 53).unwrap();
                        let (status, out) = q.q().update(id, deadline).pair();
                        assert_eq!(status, Status::Ok);
                        model.get_mut(&id).unwrap().deadline = deadline;
                        assert_eq!(out, model[&id]);
                    }
                }
                _ => {
                    now += i64::try_from(seed % 7).unwrap();
                    assert_eq!(q.begin(now).status(), Status::Ok);
                    loop {
                        let (status, out) = q.q().select_next();
                        if status == Status::Empty {
                            if let Some(deadline) = model.values().map(|v| v.deadline).min() {
                                assert!(
                                    deadline > now
                                        || model
                                            .values()
                                            .any(|v| v.deadline == deadline
                                                && v.birth_round == round)
                                );
                            }
                            break;
                        }
                        assert_eq!(status, Status::Ok);
                        let old = model[&out.id];
                        assert_eq!(out, old);
                        assert_eq!(Some(old.deadline), model.values().map(|v| v.deadline).min());
                        assert!(old.deadline <= now && old.birth_round != round);
                        let completed = q.complete(
                            old.id,
                            if old.interval == 0 {
                                Status::Release
                            } else {
                                Status::Ok
                            },
                        );
                        if old.interval == 0 {
                            assert_eq!(completed, model.remove(&old.id).unwrap());
                        } else {
                            let expected = model.get_mut(&old.id).unwrap();
                            while expected.deadline <= now {
                                expected.deadline += expected.interval;
                            }
                            expected.exec_count += 1;
                            assert_eq!(&completed, expected);
                        }
                    }
                    let delay = q.end();
                    round += 1;
                    assert_eq!(
                        delay,
                        model
                            .values()
                            .map(|v| (v.deadline - now).max(1))
                            .min()
                            .unwrap_or(-1)
                    );
                }
            }
            assert_eq!(q.stats().count, model.len());
            assert_eq!(q.stats().round, round);
            for (&id, expected) in &model {
                assert_eq!(q.get(id), *expected);
            }
            q.invariant();
        }
    }

    #[test]
    fn token_finds_live_timers_only() {
        let q = Owned::new();
        let view = q.add(0, 5, false, 7);
        assert_eq!(q.0.borrow().token(view.id), view.token);
        assert!(q.0.borrow().token(view.id + 1).is_null());
        assert_eq!(q.q().remove(view.id).0, Status::Release);
        assert!(q.0.borrow().token(view.id).is_null());
    }

    #[test]
    fn invalid_inputs_return_empty_views_and_do_not_change_selection() {
        let q = Owned::new();
        let original = q.add(0, 1, false, 1);
        assert_eq!(
            q.complete(original.id, Status::Invalid),
            TimerView::default()
        );
        assert_eq!(q.begin(-1).status(), Status::Invalid);
        assert_eq!(
            q.q().add(i64::MAX, 1, false, ptr::dangling_mut).pair(),
            (Status::Overflow, TimerView::default())
        );
        assert_eq!(
            q.q().update(1, -1).pair(),
            (Status::Invalid, TimerView::default())
        );
        assert_eq!(q.q().drain(), (Status::Invalid, TimerView::default()));
        assert_eq!(q.get(original.id), original);
        q.prime();
        assert_eq!(q.begin(1).status(), Status::Ok);
        assert_eq!(q.begin(100).status(), Status::Busy);
        assert_eq!(q.q().captured, 1);
        q.next(Status::Ok);
        assert_eq!(q.q().end().status(), Status::Busy);
        q.complete(original.id, Status::Release);
        q.end();
    }

    /// `yield_ex`'s timeouts: only a positive one ends, `sec2msec`'s milliseconds from now.
    #[test]
    fn deadline_of_a_timeout() {
        for forever in [-1.0, -0.0, 0.0, f64::NAN, f64::INFINITY, f64::MAX] {
            assert_eq!(
                Deadline::from_timeout(forever),
                Deadline::never(),
                "{forever}"
            );
        }
        assert_eq!(Deadline::never().remaining(), None);
        // `sec2msec`'s milliseconds: truncated, at least one.
        for (seconds, ms) in [
            (0.5, 500),
            (0.0015, 1),
            (0.0001, 1),
            (0.3, 300),
            (1.9999, 1999),
        ] {
            // What passed around the two clock reads, so a pause between them
            // only widens the lower bound.
            let began = std::time::Instant::now();
            let left = Deadline::from_timeout(seconds).remaining().unwrap();
            let passed = began.elapsed();
            let ms = std::time::Duration::from_millis(ms);
            assert!(
                left <= ms && left + passed >= ms,
                "{seconds}: {left:?} {passed:?}"
            );
        }
    }

    /// A write's or a read's wait: its own positive timeout, else upstream 6.3's 60 seconds.
    #[test]
    fn deadline_of_a_write() {
        for of in [Deadline::of_write, Deadline::of_read] {
            for (seconds, ms) in [
                (0.5, 500),
                (0.0, 60_000),
                (-1.0, 60_000),
                (f64::NAN, 60_000),
            ] {
                let left = of(seconds).remaining().unwrap();
                let ms = std::time::Duration::from_millis(ms);
                assert!(left <= ms && left > ms / 2, "{seconds}: {left:?}");
            }
            assert_eq!(of(f64::INFINITY), Deadline::never());
        }
    }

    /// `Lock::lock`'s `int` milliseconds, and `sw_atomic_futex_wait`'s seconds to the
    /// nanosecond: only a positive one ends.
    #[test]
    fn deadline_of_a_lock_or_futex_timeout() {
        for forever in [0, -1, i32::MIN] {
            assert_eq!(Deadline::from_msec(forever), Deadline::never(), "{forever}");
        }
        // 2^63 seconds (the nearest f64 to 9.223372036854776e18 is exactly 2^63) is still a
        // valid `timespec`, which the kernel saturates. Written out: Miri adds rounding error
        // to `powi`, which would make it 2^63 + 1 ulp, an invalid one.
        for forever in [-1.0, -0.0, 0.0, f64::NAN, 1e12, 9.223_372_036_854_776e18] {
            let deadline = Deadline::from_futex_timeout(forever);
            assert_eq!(deadline, Some(Deadline::never()), "{forever}");
        }
        for invalid in [f64::INFINITY, 1e19] {
            assert_eq!(Deadline::from_futex_timeout(invalid), None, "{invalid}");
        }
        let futex = |seconds| Deadline::from_futex_timeout(seconds).unwrap();
        let deadlines: [(&dyn Fn() -> Deadline, u64); 3] = [
            (&|| Deadline::from_msec(1500), 1_500_000_000),
            (&|| futex(0.0015), 1_500_000),
            (&|| futex(1.000_000_001), 1_000_000_001),
        ];
        for (deadline, nanos) in deadlines {
            // What passed around the two clock reads, as in `deadline_of_a_timeout`:
            // Miri's clock moves on with every step.
            let began = std::time::Instant::now();
            let left = deadline().remaining().unwrap();
            let passed = began.elapsed();
            let nanos = std::time::Duration::from_nanos(nanos);
            assert!(
                left <= nanos && left + passed >= nanos,
                "{nanos:?}: {left:?} {passed:?}"
            );
        }
    }
}
