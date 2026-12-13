//! Links libnx and switch-mesa (EGL/OpenGL ES) from devkitPro, for the Switch target only.

use std::env;
use std::path::PathBuf;

/// The `#[no_mangle]` functions of src/switch.rs that std calls.
/// `nx_rust_*` are in src/tcache.c (its own archive), for the engine's heap (`horizon-threads`,
/// `switch_heap.rs`), with `nx_heap_stats` and the `__wrap_` functions of free, realloc and
/// malloc_usable_size. Without `-u` the linker would not take them from it, the calls coming later
/// on the command line (the engine's, libc's). The same for `nx_audio_*` (src/audio.c), which
/// cpal's Switch host calls (switch/third_party/cpal-0.16.0), src/gpu_guard.c's (the guard on
/// libdrm_nouveau's submissions, `nx_gpu_push_stats`), src/stdio.c's (`nx_stdio_*`) and
/// src/keyboard.c's (`nx_keyboard`).
const SHIMS: &[&str] = &[
    "getrandom",
    "sysconf",
    "fchmodat",
    "pread",
    "pwrite",
    "__getrandom_v03_custom",
    "__getrandom_custom",
    "nx_rust_malloc",
    "nx_rust_free",
    "nx_rust_calloc",
    "nx_rust_realloc",
    "nx_heap_stats",
    "__wrap_free",
    "__wrap_realloc",
    "__wrap_malloc_usable_size",
    "nx_audio_open",
    "nx_audio_frames",
    "nx_audio_write",
    "__wrap_nouveau_pushbuf_space",
    "__wrap_nouveau_pushbuf_data",
    "nx_gpu_push_stats",
    "__wrap_nvGpuChannelKickoff",
    "__wrap_nvGpuChannelAppendEntry",
    "nx_gpu_kick_stats",
    "nx_stdio_init",
    "nx_stdio_to_pc",
    "nx_stdio_pc_write",
    "nx_keyboard",
];

/// newlib functions src/switch.rs and src/tcache.c wrap, and the libdrm_nouveau ones src/gpu_guard.c
/// does (`__wrap_<name>`, calling `__real_<name>`).
const WRAPS: &[&str] = &[
    "pthread_key_create",
    "pthread_key_delete",
    "pthread_getspecific",
    "pthread_setspecific",
    "rename",
    "pthread_mutex_lock",
    "__libc_lock_acquire_recursive",
    "free",
    "realloc",
    "malloc_usable_size",
    "pthread_create",
    "pthread_join",
    "pthread_detach",
    "nouveau_pushbuf_space",
    "nouveau_pushbuf_data",
    "nvGpuChannelKickoff",
    "nvGpuChannelAppendEntry",
];

fn main() {
    println!("cargo:rerun-if-env-changed=DEVKITPRO_WIN");
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if os != "horizon" || arch != "aarch64" {
        return;
    }
    let dkp = devkitpro();
    // The heap of Rust's small blocks, in C for gcc's __thread (build.ps1 sets
    // CC and CFLAGS for the target: devkitA64, -mtp=soft, libnx's headers).
    println!("cargo:rerun-if-changed=src/tcache.c");
    cc::Build::new().file("src/tcache.c").opt_level(2).warnings(true).compile("nx_tcache");
    // Sound: libnx's audout for cpal's Switch host.
    println!("cargo:rerun-if-changed=src/audio.c");
    cc::Build::new().file("src/audio.c").opt_level(2).warnings(true).compile("nx_audio");
    // The guard on the GPU submissions' lists (switch-mesa's libdrm_nouveau).
    println!("cargo:rerun-if-changed=src/gpu_guard.c");
    cc::Build::new().file("src/gpu_guard.c").opt_level(2).warnings(true).compile("nx_gpu_guard");
    // stdout and stderr that never fail (to the PC through nxlink, else console.log).
    println!("cargo:rerun-if-changed=src/stdio.c");
    cc::Build::new().file("src/stdio.c").opt_level(2).warnings(true).compile("nx_stdio");
    // The software keyboard (swkbd) for the launcher's text.
    println!("cargo:rerun-if-changed=src/keyboard.c");
    cc::Build::new().file("src/keyboard.c").opt_level(2).warnings(true).compile("nx_keyboard");
    println!("cargo:rustc-link-search=native={}", dkp.join("portlibs/switch/lib").display());
    println!("cargo:rustc-link-search=native={}", dkp.join("libnx/lib").display());
    // switch-mesa: EGL, the GL dispatch and the nouveau driver; its compiler is C++.
    for lib in ["EGL", "glapi", "drm_nouveau", "nx", "stdc++"] {
        // -bundle: the final link gets plain `-l<lib>`, in this order, after the Rust objects.
        println!("cargo:rustc-link-lib=static:-bundle={lib}");
    }
    // For the app's build script (DEP_NX_ROOT, DEP_NX_SHIMS): it passes -specs, which must name
    // the file, and `-u` for each C function src/switch.rs defines for std.
    println!("cargo:root={}", dkp.display());
    println!("cargo:shims={}", SHIMS.join(","));
    // Functions the link reroutes to src/switch.rs (`-Wl,--wrap=`), keeping the originals.
    println!("cargo:wraps={}", WRAPS.join(","));
}

/// devkitPro's folder as a Windows path. `DEVKITPRO` is usually the MSYS2 path `/opt/devkitpro`,
/// which native tools cannot open, so `DEVKITPRO_WIN` wins, then the default install folder.
fn devkitpro() -> PathBuf {
    if let Ok(p) = env::var("DEVKITPRO_WIN") {
        return PathBuf::from(p);
    }
    if let Ok(p) = env::var("DEVKITPRO") {
        let p = PathBuf::from(p);
        if p.join("libnx").is_dir() {
            return p;
        }
    }
    PathBuf::from(r"C:\devkitPro")
}
