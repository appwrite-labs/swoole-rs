//! Coroutine stacks, their lower guard page and the usage markers sampled by context.rs.

use crate::{CellExt, sys};
use core::ffi::{c_int, c_void};
use core::mem::MaybeUninit;
use std::cell::Cell;
use std::ptr::{self, NonNull};

const START: usize = 64 * 1024;
const MAGIC: &[u8] = b"swoole_coroutine#5652a7fb2b38be";
/// Legacy protection flag. Every allocated stack now has a guard.
pub const STACK_PROTECT: u32 = 1;
/// Write the usage markers.
pub const STACK_MARK: u32 = 2;

// A burst of 32 requests can return both a handler and a child stack per request
// in a single timer tick. Keep that many on demand, with a per-mapping size cap.
const RETAIN: usize = 64;
const MAX_REUSABLE: u32 = 2 * 1024 * 1024;
thread_local! {
    static IDLE: Cell<Vec<Mapping>> = const { Cell::new(Vec::new()) };
}

fn offsets() -> impl Iterator<Item = usize> {
    std::iter::successors(Some(START), |offset| offset.checked_mul(2))
}

/// The full mapping starts one page below the usable memory. It has one owner,
/// either a live context or the allocating thread's idle list.
struct Mapping {
    start: NonNull<c_void>,
    page: u32,
    size: u32,
}

impl Mapping {
    fn new(size: u32) -> Option<Self> {
        let page = u32::try_from(sys::sysconf(libc::_SC_PAGESIZE)).ok()?;
        if page == 0 || size == 0 {
            return None;
        }
        let total = (size as usize).checked_add(page as usize)?;
        if total > isize::MAX as usize {
            return None;
        }
        let start = NonNull::new(sys::map_anonymous(total, false, true))?;
        let mapping = Self { start, page, size };
        mapping.protect().then_some(mapping)
    }

    fn protect(&self) -> bool {
        /// Constructed here for the unused first page of this fresh mapping only.
        #[repr(transparent)]
        struct Fresh(*mut c_void);
        #[repr(transparent)]
        struct Protection(c_int);
        unsafe extern "C" {
            safe fn mprotect(at: Fresh, len: usize, protection: Protection) -> c_int;
            #[cfg(target_os = "linux")]
            safe fn madvise(at: Fresh, len: usize, advice: Protection) -> c_int;
        }
        let page = self.page as usize;
        #[cfg(target_os = "linux")]
        {
            // Linux 6.13 added lightweight guards. They do not split the VMA,
            // keeping the map count low even for many suspended coroutines.
            const MADV_GUARD_INSTALL: c_int = 102;
            if madvise(
                Fresh(self.start.as_ptr()),
                page,
                Protection(MADV_GUARD_INSTALL),
            ) == 0
            {
                return true;
            }
        }
        mprotect(
            Fresh(self.start.as_ptr()),
            page,
            Protection(libc::PROT_NONE),
        ) == 0
    }

    const fn base(&self) -> *mut u8 {
        self.start
            .as_ptr()
            .cast::<u8>()
            .wrapping_add(self.page as usize)
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        /// The complete mapping, including the guard. Only its owner unmaps it.
        #[repr(transparent)]
        struct Released(*mut c_void);
        unsafe extern "C" {
            safe fn munmap(mapping: Released, len: usize) -> c_int;
        }
        munmap(
            Released(self.start.as_ptr()),
            self.page as usize + self.size as usize,
        );
    }
}

/// A coroutine's usable C stack. Thread contexts have no separate mapping.
pub struct Stack(Option<Mapping>);

impl Stack {
    #[must_use]
    pub const fn none(_flags: u32) -> Self {
        Self(None)
    }

    /// Return exactly the requested usable size, or none if allocation or protection failed.
    #[must_use]
    pub fn alloc(size: u32, flags: u32) -> Option<Self> {
        let reused = IDLE
            .try_with(|idle| {
                idle.with_taken(|pool| {
                    let index = pool.iter().rposition(|m| m.size == size)?;
                    Some(pool.swap_remove(index))
                })
            })
            .ok()
            .flatten();
        let mapping = reused.or_else(|| Mapping::new(size))?;
        if flags & STACK_MARK != 0 {
            // SAFETY: the owned writable range starts after the guard and has exactly size bytes.
            mark(unsafe {
                std::slice::from_raw_parts_mut(
                    mapping.base().cast::<MaybeUninit<u8>>(),
                    size as usize,
                )
            });
        }
        Some(Self(Some(mapping)))
    }

    /// The lowest writable address, or null without a stack.
    #[must_use]
    pub const fn base(&self) -> *mut u8 {
        match &self.0 {
            Some(mapping) => mapping.base(),
            None => ptr::null_mut(),
        }
    }

