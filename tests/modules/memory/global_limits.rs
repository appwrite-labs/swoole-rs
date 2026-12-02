//! The final-tag `GlobalMemoryTest` cases, with typed failures in place of throws.
use super::*;

fn pool(shared: bool) -> GlobalMemory {
    crate::swr_v1_core_set_pagesize(4096);
    GlobalMemory::new(4096, shared).unwrap()
}

fn bytes(pool: &GlobalMemory, size: u32) -> *mut u8 {
    let block = pool.alloc(size).unwrap().cast::<u8>();
    assert!(!block.is_null());
    assert_eq!(block.addr() % 8, 0);
    assert!(
        unsafe { std::slice::from_raw_parts(block, size as usize) }
            .iter()
            .all(|b| *b == 0)
    );
    block
}

fn contents(block: *const u8, size: usize, value: u8) {
    assert_eq!(
        unsafe { std::slice::from_raw_parts(block, size) },
        vec![value; size]
    );
}

#[test]
fn allocations_are_zeroed_aligned_and_independent() {
    for shared in [false, true] {
        let pool = pool(shared);
        let mut blocks = Vec::new();
        for size in [1, 7, 8, 9, 31, 63] {
            let block = bytes(&pool, size);
            unsafe { block.write_bytes(u8::try_from(size).unwrap(), size as usize) };
            blocks.push((block, size));
        }
        for (block, size) in blocks {
            contents(block, size as usize, u8::try_from(size).unwrap());
        }
        assert_eq!(pool.memory_size(), 4096);
    }
}

#[test]
fn exact_page_fill_rolls_over_without_invalidating_old_allocations() {
    for shared in [false, true] {
        let pool = pool(shared);
        let initial = pool.capacity();
        let first = bytes(&pool, 1);
        unsafe { first.write(b'x') };
        let overhead = initial - pool.capacity() - 8;
        let middle = bytes(&pool, 2048);
        unsafe { middle.write_bytes(b'm', 2048) };
        let remaining = pool.capacity() - overhead;
        let tail = bytes(&pool, u32::try_from(remaining).unwrap());
        unsafe { tail.write_bytes(b't', remaining) };
        assert_eq!(pool.capacity(), 0);
        assert_eq!(pool.memory_size(), 4096);
        bytes(&pool, 1);
        assert_eq!(pool.memory_size(), 8192);
        contents(first, 1, b'x');
        contents(middle, 2048, b'm');
        contents(tail, remaining, b't');
    }
}

#[test]
fn oversized_requests_fail_without_changing_pool_state() {
    for shared in [false, true] {
        let pool = pool(shared);
        let kept = bytes(&pool, 4);
        unsafe { kept.copy_from_nonoverlapping(b"kept".as_ptr(), 4) };
        let capacity = pool.capacity();
        for size in [2049, 4096, 4097, u32::MAX, u32::MAX - 1] {
            assert_eq!(pool.alloc(size), Err(AllocationError::InvalidSize));
        }
        assert_eq!(pool.capacity(), capacity);
        assert_eq!(pool.memory_size(), 4096);
        assert_eq!(unsafe { std::slice::from_raw_parts(kept, 4) }, b"kept");
        bytes(&pool, 4);
    }
}

#[test]
fn half_chunk_limit_is_inclusive() {
    for shared in [false, true] {
        let pool = pool(shared);
        let first = bytes(&pool, 2047);
        unsafe { first.write_bytes(b'a', 2047) };
        bytes(&pool, 2048);
        assert_eq!(pool.memory_size(), 8192);
        contents(first, 2047, b'a');
    }
}

#[test]
#[cfg(not(miri))]
fn caller_boundaries_reject_large_arrays_and_preserve_existing_words() {
    if crate::utilities::isolated_process::run_in_child(
        "memory::members::limit_tests::caller_boundaries_reject_large_arrays_and_preserve_existing_words",
    ) {
        return;
    }
    assert!(crate::swr_v1_core_init());
    pool::init();
    let word = pool::PooledWord::<AtomicU32>::allocate().unwrap();
    word.store(42, Ordering::Relaxed);
    let capacity = pool::memory_size();
    // Past half a page is upstream's `std::invalid_argument`, which `ProcessPool::create`
    // reports as a too-large `worker_num` (#6058).
    assert_eq!(
        pool::alloc(crate::constants::SW_GLOBAL_MEMORY_PAGESIZE / 2 + 1),
        Err(AllocationError::InvalidSize)
    );
    assert!(
        pool::words::<AtomicU32>(crate::constants::SW_GLOBAL_MEMORY_PAGESIZE as usize / 8 + 1)
            .is_none()
    );
    assert!(pool::words::<AtomicU32>(usize::MAX).is_none());
    assert_eq!(pool::memory_size(), capacity);
    assert_eq!(word.load(Ordering::Relaxed), 42);
    let next = pool::PooledWord::<AtomicU32>::allocate().unwrap();
    assert_eq!(next.load(Ordering::Relaxed), 0);
    pool::delete();
    assert!(pool::alloc(8).is_err());
    assert!(pool::PooledWord::<AtomicU32>::allocate().is_none());
    assert_eq!(word.load(Ordering::Relaxed), 42);
}
