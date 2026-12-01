//! Allocation-fallible owned buffer queue. See docs/buffer-abi-v1.md.
pub mod cpp;
mod typed;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem;
pub use typed::{Detached as TypedDetached, Front as TypedFront, Kind as EntryKind};

/// Contiguous peer input with a byte limit fixed at construction.
#[derive(Debug)]
pub struct BoundedBytes {
    bytes: Vec<u8>,
    limit: usize,
}

impl BoundedBytes {
    #[must_use]
    pub fn new(limit: usize, initial_capacity: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(initial_capacity.min(limit)),
            limit,
        }
    }

    /// Discard buffered bytes after delivery, retaining storage and the limit.
    pub fn clear(&mut self) {
        self.bytes.clear();
    }

    #[must_use]
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Append a whole chunk.
    /// # Errors
    /// Returns the configured byte limit and leaves the buffer intact if the chunk cannot fit.
    #[inline]
    pub fn append(&mut self, chunk: &[u8]) -> Result<(), usize> {
        let len = self.bytes.len();
        if chunk.len() > self.limit - len {
            return Err(self.limit);
        }
        self.reserve_to(len + chunk.len());
        self.bytes.extend_from_slice(chunk);
        Ok(())
    }

    /// [`Self::append`], where a growth of the allocation first asks `admits` for the
    /// bytes it adds: a connection's memory budget (#5704).
    /// # Errors
    /// `Some(limit)` past the limit, `None` when `admits` refused the growth; either
    /// way the buffer is unchanged.
    pub fn append_admitted(
        &mut self,
        chunk: &[u8],
        admits: impl FnOnce(usize) -> bool,
    ) -> Result<(), Option<usize>> {
        let len = self.bytes.len();
        if chunk.len() > self.limit - len {
            return Err(Some(self.limit));
        }
        let grown = self.capacity_for(len + chunk.len());
        if grown > self.bytes.capacity() && !admits(grown - self.bytes.capacity()) {
            return Err(None);
        }
        self.reserve_to(len + chunk.len());
        self.bytes.extend_from_slice(chunk);
        Ok(())
    }

    /// The allocation's size.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.bytes.capacity()
    }

    /// Lend an initialized prefix, retaining the storage for subsequent writes.
    /// # Errors
    /// Returns the configured limit when the prefix would exceed it.
    pub fn writable_prefix(&mut self, length: usize) -> Result<&mut [u8], usize> {
        if length > self.limit {
            return Err(self.limit);
        }
        if length > self.bytes.len() {
            self.reserve_to(length);
            self.bytes.resize(length, 0);
        }
        Ok(self.bytes.split_at_mut(length).0)
    }

    /// Transfer the allocation to the caller after writing the buffer.
    #[must_use]
    pub fn into_vec(self) -> Vec<u8> {
        self.bytes
    }

    /// The allocation holding `needed` bytes grows to: doubling, at least `needed`,
    /// at most the limit; unchanged when it already holds them.
    fn capacity_for(&self, needed: usize) -> usize {
        let capacity = self.bytes.capacity();
        if needed > capacity {
            capacity.saturating_mul(2).max(needed).min(self.limit)
        } else {
            capacity
        }
    }

    fn reserve_to(&mut self, needed: usize) {
        let capacity = self.capacity_for(needed);
        if capacity > self.bytes.capacity() {
            self.bytes.reserve_exact(capacity - self.bytes.len());
        }
    }
}

/// A connection's memory budget (#5704): the most bytes the buffers its peer can
/// grow hold together, each under its own limit too. A buffer that counts its own
/// bytes is charged by reading that count when it grows, so it is refunded when it
/// drains or is freed, and no path can leak a charge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget(u32);

impl Budget {
    /// `connection_max_memory`'s default, 1 GiB: past the most any upstream PHPT has
    /// one connection hold, a 300 MiB `package_max_length` with a 256 MiB
    /// `socket_buffer_size`.
    pub const DEFAULT: Self = Self(1 << 30);