    #[must_use]
    pub const fn size(&self) -> usize {
        match &self.0 {
            Some(mapping) => mapping.size as usize,
            None => 0,
        }
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        let Some(mapping) = self.0.take() else {
            return;
        };
        if mapping.size <= MAX_REUSABLE {
            // TLS may already be gone at thread exit. In that case, or if the
            // list is full, dropping the mapping releases it immediately.
            _ = IDLE.try_with(|idle| {
                idle.with_taken(|pool| {
                    if pool.len() < RETAIN && pool.try_reserve(1).is_ok() {
                        pool.push(mapping);
                    }
                });
            });
        }
    }
}

/// Writes the markers; bytes outside their spans stay as they were.
fn mark(stack: &mut [MaybeUninit<u8>]) {
    let size = stack.len();
    for offset in offsets().take_while(|&offset| offset <= size) {
        // `offset >= 64 KiB >= 2 * MAGIC.len()` and `offset <= size`: the span is inside.
        let span = stack.iter_mut().skip(size - offset + MAGIC.len());
        for (byte, &magic) in span.zip(MAGIC) {
            byte.write(magic);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Upstream's `Context::get_stack_usage`, which only its trace log read:
    /// twice the last sampled marker that changed, or 64 KiB.
    unsafe fn usage(stack: *const u8, size: usize) -> usize {
        let mut usage = START;
        for offset in offsets().take_while(|&offset| offset < size) {
            let index = size - offset + MAGIC.len();
            let marker =
                unsafe { std::slice::from_raw_parts(stack.wrapping_add(index), MAGIC.len()) };
            if marker != MAGIC {
                usage = offset * 2;
            }
        }
        usage
    }

    #[test]
    #[cfg_attr(miri, ignore = "Miri has no PROT_NONE guard pages")]
    fn allocated_stacks_are_marked_and_usable() {
        let size = 4 * START;
        let mut previous = ptr::null_mut::<u8>();
        let page = usize::try_from(sys::sysconf(libc::_SC_PAGESIZE)).unwrap();
        for flags in [0, STACK_MARK, STACK_PROTECT | STACK_MARK] {
            let owned = Stack::alloc(u32::try_from(size).unwrap(), flags).unwrap();
            let stack = owned.base();
            assert!(!stack.is_null());
            assert_eq!(owned.size(), size);
            let mapping = owned.0.as_ref().unwrap();
            assert_eq!(mapping.start.as_ptr().addr() + page, stack.addr());
            if !previous.is_null() {
                assert_eq!(stack, previous);
            }
            previous = stack;
            // SAFETY: both ends belong to the live stack, above the guard.
            unsafe {
                stack.write(1);
                stack.add(size - 1).write(1);
                if flags & STACK_MARK != 0 {
                    assert_eq!(usage(stack, size), START);
                    stack.add(size - START + MAGIC.len()).write(0);
                }
            }
            drop(owned);
        }
        assert!(Stack::alloc(0, 0).is_none());
        let stacks: Vec<_> = (0..RETAIN * 2)
            .map(|_| Stack::alloc(MAX_REUSABLE, 0).unwrap())
            .collect();
        drop(stacks);
        drop(Stack::alloc(MAX_REUSABLE * 2, 0).unwrap());
        IDLE.with(|idle| {
            let pool = idle.take();
            assert_eq!(pool.len(), RETAIN);
            assert!(pool.iter().all(|m| m.size <= MAX_REUSABLE));
        });
    }

    #[test]
    #[cfg_attr(miri, ignore = "every byte of 16 stacks is too slow to interpret")]
    fn marker_boundaries_and_last_changed_sample_preserve_original_accounting() {
        for size in [
            0,
            1,
            START - 1,
            START,
            START + 1,
            START * 2,
            START * 2 + 1,
            START * 16,
        ] {
            let mut memory = vec![0xa5; size];
            mark(unsafe { &mut *(ptr::from_mut::<[u8]>(&mut memory) as *mut [MaybeUninit<u8>]) });
            for (index, &byte) in memory.iter().enumerate() {
                let expected = offsets()
                    .take_while(|&offset| offset <= size)
                    .find_map(|offset| {
                        let start = size - offset + MAGIC.len();
                        (start..start + MAGIC.len())
                            .contains(&index)
                            .then(|| MAGIC[index - start])
                    })
                    .unwrap_or(0xa5);
                assert_eq!(byte, expected);
            }
            assert_eq!(unsafe { usage(memory.as_ptr(), size) }, START);
            let mut expected = START;
            for offset in offsets().take_while(|&offset| offset <= size) {
                memory[size - offset + MAGIC.len()] ^= 1;
                if offset < size {
                    expected = offset * 2;
                }
                assert_eq!(unsafe { usage(memory.as_ptr(), size) }, expected);
            }
        }
    }
}
