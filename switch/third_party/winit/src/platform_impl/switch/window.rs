use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use crate::cursor::Cursor;
use crate::dpi::{PhysicalPosition, PhysicalSize, Position, Size};
use crate::platform_impl::Fullscreen;
use crate::window::ImePurpose;
use crate::{error, window};

use super::event_loop::Shared;
use super::{ActiveEventLoop, MonitorHandle, OsError, WindowId, MAIN_WINDOW};

/// libnx's default window, the whole screen. There is only one.
pub struct Window {
    shared: Arc<Shared>,
}

impl Window {
    pub(crate) fn new(
        el: &ActiveEventLoop,
        _attrs: window::WindowAttributes,
    ) -> Result<Self, error::OsError> {
        let shared = el.shared.clone();
        if shared.window_open.swap(true, Ordering::AcqRel) {
            return Err(os_error!(OsError("the Switch has a single window".to_owned())));
        }
        let mut size = super::frame_size();
        // YOUlauncher's launcher shows its loading screen: it keeps the screen until the game
        // configures its surface (`platform::switch::claim_screen`), after its shaders.
        if nx_sys::handover::held() {
            // The game's device comes next: the launcher stops drawing first (its last frame
            // stays), two OpenGL contexts at once crash the console's driver.
            nx_sys::handover::quiet();
            *super::PENDING_SIZE.lock().unwrap() = Some(size);
            *shared.size.lock().unwrap() = size;
            shared.created.store(true, Ordering::Release);
            shared.wake();
            return Ok(Self { shared });
        }
        // Before any EGL surface: the framebuffer takes this size. YOUlauncher's launcher drew on
        // the window first (youlauncher-switch launcher.rs): then the frame keeps the size it had,
        // which the system scales to the screen, as when the console is docked later.
        let window = unsafe { nx_sys::nwindowGetDefault() };
        let rc = unsafe { nx_sys::nwindowSetDimensions(window, size.0, size.1) };
        if rc != 0 {
            let (mut width, mut height) = (0u32, 0u32);
            unsafe { nx_sys::nwindowGetDimensions(window, &mut width, &mut height) };
            if width == 0 || height == 0 {
                shared.window_open.store(false, Ordering::Release);
                return Err(os_error!(OsError(format!("nwindowSetDimensions failed ({rc:#x})"))));
            }
            eprintln!("winit: the frame stays {width}x{height} (nwindowSetDimensions: {rc:#x})");
            size = (width, height);
        }
        let screen = super::screen_size();
        if size != screen {
            eprintln!("winit: a {}x{} frame on the {}x{} screen", size.0, size.1, screen.0, screen.1);
        }
        *shared.size.lock().unwrap() = size;
        shared.created.store(true, Ordering::Release);
        shared.wake();
        Ok(Self { shared })
    }

    pub(crate) fn maybe_queue_on_main(&self, f: impl FnOnce(&Self) + Send + 'static) {
        f(self)
    }

    pub(crate) fn maybe_wait_on_main<R: Send>(&self, f: impl FnOnce(&Self) -> R + Send) -> R {
        f(self)
    }

    #[inline]
    pub fn id(&self) -> WindowId {
        MAIN_WINDOW
    }

    #[inline]
    pub fn primary_monitor(&self) -> Option<MonitorHandle> {
        Some(MonitorHandle)
    }

    #[inline]
    pub fn available_monitors(&self) -> VecDeque<MonitorHandle> {
        VecDeque::from([MonitorHandle])
    }

    #[inline]
    pub fn current_monitor(&self) -> Option<MonitorHandle> {
        Some(MonitorHandle)
    }

    #[inline]
    pub fn scale_factor(&self) -> f64 {
        MonitorHandle.scale_factor()
    }

    #[inline]
    pub fn request_redraw(&self) {
        self.shared.redraw.store(true, Ordering::Release);
        self.shared.wake();
    }

    #[inline]
    pub fn pre_present_notify(&self) {}

    #[inline]
    pub fn reset_dead_keys(&self) {}

    #[inline]
    pub fn inner_position(&self) -> Result<PhysicalPosition<i32>, error::NotSupportedError> {
        Ok((0, 0).into())
    }

    #[inline]
    pub fn outer_position(&self) -> Result<PhysicalPosition<i32>, error::NotSupportedError> {
        Ok((0, 0).into())
    }

    #[inline]
    pub fn set_outer_position(&self, _position: Position) {}

    #[inline]
    pub fn inner_size(&self) -> PhysicalSize<u32> {
        (*self.shared.size.lock().unwrap()).into()
    }

    #[inline]
    pub fn request_inner_size(&self, _size: Size) -> Option<PhysicalSize<u32>> {
        Some(self.inner_size())
    }

    #[inline]
    pub fn outer_size(&self) -> PhysicalSize<u32> {
        self.inner_size()
    }

    #[inline]
    pub fn set_min_inner_size(&self, _: Option<Size>) {}

    #[inline]
    pub fn set_max_inner_size(&self, _: Option<Size>) {}

    #[inline]
    pub fn title(&self) -> String {
        String::new()
    }

    #[inline]
    pub fn set_title(&self, _title: &str) {}

    #[inline]
    pub fn set_transparent(&self, _transparent: bool) {}

    #[inline]
    pub fn set_blur(&self, _blur: bool) {}

    #[inline]
    pub fn set_visible(&self, _visible: bool) {}

    #[inline]
    pub fn is_visible(&self) -> Option<bool> {
        Some(true)
    }

    #[inline]
    pub fn resize_increments(&self) -> Option<PhysicalSize<u32>> {
        None
    }

    #[inline]
    pub fn set_resize_increments(&self, _increments: Option<Size>) {}

    #[inline]
    pub fn set_resizable(&self, _resizeable: bool) {}

