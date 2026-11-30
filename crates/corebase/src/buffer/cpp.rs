// SPDX-License-Identifier: Apache-2.0
// Compatibility derived from Swoole v6.3.0 src/core/buffer.cc and include/swoole_buffer.h
// (Swoole contributors).
//! `swoole::Buffer`: the socket record's output queue (one Rust queue handle) and the
//! member functions Rust calls on it. No C++ calls them, so none is exported.
//!
//! A failed queue status aborts. `buffer.cc` threw `bad_alloc`, `length_error` or
//! `invalid_argument`, which no first-party code catches, so the process ended either way.
//! Nothing here calls C++: entry disposers are the Rust sendfile request's, so no C++
//! exception can unwind into these frames.
use crate::buffer::typed::Front;

/// `swoole::Buffer`: its only member is the queue. Only Rust reaches it, through the
/// box [`new_buffer`] returns. The queue is lent by taking it out: to one operation
/// ([`OutputQueue::with`]), or across a send ([`OutputQueue::take_queue`]).
pub struct OutputQueue {
    queue: std::cell::Cell<Option<Box<crate::buffer::Buffer>>>,
    /// The queue's [`held`](crate::buffer::Buffer::held) bytes as it was last given
    /// back: every change goes through [`OutputQueue::put_queue`], which records it,
    /// so a connection's budget reads it without taking the queue (#5704).
    held: std::cell::Cell<usize>,
}

fn check(status: Result<(), crate::buffer::Error>) {
    if status.is_err() {
        crate::fatal("a buffer queue operation failed");
    }
}

impl OutputQueue {
    /// The queue, out of this until [`OutputQueue::put_queue`] gives it back (or
    /// [`dispose_queue`] frees it); `None` while it is already out.
    #[must_use]
    pub fn take_queue(&self) -> Option<Box<crate::buffer::Buffer>> {
        self.queue.take()
    }

    /// Gives back the queue [`OutputQueue::take_queue`] took. Aborts when this holds
    /// one again: whatever was queued there meanwhile would be lost.
    pub fn put_queue(&self, queue: Box<crate::buffer::Buffer>) {
        self.held.set(queue.held());
        if self.queue.replace(Some(queue)).is_some() {
            crate::fatal("a send queue was replaced while it was lent");
        }
    }

    /// Runs `body` over the queue, taken out meanwhile. Aborts while the queue is
    /// lent: nothing that holds it reaches it again through its buffer.
    pub(crate) fn with<R>(&self, body: impl FnOnce(&mut crate::buffer::Buffer) -> R) -> R {
        let mut queue = self
            .take_queue()
            .unwrap_or_else(|| crate::fatal("a send queue reached while it was lent"));
        let result = body(&mut queue);
        self.put_queue(queue);
        result
    }

    /// Pops the first entry and runs its disposer; false when the queue is empty.
    fn pop(&self) -> bool {
        self.with(crate::buffer::Buffer::pop)
            .map(crate::buffer::TypedDetached::dispose)
            .is_ok()
    }

    fn stats(&self) -> (u32, usize) {
        self.with(|queue| queue.stats())
    }

    /// `append(data, size)` of a slice.
    #[inline]
    pub fn append(&self, data: &[u8]) {
        check(self.with(|queue| queue.append(data)));
    }

    /// `append(iov, iovcnt, offset)` of slices: the bytes of `parts` past `offset`, none
    /// when `offset` is not inside them.
    pub fn append_from(&self, parts: &[impl std::ops::Deref<Target = [u8]>], offset: i64) {
        check(self.with(|queue| queue.appendv(parts.iter().map(|part| &**part), offset)));
    }
}

/// `~Buffer()`: pops every entry, then the queue drops with this. A queue lent out
/// meanwhile goes with its borrower ([`dispose_queue`]).
impl Drop for OutputQueue {
    fn drop(&mut self) {
        if let Some(queue) = self.queue.get_mut() {
            while let Ok(detached) = queue.pop() {
                detached.dispose();
            }
            if queue.holds_token() {
                crate::fatal("a buffer queue still in use when dropped");
            }
        }
    }
}

