//! What an object's Rust data reports to Zend's cycle collector. The collector
//! frees a value once every reference to it is one an unreachable object reported,
//! so a reported reference must be one that goes when its object is freed.
use crate::{Owned, Value};
use std::cell::Cell;

unsafe extern "C" {
    /// `zend_get_gc_buffer_add_zval`.
    safe fn swr_slot_gc_add(roots: &mut GcRoots, value: &Value);
}

/// An audited enumerator of an object's native-owned PHP references.
pub struct GcTrace<T>(pub(crate) fn(&T, &mut GcRoots));

impl<T> GcTrace<T> {
    /// # Safety
    /// Report each object-owned PHP reference at most once, never a borrowed or
    /// externally owned reference. The visit must not run PHP or change ownership.
    pub const unsafe fn new(visit: fn(&T, &mut GcRoots)) -> Self {
        Self(visit)
    }
}

/// Zend's buffer of native-owned references, borrowed for one cycle collector visit.
#[repr(transparent)]
pub struct GcRoots(crate::sys::zend_get_gc_buffer);

impl GcRoots {
    /// Record one reference owned by the object being traced.
    pub fn owned(&mut self, value: &Owned) {
        swr_slot_gc_add(self, value);
    }
}

/// Seals [`Refs`] and [`Held`]: only this crate says what owns a reference.
pub trait Sealed {}

/// A container that owns PHP references: each one it reports is its alone, and
/// is released when the container drops.
pub trait Refs: Sealed {
    /// Report the references. No PHP code runs.
    fn trace(&self, roots: &mut GcRoots);
}

/// [`Refs`] an object's data holds for [`Custom::HELD`](crate::Custom::HELD), in
/// cells: methods share the data, and freeing the object empties them through `&`.
pub trait Held: Refs {
    /// Drop every reference, each out of its cell first: its destructor may run
    /// PHP code that reaches the cell again.
    fn release(&self);
}

impl Sealed for Owned {}
impl Refs for Owned {
    fn trace(&self, roots: &mut GcRoots) {
        roots.owned(self);
    }
}

impl<T: Refs> Sealed for Option<T> {}
impl<T: Refs> Refs for Option<T> {
    fn trace(&self, roots: &mut GcRoots) {
        if let Some(held) = self {
            held.trace(roots);
        }
    }
}

impl<T: Refs> Sealed for Vec<T> {}
impl<T: Refs> Refs for Vec<T> {
    fn trace(&self, roots: &mut GcRoots) {
        for held in self {
            held.trace(roots);
        }
    }
}

impl<T: Refs, const N: usize> Sealed for [T; N] {}
impl<T: Refs, const N: usize> Refs for [T; N] {
    fn trace(&self, roots: &mut GcRoots) {
        for held in self {
            held.trace(roots);
        }
    }
}
impl<T: Held, const N: usize> Held for [T; N] {
    fn release(&self) {
        self.iter().for_each(Held::release);
    }
}

// A value taken out for an access in progress is not reported, which only keeps
// its cycle.
impl<T: Refs + Default> Sealed for Cell<T> {}
impl<T: Refs + Default> Refs for Cell<T> {
    fn trace(&self, roots: &mut GcRoots) {
        let held = self.take();
        held.trace(roots);
        self.set(held);
    }
}
impl<T: Refs + Default> Held for Cell<T> {
    fn release(&self) {
        drop(self.take());
    }
}

macro_rules! tuples {
    ($(($($name:ident $index:tt),+))+) => {$(
        impl<$($name: Refs),+> Sealed for ($($name,)+) {}
        impl<$($name: Refs),+> Refs for ($($name,)+) {
            fn trace(&self, roots: &mut GcRoots) {
                $(self.$index.trace(roots);)+
            }
        }
        impl<$($name: Held),+> Held for ($($name,)+) {
            fn release(&self) {
                $(self.$index.release();)+
            }
        }
    )+};
}
tuples!((A 0, B 1) (A 0, B 1, C 2) (A 0, B 1, C 2, D 3));

/// Whether the `len` bytes at `part` lie in the `size` bytes at `whole`; nothing
/// zero-sized lies in anything.
pub(crate) const fn within(whole: usize, size: usize, part: usize, len: usize) -> bool {
    len != 0 && whole <= part && part - whole <= size && len <= size - (part - whole)
}

#[cfg(test)]
mod tests {
    use super::within;

    #[test]
    fn a_part_lies_within_only_when_every_byte_does() {
        // The whole, its first and last bytes, and a field in the middle.
        assert!(within(4096, 64, 4096, 64));
        assert!(within(4096, 64, 4096, 1));
        assert!(within(4096, 64, 4159, 1));
        assert!(within(4096, 64, 4112, 16));
        // One byte before, one past the end, and a span that runs over it.
        assert!(!within(4096, 64, 4095, 1));
        assert!(!within(4096, 64, 4160, 1));
        assert!(!within(4096, 64, 4152, 16));
        assert!(!within(4096, 64, 4095, 66));
        // Elsewhere on the heap, on either side.
        assert!(!within(4096, 64, 8192, 8));
        assert!(!within(8192, 64, 4096, 8));
        // A zero-sized part has an address but no bytes to own.
        assert!(!within(4096, 64, 4100, 0));
        assert!(!within(4096, 0, 4096, 0));
        // No sum wraps at the top of the address space.
        assert!(within(usize::MAX - 63, 64, usize::MAX - 7, 8));
        assert!(!within(usize::MAX - 63, 64, usize::MAX - 7, 9));
        assert!(!within(8, 64, 16, usize::MAX));
    }
}
