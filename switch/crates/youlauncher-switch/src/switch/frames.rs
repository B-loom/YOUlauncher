//! Frames shown on the screen, counted where they leave for it: the link sends every call of
//! eglSwapBuffers (wgpu's OpenGL ES backend, the test screen) here first (`--wrap`, build.rs).
//! The memory watcher (game.rs) logs the rate, on the console as in an emulator.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};

static FRAMES: AtomicU64 = AtomicU64::new(0);

unsafe extern "C" {
    fn __real_eglSwapBuffers(display: *mut c_void, surface: *mut c_void) -> u32;
}

#[unsafe(no_mangle)]
extern "C" fn __wrap_eglSwapBuffers(display: *mut c_void, surface: *mut c_void) -> u32 {
    FRAMES.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the caller's arguments, for EGL's own function.
    unsafe { __real_eglSwapBuffers(display, surface) }
}

/// Frames shown since the start.
pub fn shown() -> u64 {
    FRAMES.load(Ordering::Relaxed)
}