/// Frees a queue [`OutputQueue::take_queue`] took whose buffer is gone, as `~Buffer()`
/// would have.
pub fn dispose_queue(queue: Box<crate::buffer::Buffer>) {
    drop(OutputQueue {
        queue: std::cell::Cell::new(Some(queue)),
        held: std::cell::Cell::new(0),
    });
}

/// `typed_front()`: the first entry; the queue must not be empty.
#[must_use]
pub fn swr_cpp_buffer_typed_front(this: &OutputQueue) -> Front {
    this.with(|queue| queue.front())
        .unwrap_or_else(|_| crate::fatal("typed_front of an empty buffer"))
}

/// `typed_consume(front, count)`: commits `count` sent bytes of `front`'s entry.
pub fn swr_cpp_buffer_typed_consume(this: &OutputQueue, front: &Front, count: u32) {
    check(this.with(|queue| queue.consume(front.generation, front.offset, count)));
}

/// `typed_close()`: queues a payload-free CLOSE marker.
pub fn swr_cpp_buffer_typed_close(this: &OutputQueue) {
    check(this.with(crate::buffer::Buffer::push_close));
}

/// `pop()`: drops the first entry, if any.
pub fn swr_cpp_buffer_pop(this: &OutputQueue) {
    this.pop();
}

/// `length()`: queued bytes.
#[must_use]
pub fn swr_cpp_buffer_length(this: &OutputQueue) -> u32 {
    this.stats().0
}

/// [`crate::buffer::Buffer::held`]: queued bytes and sendfile request footprints.
#[must_use]
pub fn swr_cpp_buffer_held(this: &OutputQueue) -> usize {
    this.held.get()
}

/// `count()`: queued entries.
#[must_use]
pub fn swr_cpp_buffer_count(this: &OutputQueue) -> usize {
    this.stats().1
}

/// `empty()`.
#[must_use]
pub fn swr_cpp_buffer_empty(this: &OutputQueue) -> bool {
    this.stats().1 == 0
}