    #[must_use]
    pub const fn new(limit: u32) -> Self {
        Self(limit)
    }

    #[must_use]
    pub const fn limit(self) -> u32 {
        self.0
    }

    /// Whether `more` bytes fit beside the `held` ones.
    #[inline]
    #[must_use]
    pub const fn admits(self, held: usize, more: usize) -> bool {
        more <= (self.0 as usize).saturating_sub(held)
    }
}

/// What a held object costs its connection's [`Budget`]: the memory it holds.
pub trait Footprint {
    fn footprint(&self) -> usize;
}

impl AsRef<[u8]> for BoundedBytes {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}

/// Why a queue operation failed; the queue is unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// `front` or `pop` of an empty queue.
    Empty,
    /// An argument outside the operation's contract.
    Invalid,
    /// The queue's byte or entry count would overflow.
    Overflow,
    /// An allocation failed.
    NoMem,
}

/// A data chunk's length: chunks hold at most `chunk_size: u32` bytes (`appendv`).
pub(crate) fn chunk_length(bytes: &[u8]) -> u32 {
    u32::try_from(bytes.len()).unwrap_or(u32::MAX)
}

enum Entry {
    Data(Vec<u8>),
    TypedToken(typed::Token),
}

pub struct Buffer {
    entries: VecDeque<Entry>,
    recycled: Vec<Vec<u8>>,
    recycled_bytes: usize,
    chunk_size: u32,
    length: u32,
    /// The queued sendfile requests' footprints, which `length` doesn't count: what a
    /// connection's [`Budget`] is charged for them until each is popped.
    token_bytes: usize,
    cursor: typed::Cursor,
}

// Validate representability before any slice construction or allocation.
fn slice_fits<T>(count: usize) -> bool {
    count <= (isize::MAX as usize) / mem::size_of::<T>()
}

/// `Box::new(initialize())`, or `None` when the allocation fails. The storage is
/// allocated before `initialize` runs, so a refused allocation builds no value.
pub fn try_box<T>(initialize: impl FnOnce() -> T) -> Option<Box<T>> {
    let mut storage = Vec::new();
    storage.try_reserve_exact(1).ok()?;
    storage.push(initialize());
    let one: Box<[T; 1]> = storage.into_boxed_slice().try_into().ok()?;
    // SAFETY: a `[T; 1]` has `T`'s layout, so its global allocation is a `Box<T>`'s.
    Some(unsafe { Box::from_raw(Box::into_raw(one).cast::<T>()) })
}

/// What appending parts of these `lengths` past `offset` to `queued` bytes copies: the
/// bytes it skips and the bytes it queues, None when it queues nothing. It is every
/// check `buffer.cc`'s appends make before they read their input.
fn span(
    queued: u32,
    lengths: impl Iterator<Item = usize>,
    offset: i64,
) -> Result<Option<(usize, u32)>, Error> {
    let mut total = 0usize;
    for length in lengths {
        if length == 0 {
            return Err(Error::Invalid);
        }
        total = total.checked_add(length).ok_or(Error::Overflow)?;
    }
    // An offset no `usize` holds is past any total.
    let Some(skip) = usize::try_from(offset).ok().filter(|&skip| skip < total) else {
        return Ok(None);
    };
    match u32::try_from(total - skip) {
        Ok(copied) if copied <= u32::MAX - queued => Ok(Some((skip, copied))),
        _ => Err(Error::Overflow),
    }
}

impl Buffer {
    /// A new queue by value; chunk size 0 means `INT32_MAX`.
    #[must_use]
    pub fn new(chunk_size: u32) -> Self {
        Self {
            entries: VecDeque::new(),
            recycled: Vec::new(),
            recycled_bytes: 0,
            chunk_size: if chunk_size == 0 {
                i32::MAX as u32
            } else {
                chunk_size
            },
            length: 0,
            token_bytes: 0,
            cursor: typed::Cursor::default(),
        }
    }

