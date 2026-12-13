#[cfg(all(unix, not(any(target_os = "macos", target_os = "android", target_os = "emscripten", target_os = "horizon"))))]
mod linux;
#[cfg(all(
	unix,
	not(any(target_os = "macos", target_os = "android", target_os = "emscripten", target_os = "horizon"))
))]
pub use linux::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(target_os = "macos")]
mod osx;
#[cfg(target_os = "macos")]
pub use osx::*;

// YOUlauncher: the Nintendo Switch (Horizon OS) keeps the clipboard inside the process.
#[cfg(target_os = "horizon")]
mod switch;
#[cfg(target_os = "horizon")]
pub use switch::*;
