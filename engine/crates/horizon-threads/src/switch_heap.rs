//! The heap on the Nintendo Switch (Horizon OS): small blocks per thread, newlib's for the rest.
use std::alloc::{GlobalAlloc, Layout, System};

/// Blocks of up to 32 KiB aligned to at most 16 bytes from the Switch homebrew's heap
/// (`switch/crates/nx-sys/src/tcache.c`: size classes carved from one region, a free list per
/// thread), the others from newlib's ([`System`]). newlib's malloc has one lock, and a contended
/// lock of libnx goes straight to the kernel: on the console the server thread spent most of its
/// mob ticks inside newlib's malloc and free or waiting for their lock (mimalloc's heap per thread
/// on the other systems). C code (Mesa, libnx) keeps newlib's malloc; its free and realloc know the
/// region's blocks, so a block from either side may be freed by the other.
#[derive(Clone, Copy, Default)]
pub struct SwitchHeap;

/// newlib aligns every block to 16 bytes on aarch64 (`MIN_ALIGN` of std's `System` there).
const MIN_ALIGN: usize = 16;

unsafe extern "C" {
    fn nx_rust_malloc(size: usize) -> *mut u8;
    fn nx_rust_calloc(size: usize) -> *mut u8;
    fn nx_rust_realloc(ptr: *mut u8, old_size: usize, new_size: usize) -> *mut u8;
    fn nx_rust_free(ptr: *mut u8);
}

// SAFETY: blocks come from the homebrew's heap, which hands out each block once and aligns all to
// 16 bytes, or from newlib's (System's own rules).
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
        if layout.align() <= MIN_ALIGN && layout.align() <= layout.size() {
            // SAFETY: calloc's contract, a non-zero size (`align <= size`).
            unsafe { nx_rust_calloc(layout.size()) }
        } else {
            // SAFETY: the caller's layout.
            unsafe { System.alloc_zeroed(layout) }
        }
    }
    #[inline]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if layout.align() <= MIN_ALIGN {
            // SAFETY: a live block of this heap (the region's or newlib's), its size, and the
            // caller's non-zero new size; the result stays aligned to 16 bytes.
            unsafe { nx_rust_realloc(ptr, layout.size(), new_size) }
        } else {
            // SAFETY: a live newlib block (aligned past 16: never the region's), the caller's layout.
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }
}
