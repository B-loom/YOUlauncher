//! Switch link flags: libnx's specs file (crt0, linker script, PIE flags) and `-u` for the C
//! functions nx-sys defines for std. Nothing on other targets.

use std::env;

fn main() {
    development_changelog();
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if os != "horizon" || arch != "aarch64" {
        return;
    }
    let root = env::var("DEP_NX_ROOT").expect("nx-sys sets DEP_NX_ROOT");
    let specs = format!("{}/libnx/switch.specs", root.replace('\\', "/"));
    println!("cargo:rustc-link-arg-bins=-specs={specs}");
    for sym in env::var("DEP_NX_SHIMS").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
        println!("cargo:rustc-link-arg-bins=-Wl,-u,{sym}");
    }
    for name in env::var("DEP_NX_WRAPS").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
        println!("cargo:rustc-link-arg-bins=-Wl,--wrap={name}");
    }
    // The frames shown, counted in src/switch/frames.rs.
    println!("cargo:rustc-link-arg-bins=-Wl,--wrap=eglSwapBuffers");
    // libnx and switch-mesa again after everything (std and its dependencies come after nx-sys
    // on the command line, and the linker reads each archive once).
    for lib in ["EGL", "glapi", "drm_nouveau", "nx", "stdc++"] {
        println!("cargo:rustc-link-arg-bins=-l{lib}");
    }
    // The map file helps when a symbol is missing or the binary grows.
    let out = env::var("OUT_DIR").unwrap().replace('\\', "/");
    println!("cargo:rustc-link-arg-bins=-Wl,-Map,{out}/youlauncher-switch.map");
}

/// `switch/CHANGELOG.md`, the development builds' log (kept on the developer's PC, not published),
/// copied to OUT_DIR for the launcher; without it, a single `## Build 0`: a published copy of the
/// sources builds the same, its news coming from `switch/NOUVEAUTES.md`.
fn development_changelog() {
    let source = std::path::Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../CHANGELOG.md");
    println!("cargo:rerun-if-changed={}", source.display());
    let text = std::fs::read_to_string(&source).unwrap_or_else(|_| "## Build 0\n".to_owned());
    let out = std::path::Path::new(&env::var("OUT_DIR").unwrap()).join("CHANGELOG.md");
    std::fs::write(out, text).expect("OUT_DIR is writable");
}
