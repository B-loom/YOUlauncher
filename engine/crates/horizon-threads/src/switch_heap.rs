//! The heap on the Nintendo Switch (Horizon OS): newlib's, with small blocks cached per thread.
use std::alloc::{GlobalAlloc, Layout, System};

/// newlib's heap ([`System`]) for every block, with those of up to 520 bytes cached per thread
/// by the Switch homebrew (`switch/crates/nx-sys/src/tcache.c`): newlib's malloc has one lock, and
/// a contended lock of libnx goes straight to the kernel, while the game's workers allocate and
/// free small blocks all the time (mimalloc's heap per thread on the other systems). C code
/// (Mesa, libnx) keeps newlib's malloc as it is. Every cached block is a newlib block, so a block
/// from either side may be freed by the other.
#[derive(Clone, Copy, Default)]
pub struct SwitchHeap;

/// newlib aligns every block to 16 bytes on aarch64 (`MIN_ALIGN` of std's `System` there).
const MIN_ALIGN: usize = 16;

unsafe extern "C" {
    fn nx_rust_malloc(size: usize) -> *mut u8;
    fn nx_rust_free(ptr: *mut u8);
}

// SAFETY: blocks come from newlib's malloc, directly or through the cache, which hands out each
// block once (System's own rules otherwise).
unsafe impl GlobalAlloc for SwitchHeap {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() <= MIN_ALIGN && layout.align() <= layout.size() {
            // SAFETY: malloc's contract, a non-zero size (`align <= size`).
            unsafe { nx_rust_malloc(layout.size()) }
        } else {
            // SAFETY: the caller's layout.
            unsafe { System.alloc(layout) }
        }
    }
    #[inline]
    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        // SAFETY: a live newlib block, from this heap (System's included).
        unsafe { nx_rust_free(ptr) }
    }
    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's layout.
        unsafe { System.alloc_zeroed(layout) }
    }
    #[inline]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: a live newlib block (cached blocks are never live), the caller's layout.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}