/// `new Buffer(chunk_size)`; dropping the box is `delete buffer`.
#[must_use]
pub fn new_buffer(chunk_size: u32) -> Box<OutputQueue> {
    Box::new(OutputQueue {
        queue: std::cell::Cell::new(Some(Box::new(crate::buffer::Buffer::new(chunk_size)))),
        held: std::cell::Cell::new(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffer::{EntryKind, Error};
    use std::{cell::RefCell, rc::Rc};

    /// Runs `body` over a constructed Buffer, then destroys it.
    fn with_buffer(chunk_size: u32, body: impl FnOnce(&OutputQueue)) {
        body(&new_buffer(chunk_size));
    }

    /// The first entry's bytes, as upstream's tests read `front()`.
    fn front_bytes(this: &OutputQueue) -> Vec<u8> {
        this.with(|queue| queue.front_data().to_vec())
    }

    /// Pops every entry: their bytes, checking the length left after each pop.
    fn drain(this: &OutputQueue) -> Vec<u8> {
        let mut out = Vec::new();
        let mut remaining = swr_cpp_buffer_length(this);
        while !swr_cpp_buffer_empty(this) {
            let bytes = front_bytes(this);
            out.extend_from_slice(&bytes);
            remaining -= u32::try_from(bytes.len()).unwrap();
            swr_cpp_buffer_pop(this);
            assert_eq!(swr_cpp_buffer_length(this), remaining);
        }
        out
    }

    /// What upstream's tests call unchanged: a `Buffer(4)` still holding its `"keep"`.
    fn unchanged(buffer: &OutputQueue) -> bool {
        swr_cpp_buffer_count(buffer) == 1
            && swr_cpp_buffer_length(buffer) == 4
            && front_bytes(buffer) == b"keep"
    }

    /// `append(iov, iovcnt, offset)` where upstream's test catches what it throws.
    fn try_append_from(buffer: &OutputQueue, parts: &[&[u8]], offset: i64) -> Result<(), Error> {
        buffer.with(|queue| queue.appendv(parts.iter().copied(), offset))
    }

    /// `length` bytes of readable address space nothing has touched, so no memory backs
    /// it yet: input an append must skip or refuse, not copy. Dropping it asserts that
    /// no page of it was read.
    struct Untouched(*mut libc::c_void, usize);
    impl Untouched {
        fn new(length: usize) -> Self {
            let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE;
            let start =
                unsafe { libc::mmap(std::ptr::null_mut(), length, libc::PROT_READ, flags, -1, 0) };
            assert_ne!(start, libc::MAP_FAILED);
            Self(start, length)
        }
        fn bytes(&self) -> &[u8] {
            unsafe { std::slice::from_raw_parts(self.0.cast(), self.1) }
        }
        /// Pages a read has faulted in: `mincore` counts a page once it is mapped.
        fn resident(&self) -> usize {
            let page = usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap();
            let mut pages = vec![0u8; self.1.div_ceil(page)];
            assert_eq!(
                unsafe { libc::mincore(self.0, self.1, pages.as_mut_ptr().cast()) },
                0
            );
            pages.iter().filter(|&&state| state & 1 != 0).count()
        }
    }
    impl Drop for Untouched {
        fn drop(&mut self) {
            let read = self.resident();
            assert_eq!(unsafe { libc::munmap(self.0, self.1) }, 0);
            if !std::thread::panicking() {
                assert_eq!(read, 0, "the input was read");
            }
        }
    }

    /// The fixture's own check: a read of one byte is what `resident` counts.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no mmap")]
    fn an_untouched_mapping_counts_the_pages_a_read_faults_in() {
        // Not dropped: this one is read on purpose.
        let input = std::mem::ManuallyDrop::new(Untouched::new(1 << 20));
        assert_eq!(input.resident(), 0);
        assert_eq!(std::hint::black_box(input.bytes())[4096], 0);
        assert_eq!(input.resident(), 1);
    }

    /// `TEST(buffer, append_iov_boundaries_and_chunk_sizes)`.
    #[test]
    fn append_iov_boundaries_and_chunk_sizes() {
        let segments: [&[u8]; 3] = [b"abc", b"d\0e", b"fghi"];
        let combined = segments.concat();
        for chunk_size in [0u32, 1, 4, 64] {
            for offset in [-1i64, 0, 1, 3, 4, 6, 9, 10, 11] {
                let trace = format!("chunk_size {chunk_size}, offset {offset}");
                let buffer = new_buffer(chunk_size);
                buffer.append_from(&segments, offset);
                let expected = usize::try_from(offset)
                    .ok()
                    .and_then(|offset| combined.get(offset..))
                    .unwrap_or_default();
                assert_eq!(
                    swr_cpp_buffer_length(&buffer) as usize,
                    expected.len(),
                    "{trace}"
                );
                let capacity = if chunk_size == 0 {
                    combined.len()
                } else {
                    chunk_size as usize
                };
                let expected_chunks = expected.len().div_ceil(capacity);
                assert_eq!(swr_cpp_buffer_count(&buffer), expected_chunks, "{trace}");
                let mut actual = Vec::new();
                let mut remaining = expected.len();
                while !swr_cpp_buffer_empty(&buffer) {
                    let chunk = swr_cpp_buffer_typed_front(&buffer);
                    assert_eq!(chunk.kind, EntryKind::Data, "{trace}");
                    assert!(chunk.length > 0, "{trace}");
                    if chunk_size != 0 {
                        assert!(chunk.length <= chunk_size, "{trace}");
                    }
                    actual.extend_from_slice(&front_bytes(&buffer));
                    assert!(chunk.length as usize <= remaining, "{trace}");
                    remaining -= chunk.length as usize;
                    swr_cpp_buffer_pop(&buffer);
                    assert_eq!(
                        swr_cpp_buffer_length(&buffer) as usize,
                        remaining,
                        "{trace}"
                    );
                }
                assert_eq!(actual, expected, "{trace}");
                assert_eq!(remaining, 0, "{trace}");
                assert_eq!(swr_cpp_buffer_count(&buffer), 0, "{trace}");
                assert!(swr_cpp_buffer_empty(&buffer), "{trace}");
            }
        }
    }

    /// `TEST(buffer, empty_iov_append_preserves_existing_data)`.
    #[test]
    fn empty_iov_append_preserves_existing_data() {
        let buffer = new_buffer(4);
        buffer.append(b"keep");
        let vectors: [&[u8]; 0] = [];
        buffer.append_from(&vectors, 0);
        assert_eq!(swr_cpp_buffer_count(&buffer), 1);
        assert_eq!(swr_cpp_buffer_length(&buffer), 4);
        assert_eq!(front_bytes(&buffer), b"keep");
        // `Buffer::empty(buffer)` of a socket's buffer, which may be null.
        let empty = |buffer: Option<&OutputQueue>| buffer.is_none_or(swr_cpp_buffer_empty);
        assert!(!empty(Some(&buffer)));
        assert!(empty(None));
    }

    /// `TEST(buffer, append_binary_data_and_pop_tracks_remaining_length)`.
    #[test]
    fn append_binary_data_and_pop_tracks_remaining_length() {
        let buffer = new_buffer(3);
        let data = b"abc\0def";
        buffer.append(data);
        buffer.append(b"hi");
        assert_eq!(swr_cpp_buffer_count(&buffer), 4);
        assert_eq!(swr_cpp_buffer_length(&buffer) as usize, data.len() + 2);
        assert_eq!(drain(&buffer), [&data[..], b"hi"].concat());
    }

    /// `TEST(buffer, pop_and_destruction_release_control_chunks_once)`. A sendfile
    /// request's drop is its chunk's `destroy`; a CLOSE marker has none to run.
    #[test]
    fn pop_and_destruction_release_control_chunks_once() {
        struct Request(Rc<RefCell<Vec<EntryKind>>>);
        impl Drop for Request {
            fn drop(&mut self) {
                self.0.borrow_mut().push(EntryKind::Sendfile);
            }
        }
        let destroyed = Rc::new(RefCell::new(Vec::new()));
        {
            let buffer = new_buffer(4);
            let request = Box::new(Request(Rc::clone(&destroyed)));
            assert_eq!(buffer.with(|queue| queue.push_file(request, 40)), Ok(()));
            swr_cpp_buffer_typed_close(&buffer);
            assert_eq!(swr_cpp_buffer_count(&buffer), 2);
            assert_eq!(swr_cpp_buffer_length(&buffer), 0);
            assert_eq!(swr_cpp_buffer_held(&buffer), 40, "the request is held");
            swr_cpp_buffer_pop(&buffer);
            assert_eq!(swr_cpp_buffer_held(&buffer), 0, "and refunded when popped");
            assert_eq!(*destroyed.borrow(), [EntryKind::Sendfile]);
            assert_eq!(swr_cpp_buffer_typed_front(&buffer).kind, EntryKind::Close);
        }
        assert_eq!(*destroyed.borrow(), [EntryKind::Sendfile]);
    }

    /// The held total the queue caches for the connection's budget is always the
    /// queue's own (queued bytes and sendfile footprints), read before anything
    /// refreshes it: across appends, file requests, pops, a send that takes the queue
    /// out and gives it back, a drain, and the queue's end.
    #[test]
    fn the_cached_held_total_is_always_the_queues_own() {
        fn agrees(buffer: &OutputQueue) -> usize {
            let cached = swr_cpp_buffer_held(buffer);
            let real = buffer.with(|queue| queue.held());
            assert_eq!(cached, real, "cached {cached}, real {real}");
            cached
        }
        let buffer = new_buffer(4);
        assert_eq!(agrees(&buffer), 0, "empty");
        buffer.append(b"abcdef");
        assert_eq!(agrees(&buffer), 6, "two chunks of data");
        assert_eq!(
            buffer.with(|queue| queue.push_file(Box::new(()), 40)),
            Ok(())
        );
        assert_eq!(agrees(&buffer), 46, "and a file request");
        buffer.append_from(&[b"gh".as_slice(), b"ij"], 1);
        assert_eq!(agrees(&buffer), 49, "a vectored append past its offset");
        swr_cpp_buffer_pop(&buffer);
        assert_eq!(agrees(&buffer), 45, "a chunk popped");
        // A send takes the queue out and gives it back.
        let mut queue = buffer.take_queue().expect("the queue");
        assert!(queue.pop().is_ok());
        buffer.put_queue(queue);
        assert_eq!(agrees(&buffer), 43, "popped while lent");
        swr_cpp_buffer_pop(&buffer);
        assert_eq!(agrees(&buffer), 3, "the file request popped");
        drain(&buffer);
        assert_eq!(agrees(&buffer), 0, "drained");
        drop(buffer);
    }

    /// `TEST(buffer, zero_byte_append_throws_without_changing_buffer)`.
    #[test]
    fn zero_byte_append_throws_without_changing_buffer() {
        let buffer = new_buffer(4);
        buffer.append(b"keep");
        assert_eq!(buffer.with(|queue| queue.append(&[])), Err(Error::Invalid));
        assert!(unchanged(&buffer));
    }

    /// `TEST(buffer, zero_length_iov_entry_is_rejected_before_append)`.
    #[test]
    fn zero_length_iov_entry_is_rejected_before_append() {
        let buffer = new_buffer(4);
        buffer.append(b"keep");
        assert_eq!(
            try_append_from(&buffer, &[b"input", &[]], 0),
            Err(Error::Invalid)
        );
        assert!(unchanged(&buffer));
    }

    /// `TEST(buffer, length_overflow_is_rejected_before_reading_input)`. No slice is
    /// `SIZE_MAX` long, so that vector goes to the length check the appends start with.
    #[test]
    #[cfg_attr(miri, ignore = "Miri has no mmap")]
    fn length_overflow_is_rejected_before_reading_input() {
        let buffer = new_buffer(4);
        buffer.append(b"keep");
        let front = swr_cpp_buffer_typed_front(&buffer).data;
        let input = Untouched::new(u32::MAX as usize);

        assert_eq!(
            buffer.with(|queue| queue.append(input.bytes())),
            Err(Error::Overflow)
        );
        assert_eq!(
            try_append_from(&buffer, &[input.bytes(), b"x"], 0),
            Err(Error::Overflow)
        );
        let queued = swr_cpp_buffer_length(&buffer);
        assert_eq!(
            crate::buffer::span(queued, [usize::MAX, 1].into_iter(), 0),
            Err(Error::Overflow)
        );

        assert_eq!(swr_cpp_buffer_typed_front(&buffer).data, front);
        assert!(unchanged(&buffer));
    }

    /// `TEST(buffer, large_offset_is_checked_before_narrowing)`.
    #[test]
    fn large_offset_is_checked_before_narrowing() {
        let buffer = new_buffer(4);
        buffer.append_from(&[&b"tail"[..]], i64::MAX);
        assert!(swr_cpp_buffer_empty(&buffer));
    }

    /// `TEST(buffer, skipped_prefix_does_not_count_toward_buffer_limit)`.
    #[test]
    #[cfg(target_pointer_width = "64")]
    #[cfg_attr(miri, ignore = "Miri has no mmap")]
    fn skipped_prefix_does_not_count_toward_buffer_limit() {
        let tail = b"tail";
        let prefix_length = u32::MAX as usize + 64;
        let prefix = Untouched::new(prefix_length);
        let buffer = new_buffer(3);
        buffer.append_from(
            &[prefix.bytes(), tail],
            i64::try_from(prefix_length).unwrap(),
        );
        assert_eq!(swr_cpp_buffer_length(&buffer) as usize, tail.len());
        assert_eq!(drain(&buffer), tail);
    }

    /// Ported from the `tests/modules/buffer/iovec.cc` fixture: twelve positive offset-0
    /// vectors of three-byte binary parts, appended whole and drained entry by entry.
    #[test]
    fn positive_iovec_vectors() {
        // POSIX `struct iovec`: a pointer, then a `size_t`.
        let word = size_of::<usize>();
        assert_eq!(
            (
                size_of::<libc::iovec>(),
                align_of::<libc::iovec>(),
                std::mem::offset_of!(libc::iovec, iov_base),
                std::mem::offset_of!(libc::iovec, iov_len),
            ),
            (2 * word, word, 0, word)
        );
        let mut cases = 0;
        for count in [1u8, 8, 9, 32] {
            let bytes: Vec<[u8; 3]> = (0..count).map(|i| [0, i, 255]).collect();
            let parts: Vec<&[u8]> = bytes.iter().map(|part| &part[..]).collect();
            let expected = bytes.concat();
            for chunk in [0u32, 1, 4] {
                with_buffer(chunk, |buffer| {
                    buffer.append_from(&parts, 0);
                    assert_eq!(swr_cpp_buffer_length(buffer) as usize, expected.len());
                    let effective = if chunk == 0 {
                        i32::MAX as usize
                    } else {
                        chunk as usize
                    };
                    assert_eq!(
                        swr_cpp_buffer_count(buffer),
                        expected.len().div_ceil(effective)
                    );
                    let mut copied = Vec::new();
                    while !swr_cpp_buffer_empty(buffer) {
                        let front = swr_cpp_buffer_typed_front(buffer);
                        assert_eq!(front.offset, 0);
                        copied.extend_from_slice(unsafe {
                            std::slice::from_raw_parts(front.data, front.length as usize)
                        });
                        swr_cpp_buffer_pop(buffer);
                        assert_eq!(
                            swr_cpp_buffer_length(buffer) as usize,
                            expected.len() - copied.len()
                        );
                    }
                    assert_eq!(copied, expected);
                    assert_eq!(swr_cpp_buffer_count(buffer), 0);
                });
                cases += 1;
            }
        }
        assert_eq!(cases, 12);
    }

    #[test]
    fn typed_cursor_close_and_teardown() {
        with_buffer(2, |this| {
            assert!(swr_cpp_buffer_empty(this));
            this.append(b"abc");
            swr_cpp_buffer_typed_close(this);
            assert_eq!(
                (swr_cpp_buffer_length(this), swr_cpp_buffer_count(this)),
                (3, 3)
            );
            let view = swr_cpp_buffer_typed_front(this);
            assert_eq!(
                (view.kind, view.length, view.offset),
                (EntryKind::Data, 2, 0)
            );
            swr_cpp_buffer_typed_consume(this, &view, 1);
            assert_eq!(swr_cpp_buffer_typed_front(this).offset, 1);
            swr_cpp_buffer_pop(this);
            swr_cpp_buffer_pop(this);
            assert_eq!(swr_cpp_buffer_typed_front(this).kind, EntryKind::Close);
            // Teardown pops the queued CLOSE marker.
        });
    }

    #[test]
    fn new_and_delete_buffer() {
        let buffer = new_buffer(4);
        buffer.append(b"abcdef");
        assert_eq!(swr_cpp_buffer_count(&buffer), 2);
        // Deleting a non-empty Buffer pops its entries first.
        drop(buffer);
    }

    /// Ported from the `tests/modules/buffer/typed.cc` fixture: the DATA cursor and an
    /// inert CLOSE marker at chunk sizes 1, 3, 16 and 0, and the front's layout.
    #[test]
    fn typed_queue_facade() {
        assert_eq!(
            (
                size_of::<Front>(),
                align_of::<Front>(),
                std::mem::offset_of!(Front, data),
                std::mem::offset_of!(Front, token),
                std::mem::offset_of!(Front, generation),
            ),
            (40, 8, 16, 24, 32)
        );
        let bytes = [b'a', 0, 255, b'b', b'c', b'd', b'e'];
        for chunk in [1u32, 3, 16, 0] {
            let queue = new_buffer(chunk);
            queue.append(&bytes);
            swr_cpp_buffer_typed_close(&queue);
            let mut copied = 0;
            while swr_cpp_buffer_typed_front(&queue).kind == EntryKind::Data {
                let front = swr_cpp_buffer_typed_front(&queue);
                assert_eq!(front.offset, 0);
                assert_eq!(
                    unsafe { std::slice::from_raw_parts(front.data, front.length as usize) },
                    &bytes[copied..copied + front.length as usize]
                );
                swr_cpp_buffer_typed_consume(&queue, &front, 1);
                let next = swr_cpp_buffer_typed_front(&queue);
                assert!(next.offset == 1 && next.generation == front.generation);
                assert_eq!(swr_cpp_buffer_length(&queue) as usize, bytes.len() - copied);
                swr_cpp_buffer_typed_consume(&queue, &next, next.length - next.offset);
                copied += next.length as usize;
                swr_cpp_buffer_pop(&queue);
                assert_eq!(swr_cpp_buffer_length(&queue) as usize, bytes.len() - copied);
            }
            assert_eq!(copied, bytes.len());
            assert_eq!(swr_cpp_buffer_typed_front(&queue).kind, EntryKind::Close);
            swr_cpp_buffer_pop(&queue);
            assert!(swr_cpp_buffer_empty(&queue) && swr_cpp_buffer_length(&queue) == 0);
        }
    }
}
