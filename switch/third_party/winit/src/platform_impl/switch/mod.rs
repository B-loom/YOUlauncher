//! Nintendo Switch (Horizon OS, libnx) platform. Added by YOUlauncher.
//!
//! One window: libnx's default `NWindow`, 1280x720 handheld and 1920x1080 docked. Input comes
//! from libnx's HID: the touch screen acts as the mouse (a finger is the left button), and a USB
//! keyboard and mouse work as they do on a PC. The Joy-Con and Pro Controller are not read here:
//! the game reads them as its controller (switch/crates/youlauncher-switch/src/switch/pad.rs).
//!
//! raw-window-handle has no Switch variant: the window is handed out as an `AndroidNdk` handle
//! holding the `NWindow*` and the display as `Android`, which is what EGL needs on both systems
//! (`eglGetDisplay(EGL_DEFAULT_DISPLAY)`, `eglCreateWindowSurface` on the native window).

#![cfg(switch_platform)]

use std::fmt::{self, Display, Formatter};

use smol_str::SmolStr;

use crate::dpi::{PhysicalPosition, PhysicalSize};
use crate::keyboard::Key;

pub(crate) use self::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy, OwnedDisplayHandle};
mod event_loop;
mod keymap;

pub use self::window::Window;
mod window;

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PlatformSpecificEventLoopAttributes {}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct WindowId(u64);

impl WindowId {
    pub const fn dummy() -> Self {
        WindowId(0)
    }
}

impl From<WindowId> for u64 {
    fn from(id: WindowId) -> Self {
        id.0
    }
}

impl From<u64> for WindowId {
    fn from(id: u64) -> Self {
        Self(id)
    }
}

/// The id of the only window.
pub(crate) const MAIN_WINDOW: WindowId = WindowId(1);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct DeviceId;

impl DeviceId {
    pub const fn dummy() -> Self {
        DeviceId
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PlatformSpecificWindowAttributes;

#[derive(Clone, Debug)]
pub struct OsError(String);

impl Display for OsError {
    fn fmt(&self, fmt: &mut Formatter<'_>) -> Result<(), fmt::Error> {
        fmt.write_str(&self.0)
    }
}

pub(crate) use crate::cursor::{
    NoCustomCursor as PlatformCustomCursor, NoCustomCursor as PlatformCustomCursorSource,
};
pub(crate) use crate::icon::NoIcon as PlatformIcon;

/// The screen: the console's own (handheld) or the TV (docked).
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MonitorHandle;

/// The frame the window takes: `YOULAUNCHER_SWITCH_FRAME` (`<width>x<height>`, set by
/// YOULAUNCHER's homebrew for its picture quality, youlauncher-switch quality.rs), else the
/// screen's. It stays for the whole run (event_loop.rs): the system scales it to either screen.
/// The frame's size while YOUlauncher's launcher still holds the screen (`claim_screen`).
pub(crate) static PENDING_SIZE: std::sync::Mutex<Option<(u32, u32)>> = std::sync::Mutex::new(None);

/// Takes the screen from YOUlauncher's launcher, if it still holds it, and gives the frame the
/// window's size: before the first EGL surface on the window.
pub(crate) fn claim_screen() {
    let Some((width, height)) = PENDING_SIZE.lock().unwrap().take() else { return };
    nx_sys::handover::request();
    let rc = unsafe { nx_sys::nwindowSetDimensions(nx_sys::nwindowGetDefault(), width, height) };
    if rc != 0 {
        eprintln!("winit: nwindowSetDimensions({width}x{height}) failed ({rc:#x})");
    }
}

pub(crate) fn frame_size() -> (u32, u32) {
    std::env::var("YOULAUNCHER_SWITCH_FRAME")
        .ok()
        .and_then(|value| {
            let (width, height) = value.split_once('x')?;
            Some((width.parse().ok()?, height.parse().ok()?))
        })
        .filter(|&(width, height): &(u32, u32)| (1..=1920).contains(&width) && (1..=1080).contains(&height))
        .unwrap_or_else(screen_size)
}

/// The framebuffer size for the current operation mode.
pub(crate) fn screen_size() -> (u32, u32) {
    if unsafe { nx_sys::appletGetOperationMode() } == nx_sys::AppletOperationMode_Console {
        (1920, 1080)
    } else {
        (1280, 720)
    }
}

impl MonitorHandle {
    pub fn name(&self) -> Option<String> {
        let docked =
            unsafe { nx_sys::appletGetOperationMode() } == nx_sys::AppletOperationMode_Console;
        Some(if docked { "TV" } else { "Nintendo Switch" }.to_owned())
    }

    pub fn size(&self) -> PhysicalSize<u32> {
        screen_size().into()
    }

    pub fn position(&self) -> PhysicalPosition<i32> {
        (0, 0).into()
    }

    pub fn scale_factor(&self) -> f64 {
        1.0
    }

    pub fn refresh_rate_millihertz(&self) -> Option<u32> {
        Some(60000)
    }

    pub fn video_modes(&self) -> impl Iterator<Item = VideoModeHandle> {
        std::iter::once(VideoModeHandle {
            size: screen_size(),
            bit_depth: 32,
            refresh_rate_millihertz: 60000,
            monitor: self.clone(),
        })
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct VideoModeHandle {
    size: (u32, u32),
    bit_depth: u16,
    refresh_rate_millihertz: u32,
    monitor: MonitorHandle,
}

impl VideoModeHandle {
    pub fn size(&self) -> PhysicalSize<u32> {
        self.size.into()
    }

    pub fn bit_depth(&self) -> u16 {
        self.bit_depth
    }

    pub fn refresh_rate_millihertz(&self) -> u32 {
        self.refresh_rate_millihertz
    }

    pub fn monitor(&self) -> MonitorHandle {
        self.monitor.clone()
    }
}

/// `PhysicalKeyExtScancode`: the scancode is the USB HID usage id libnx reports.
pub(crate) fn physicalkey_to_scancode(key: crate::keyboard::PhysicalKey) -> Option<u32> {
    keymap::usage_of(key).map(u32::from)
}

pub(crate) fn scancode_to_physicalkey(scancode: u32) -> crate::keyboard::PhysicalKey {
    match u8::try_from(scancode) {
        Ok(usage) => keymap::physical(usage),
        Err(_) => crate::keyboard::PhysicalKey::Unidentified(crate::keyboard::NativeKeyCode::Unidentified),
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct KeyEventExtra {
    pub key_without_modifiers: Key,
    pub text_with_all_modifiers: Option<SmolStr>,
}
