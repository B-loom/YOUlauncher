//! YOUlauncher Horizon for Android.
//!
//! The YOUlauncher launcher (the PC's look and pages, as on the Switch) and the Horizon engine
//! (Minecraft 26.3 in Rust) in one Android app, one after the other on the app's main thread:
//! the launcher until Jouer, the game until "Quit Game", the launcher again. The game's files live
//! in the app's external folder (`Android/data/<package>/files`), where the PC sends what it
//! prepared from the player's own Minecraft 26.3:
//!
//! - `resources/`: what `horizon-prepare` made on the PC (never in the app: Mojang's files);
//! - `game/`: saves, `options.txt`, resource packs, screenshots (vanilla's `.minecraft`);
//! - `home/`: the game's logs and crash reports, and `youlauncher.log` (this app's output).

/// A line of the app's log (`home/youlauncher.log`, stderr).
#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => {
        eprintln!("youlauncher: {}", format!($($arg)*))
    };
}

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
mod files;
#[cfg(target_os = "android")]
mod game;
#[cfg(target_os = "android")]
mod i18n;
#[cfg(target_os = "android")]
mod launcher;
#[cfg(target_os = "android")]
mod quality;
#[cfg(target_os = "android")]
mod session;
#[cfg(target_os = "android")]
mod switch_link;
#[cfg(target_os = "android")]
mod system;
#[cfg(target_os = "android")]
mod transfer;
#[cfg(target_os = "android")]
mod update;

// The PC launcher's look, compiled as it is: the same colours, fonts, buttons and icons as the PC
// and the Switch. icons.rs finds the theme as `crate::theme`, so both sit at the crate's root.
#[cfg(target_os = "android")]
#[allow(dead_code)]
#[path = "../../../../crates/app/src/theme.rs"]
mod theme;
#[cfg(target_os = "android")]
#[allow(dead_code)]
#[path = "../../../../crates/app/src/icons.rs"]
mod icons;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    android::main(app);
}

/// The game must run on `android_main`'s thread: winit polls Android's events only from the
/// thread whose looper android-activity set up. android-activity starts that thread with
/// `std::thread::spawn`, which takes `RUST_MIN_STACK`, read at the process's first Rust thread.
/// Set when Android loads the library (before `ANativeActivity_onCreate`), it gives that thread
/// the guest-sized stack the engine's main thread needs (horizon-guest-stack). Threads started
/// without a size get it too: only address space, the pages come as they are touched.
#[cfg(target_os = "android")]
#[used]
#[unsafe(link_section = ".init_array")]
static SET_MAIN_STACK: extern "C" fn() = {
    extern "C" fn set_main_stack() {
        let size = horizon_guest_stack::GUEST_STACK_BYTES + horizon_guest_stack::HOST_HEADROOM;
        let value = std::ffi::CString::new(size.to_string()).unwrap_or_default();
        // SAFETY: runs while the library loads, before any of its threads exists; setenv copies.
        unsafe { libc::setenv(c"RUST_MIN_STACK".as_ptr(), value.as_ptr(), 1) };
    }
    set_main_stack
};