    #[inline]
    pub fn is_resizable(&self) -> bool {
        false
    }

    #[inline]
    pub fn set_minimized(&self, _minimized: bool) {}

    #[inline]
    pub fn is_minimized(&self) -> Option<bool> {
        Some(false)
    }

    #[inline]
    pub fn set_maximized(&self, _maximized: bool) {}

    #[inline]
    pub fn is_maximized(&self) -> bool {
        true
    }

    #[inline]
    pub(crate) fn set_fullscreen(&self, _monitor: Option<Fullscreen>) {}

    #[inline]
    pub(crate) fn fullscreen(&self) -> Option<Fullscreen> {
        Some(Fullscreen::Borderless(Some(MonitorHandle)))
    }

    #[inline]
    pub fn set_decorations(&self, _decorations: bool) {}

    #[inline]
    pub fn is_decorated(&self) -> bool {
        false
    }

    #[inline]
    pub fn set_window_level(&self, _level: window::WindowLevel) {}

    #[inline]
    pub fn set_window_icon(&self, _window_icon: Option<crate::icon::Icon>) {}

    #[inline]
    pub fn set_ime_cursor_area(&self, _position: Position, _size: Size) {}

    #[inline]
    pub fn set_ime_allowed(&self, _allowed: bool) {}

    #[inline]
    pub fn set_ime_purpose(&self, _purpose: ImePurpose) {}

    #[inline]
    pub fn focus_window(&self) {}

    #[inline]
    pub fn request_user_attention(&self, _request_type: Option<window::UserAttentionType>) {}

    #[inline]
    pub fn set_cursor(&self, _: Cursor) {}

    #[inline]
    pub fn set_cursor_position(&self, _: Position) -> Result<(), error::ExternalError> {
        Ok(())
    }

    /// The game grabs the cursor to steer the camera with a USB mouse: deltas already come as
    /// `DeviceEvent::MouseMotion` whatever the mode.
    #[inline]
    pub fn set_cursor_grab(&self, _: window::CursorGrabMode) -> Result<(), error::ExternalError> {
        Ok(())
    }

    /// No cursor is drawn here: the game draws its own.
    #[inline]
    pub fn set_cursor_visible(&self, _: bool) {}

    #[inline]
    pub fn drag_window(&self) -> Result<(), error::ExternalError> {
        Err(error::ExternalError::NotSupported(error::NotSupportedError::new()))
    }

    #[inline]
    pub fn drag_resize_window(
        &self,
        _direction: window::ResizeDirection,
    ) -> Result<(), error::ExternalError> {
        Err(error::ExternalError::NotSupported(error::NotSupportedError::new()))
    }

    #[inline]
    pub fn show_window_menu(&self, _position: Position) {}

    #[inline]
    pub fn set_cursor_hittest(&self, _hittest: bool) -> Result<(), error::ExternalError> {
        Ok(())
    }

    #[cfg(feature = "rwh_04")]
    #[inline]
    pub fn raw_window_handle_rwh_04(&self) -> rwh_04::RawWindowHandle {
        let mut handle = rwh_04::AndroidNdkHandle::empty();
        handle.a_native_window = unsafe { nx_sys::nwindowGetDefault() }.cast();
        rwh_04::RawWindowHandle::AndroidNdk(handle)
    }

    #[cfg(feature = "rwh_05")]
    #[inline]
    pub fn raw_window_handle_rwh_05(&self) -> rwh_05::RawWindowHandle {
        let mut handle = rwh_05::AndroidNdkWindowHandle::empty();
        handle.a_native_window = unsafe { nx_sys::nwindowGetDefault() }.cast();
        rwh_05::RawWindowHandle::AndroidNdk(handle)
    }

    #[cfg(feature = "rwh_05")]
    #[inline]
    pub fn raw_display_handle_rwh_05(&self) -> rwh_05::RawDisplayHandle {
        rwh_05::RawDisplayHandle::Android(rwh_05::AndroidDisplayHandle::empty())
    }

    /// The `NWindow*`, as an Android native window (see the module's documentation).
    #[cfg(feature = "rwh_06")]
    #[inline]
    pub fn raw_window_handle_rwh_06(&self) -> Result<rwh_06::RawWindowHandle, rwh_06::HandleError> {
        let window = std::ptr::NonNull::new(unsafe { nx_sys::nwindowGetDefault() }.cast())
            .ok_or(rwh_06::HandleError::Unavailable)?;
        Ok(rwh_06::RawWindowHandle::AndroidNdk(rwh_06::AndroidNdkWindowHandle::new(window)))
    }

    #[cfg(feature = "rwh_06")]
    #[inline]
    pub fn raw_display_handle_rwh_06(
        &self,
    ) -> Result<rwh_06::RawDisplayHandle, rwh_06::HandleError> {
        Ok(rwh_06::RawDisplayHandle::Android(rwh_06::AndroidDisplayHandle::new()))
    }

    #[inline]
    pub fn set_enabled_buttons(&self, _buttons: window::WindowButtons) {}

    #[inline]
    pub fn enabled_buttons(&self) -> window::WindowButtons {
        window::WindowButtons::empty()
    }

    #[inline]
    pub fn theme(&self) -> Option<window::Theme> {
        Some(window::Theme::Dark)
    }

    #[inline]
    pub fn has_focus(&self) -> bool {
        (unsafe { nx_sys::appletGetFocusState() }) == nx_sys::AppletFocusState_InFocus
    }

    pub fn set_theme(&self, _theme: Option<window::Theme>) {}

    pub fn set_content_protected(&self, _protected: bool) {}
}

impl Drop for Window {
    fn drop(&mut self) {
        self.shared.window_open.store(false, Ordering::Release);
    }
}