    // Limit idle retention to 64 KiB and 64 descriptors per queue. Recycling is
    // best-effort and cannot make detach fail or invoke a native disposer.
    fn recycle(&mut self, mut bytes: Vec<u8>) {
        if self.recycled.len() == self.recycled.capacity()
            || bytes.capacity() > 65536 - self.recycled_bytes
            || self.recycled.len() == 64
        {
            return;
        }
        self.recycled_bytes += bytes.capacity();
        bytes.clear();
        self.recycled.push(bytes);
    }
    fn block(&mut self, size: usize) -> Result<Vec<u8>, Error> {
        if let Some(index) = self
            .recycled
            .iter()
            .rposition(|bytes| bytes.capacity() >= size)
        {
            let bytes = self.recycled.swap_remove(index);
            self.recycled_bytes -= bytes.capacity();
            return Ok(bytes);
        }
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(size).map_err(|_| Error::NoMem)?;
        Ok(bytes)
    }

    /// Copies `data` into new entries, atomically: on failure nothing changes.
    /// # Errors
    /// `Invalid` for no bytes, `Overflow` past `u32` queued bytes or the entry limit,
    /// `NoMem` when an allocation fails.
    pub fn append(&mut self, data: &[u8]) -> Result<(), Error> {
        self.appendv(std::iter::once(data), 0)
    }

    /// Queued bytes (including sent ones until their entry is popped) and entries.
    #[must_use]
    pub fn stats(&self) -> (u32, usize) {
        (self.length, self.entries.len())
    }

    /// The memory the queue holds for its peer: queued bytes and the footprints of
    /// queued sendfile requests.
    #[inline]
    #[must_use]
    pub fn held(&self) -> usize {
        self.length as usize + self.token_bytes
    }

    /// Whether it still holds a native token, which it may not be dropped with.
    #[must_use]
    pub fn holds_token(&self) -> bool {
        self.entries
            .iter()
            .any(|e| matches!(e, Entry::TypedToken(_)))
    }

