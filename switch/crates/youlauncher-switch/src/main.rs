//! YOUlauncher Horizon for Nintendo Switch.
//!
//! Step (a) of the port: a homebrew with std, a GLES window and the Switch's inputs, so that the
//! platform layer the Horizon engine will run on is proven on the console and in emulators.

// An allocation the heap refuses is logged with its backtrace (switch/mod.rs).
#![cfg_attr(all(target_os = "horizon", target_arch = "aarch64"), feature(alloc_error_hook))]

#[cfg(all(target_os = "horizon", target_arch = "aarch64"))]
mod switch;

// The PC launcher's look, compiled as it is: the Switch launcher (switch/launcher/) has the same
// colours, fonts, buttons and icons. Their `use eframe::egui` is egui (crates/eframe-shim);
// icons.rs finds the theme as `crate::theme`, so both sit at the crate's root.
#[cfg(all(target_os = "horizon", target_arch = "aarch64"))]
#[allow(dead_code)]
#[path = "../../../../crates/app/src/theme.rs"]
mod theme;
#[cfg(all(target_os = "horizon", target_arch = "aarch64"))]
#[allow(dead_code)]
#[path = "../../../../crates/app/src/icons.rs"]
mod icons;

#[cfg(all(target_os = "horizon", target_arch = "aarch64"))]
fn main() {
    switch::run();
}

#[cfg(not(all(target_os = "horizon", target_arch = "aarch64")))]
fn main() {
    eprintln!("youlauncher-switch runs on the Nintendo Switch: build it with switch/build.ps1.");
    std::process::exit(2);
}