    /// Copies the bytes of `parts` past `offset` (an `off_t`) into new entries,
    /// atomically; nothing when there are no parts or `offset` is not inside them.
    // Expose the contiguous append's single part to the optimizer.
    #[inline(always)]
    fn appendv<'a>(
        &mut self,
        parts: impl Iterator<Item = &'a [u8]> + Clone,
        offset: i64,
    ) -> Result<(), Error> {
        let lengths = parts.clone().map(<[u8]>::len);
        let Some((offset, copied)) = span(self.length, lengths, offset)? else {
            return Ok(());
        };
        let remaining = copied as usize;
        let new_length = self.length + copied;
        let chunk_size = self.chunk_size as usize;
        let chunks = remaining.div_ceil(chunk_size);
        let Some(new_count) = self.entries.len().checked_add(chunks) else {
            return Err(Error::Overflow);
        };
        if !slice_fits::<Entry>(new_count) || !slice_fits::<u8>(remaining.min(chunk_size)) {
            return Err(Error::Overflow);
        }
        let repeated = self.entries.capacity() != 0;
        let old_count = self.entries.len();
        if self.entries.try_reserve(chunks).is_err() {
            return Err(Error::NoMem);
        }
        let mut parts = parts;
        let mut part = parts.next();
        let mut skip = offset;
        while let Some(current) = part
            && skip >= current.len()
        {
            skip -= current.len();
            part = parts.next();
        }
        let mut left = remaining;
        while left != 0 {
            let size = left.min(chunk_size);
            let mut bytes = match self.block(size) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.entries.truncate(old_count);
                    return Err(error);
                }
            };
            let mut filled = 0;
            while filled < size {
                let Some(current) = part else {
                    self.entries.truncate(old_count);
                    return Err(Error::Invalid);
                };
                let count = (current.len() - skip).min(size - filled);
                // `bytes` has room for `size`, so this never reallocates.
                bytes.extend_from_slice(current.get(skip..skip + count).unwrap_or_default());
                filled += count;
                skip += count;
                if skip == current.len() {
                    part = parts.next();
                    skip = 0;
                }
            }
            self.entries.push_back(Entry::Data(bytes));
            left -= size;
        }
        self.length = new_length;
        // Optional cache admission follows successful payload publication. It
        // cannot change append success or make detach allocate.
        if repeated && self.recycled.capacity() == 0 {
            self.recycled.try_reserve(chunks.min(64)).unwrap_or(());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) use crate::test_allocator::FAIL_AFTER;
    use std::{ptr, slice};

    pub(super) struct Owned(pub(super) *mut Buffer);
    impl Owned {
        pub(super) fn new(size: u32) -> Self {
            Self(Box::into_raw(Box::new(Buffer::new(size))))
        }
        #[expect(
            clippy::mut_from_ref,
            reason = "the test's one live queue, each borrow used and dropped at once"
        )]
        fn queue(&self) -> &mut Buffer {
            unsafe { &mut *self.0 }
        }
        /// Queues `request` as a sendfile request: its address, and the status.
        pub(super) fn push(&self, request: Box<u32>) -> (*mut c_void, Result<(), Error>) {
            let token = ptr::from_ref(&*request).cast_mut().cast();
            (token, self.queue().push_file(request, 0))
        }
        pub(super) fn appendv(&self, parts: &[&[u8]], offset: i64) -> Result<(), Error> {
            self.queue().appendv(parts.iter().copied(), offset)
        }
        pub(super) fn append(&self, bytes: &[u8]) -> Result<(), Error> {
            self.queue().append(bytes)
        }
        pub(super) fn stats(&self) -> (u32, usize) {
            self.queue().stats()
        }
        pub(super) fn view(&self) -> TypedFront {
            self.queue().front().unwrap()
        }
        pub(super) fn pop(&self) -> *mut c_void {
            self.queue().pop().unwrap().token()
        }
    }
    impl Drop for Owned {
        fn drop(&mut self) {
            let queue = unsafe { Box::from_raw(self.0) };
            assert!(!queue.holds_token());
        }
    }

    #[test]
    fn a_bounded_append_asks_before_it_grows() {
        let mut bytes = BoundedBytes::new(100, 8);
        let mut asked = Vec::new();
        let mut admit = |grow: usize| {
            asked.push(grow);
            grow <= 8
        };
        assert_eq!(bytes.append_admitted(b"abcd", &mut admit), Ok(()), "fits");
        assert_eq!(
            bytes.append_admitted(b"efghij", &mut admit),
            Ok(()),
            "doubles by 8"
        );
        assert_eq!(bytes.capacity(), 16);
        assert_eq!(
            bytes.append_admitted(&[b'x'; 20], &mut admit),
            Err(None),
            "doubling to 32 refused"
        );
        assert_eq!(asked, [8, 16], "asked only to grow, for what it adds");
        assert_eq!((bytes.as_ref(), bytes.capacity()), (&b"abcdefghij"[..], 16));
        assert_eq!(
            bytes.append_admitted(&[b'x'; 91], |_| true),
            Err(Some(100)),
            "past the limit"
        );
    }

    #[test]
    fn vectored_appends_roll_back() {
        let parts: [&[u8]; 2] = [&[0, 255, 7], &[9, 0, 254, 8]];
        let mut succeeded = false;
        for budget in 0..8 {
            let owned = Owned::new(2);
            assert_eq!(owned.append(b"old"), Ok(()));
            let before = owned.stats();
            let front = owned.view();
            FAIL_AFTER.with(|counter| counter.set(Some(budget)));
            let status = owned.appendv(&parts, 0);
            FAIL_AFTER.with(|counter| counter.set(None));
            if status == Ok(()) {
                succeeded = true;
                break;
            }
            assert_eq!(status, Err(Error::NoMem));
            assert_eq!(owned.stats(), before);
            assert_eq!(owned.view().data, front.data);
            assert_eq!(
                unsafe { slice::from_raw_parts(front.data, front.length as usize) },
                b"ol"
            );
        }
        assert!(succeeded);
    }

    #[test]
    fn append_keeps_views_writable_and_stable_across_queue_growth() {
        let buffer = Owned::new(3);
        assert_eq!(buffer.append(b"abc"), Ok(()));
        let front = buffer.view();
        unsafe {
            front.data.write(b'Z');
        }
        for _ in 0..100 {
            assert_eq!(buffer.append(b"defghi"), Ok(()));
        }
        assert_eq!(buffer.view().data, front.data);
        assert_eq!(unsafe { slice::from_raw_parts(front.data, 3) }, b"Zbc");
        assert_eq!(buffer.stats(), (603, 201));
    }

    #[test]
    fn native_tokens_preserve_order_and_block_release() {
        let buffer = Owned::new(4);
        assert_eq!(buffer.append(b"abcdef"), Ok(()));
        let (token, status) = buffer.push(Box::new(42));
        assert_eq!(status, Ok(()));
        assert_eq!(buffer.append(b"g"), Ok(()));
        assert!(buffer.queue().holds_token());
        assert_eq!(buffer.stats(), (7, 4));
        assert!(buffer.pop().is_null());
        assert!(buffer.pop().is_null());
        assert_eq!(buffer.stats(), (1, 2));
        let view = buffer.view();
        assert_eq!(view.kind, EntryKind::Sendfile);
        assert_eq!(view.token, token);
        assert!(view.data.is_null());
        assert_eq!(buffer.pop(), token);
        assert_eq!(buffer.stats(), (1, 1));
    }

    #[test]
    fn front_and_pop_of_an_empty_queue_fail() {
        let buffer = Owned::new(4);
        assert_eq!(buffer.queue().front().err(), Some(Error::Empty));
        assert_eq!(buffer.queue().pop().err(), Some(Error::Empty));
    }

    #[test]
    fn total_overflow_rejected_before_reading_input() {
        let buffer = Owned::new(4);
        // Inject accounting internally to exercise UINT32_MAX without 4 GiB.
        unsafe {
            (*buffer.0).length = u32::MAX;
        }
        assert_eq!(buffer.append(b"x"), Err(Error::Overflow));
        assert_eq!(buffer.stats(), (u32::MAX, 0));
        unsafe {
            (*buffer.0).length = 0;
        }
    }

    #[test]
    fn single_chunk_failure_keeps_front_and_accounting_unchanged() {
        for populated in [false, true] {
            for fail_after in 0..=2 {
                let buffer = Owned::new(4096);
                if populated {
                    assert_eq!(buffer.append(b"old"), Ok(()));
                    // Force queue growth as well as a data allocation.
                    while unsafe { (*buffer.0).entries.len() < (*buffer.0).entries.capacity() } {
                        assert_eq!(buffer.append(b"old"), Ok(()));
                    }
                }
                let before = buffer.stats();
                let front = if populated { Some(buffer.view()) } else { None };
                FAIL_AFTER.set(Some(fail_after));
                let status = buffer.append(b"new");
                FAIL_AFTER.set(None);
                if fail_after < 2 {
                    assert_eq!(status, Err(Error::NoMem));
                    assert_eq!(buffer.stats(), before);
                } else {
                    assert_eq!(status, Ok(()));
                    assert_eq!(buffer.stats(), (before.0 + 3, before.1 + 1));
                }
                if let Some(front) = front {
                    assert_eq!(buffer.view().data, front.data);
                    assert_eq!(unsafe { slice::from_raw_parts(front.data, 3) }, b"old");
                }
            }
        }
        // A drained queue retains metadata capacity. Only its new bytes should
        // need allocation, so failure of any second allocation must be harmless.
        let reused = Owned::new(4096);
        assert_eq!(reused.append(b"old"), Ok(()));
        reused.pop();
        FAIL_AFTER.set(Some(1));
        let status = reused.append(b"new");
        FAIL_AFTER.set(None);
        assert_eq!(status, Ok(()));
        assert_eq!(reused.stats(), (3, 1));
        assert_eq!(
            unsafe { slice::from_raw_parts(reused.view().data, 3) },
            b"new"
        );
    }

    #[test]
    #[expect(
        clippy::cognitive_complexity,
        reason = "one scenario per allocation failure point"
    )]
    fn every_allocation_failure_is_atomic() {
        FAIL_AFTER.set(Some(0));
        let status = try_box(|| Buffer::new(4)).ok_or(Error::NoMem).err();
        FAIL_AFTER.set(None);
        assert_eq!(status, Some(Error::NoMem));
        let mut failures = 0;
        for nth in 0..32 {
            let buffer = Owned::new(4);
            assert_eq!(buffer.append(b"abc"), Ok(()));
            let view = buffer.view();
            FAIL_AFTER.set(Some(nth));
            let status = buffer.append(b"0123456789abcdefghijklmnop");
            FAIL_AFTER.set(None);
            if status == Ok(()) {
                break;
            }
            assert_eq!(status, Err(Error::NoMem));
            assert_eq!(buffer.stats(), (3, 1));
            assert_eq!(buffer.view().data, view.data);
            assert_eq!(unsafe { slice::from_raw_parts(view.data, 3) }, b"abc");
            failures += 1;
        }
        assert!(
            failures >= 8,
            "must visit metadata, every chunk, and queue-growth allocations"
        );
        // Exercise rollback after metadata growth from a wrapped queue with a
        // native token between existing data. No provisional entry may escape.
        for nth in 0..=8 {
            let buffer = Owned::new(4);
            assert_eq!(buffer.append(b"abcdefghijkl"), Ok(()));
            while unsafe { (*buffer.0).entries.len() < (*buffer.0).entries.capacity() } {
                assert_eq!(buffer.append(b"fill"), Ok(()));
            }
            buffer.pop();
            buffer.pop();
            let (token, status) = buffer.push(Box::new(7));
            assert_eq!(status, Ok(()));
            assert_eq!(buffer.append(b"old"), Ok(()));
            assert!(!unsafe { &*buffer.0 }.entries.as_slices().1.is_empty());
            // Keep the cold-allocation sweep visiting every payload allocation;
            // warm-cache behavior is exercised separately.
            unsafe {
                (*buffer.0).recycled.clear();
                (*buffer.0).recycled_bytes = 0;
            }
            let before = buffer.stats();
            let front = buffer.view();
            FAIL_AFTER.set(Some(nth));
            let status = buffer.append(b"0123456789abcdefghijklmnop");
            FAIL_AFTER.set(None);
            assert_eq!(status, if nth < 8 { Err(Error::NoMem) } else { Ok(()) });
            assert_eq!(
                buffer.stats(),
                if status == Err(Error::NoMem) {
                    before
                } else {
                    (before.0 + 26, before.1 + 7)
                }
            );
            assert_eq!(buffer.view().data, front.data);
            assert_eq!(unsafe { slice::from_raw_parts(front.data, 4) }, b"ijkl");
            assert!(matches!(
                unsafe { &*buffer.0 }.entries.get(before.1 - 2),
                Some(Entry::TypedToken(_))
            ));
            let mut returned = 0;
            while buffer.stats().1 != 0 {
                let popped = buffer.pop();
                if !popped.is_null() {
                    assert_eq!(popped, token);
                    returned += 1;
                }
            }
            assert_eq!(returned, 1);
        }
        let empty = Owned::new(4);
        let request = Box::new(7);
        FAIL_AFTER.set(Some(0));
        let (_, status) = empty.push(request);
        FAIL_AFTER.set(None);
        assert_eq!(status, Err(Error::NoMem));
        assert_eq!(empty.stats(), (0, 0));
    }
}

pub mod string;

#[cfg(test)]
#[path = "../../../../tests/modules/buffer/recycling.rs"]
mod recycling_tests;
