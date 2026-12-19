//! YOUlauncher (Android): the game's event loops are made from the app's `AndroidApp`, which
//! winit needs on Android (`EventLoop::new()` alone panics there). The Android app
//! (android/crates/youlauncher-android) sets [`APP`] before it starts the game; elsewhere
//! [`event_loop`] is `EventLoop::new()`.

#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

/// The app Android started (android-activity's `android_main`).
#[cfg(target_os = "android")]
pub static APP: std::sync::OnceLock<AndroidApp> = std::sync::OnceLock::new();

/// A new event loop for the game's window: on Android, bound to [`APP`].
pub fn event_loop() -> Result<winit::event_loop::EventLoop<()>, winit::error::EventLoopError> {
    #[allow(unused_mut)]
    let mut builder = winit::event_loop::EventLoop::builder();
    #[cfg(target_os = "android")]
    if let Some(app) = APP.get() {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        builder.with_android_app(app.clone());
    }
    builder.build()
}

/// The finger that acts as the mouse: its touch id plus one, 0 when no finger is down.
#[cfg(target_os = "android")]
static POINTER_FINGER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Set when the finger acting as the mouse touches down: a menu's text field asks for the phone's keyboard
/// only when it is tapped (game/interface/ime.rs), not when a screen opens with it focused. The
/// press, not the release: a button acts on the press, so the screen it opens (the world list with
/// its search focused) is already up when ime.rs reads the flag, and the flag goes with that screen.
#[cfg(target_os = "android")]
pub static TAPPED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where that finger touched down (window pixels): ime.rs brings the keyboard back only for a tap
/// on the focused field, not anywhere on its screen (the creative inventory's search, build 7).
#[cfg(target_os = "android")]
pub static TAP_AT: std::sync::Mutex<Option<[f64; 2]>> = std::sync::Mutex::new(None);

/// Where the cursor goes once the finger lifts: off the window, so nothing stays "hovered" with
/// its tooltip open over the screen (the server version's long tooltip, build 7).
#[cfg(target_os = "android")]
const NO_FINGER: winit::dpi::PhysicalPosition<f64> = winit::dpi::PhysicalPosition::new(-10_000.0, -10_000.0);

/// Gives `each` the window events the game should see for `event`. On Android a screen has
/// touches and no mouse: the first finger down becomes the mouse (move, left press, left release),
/// so the menus work by touch; other fingers are left for the touch controls. Elsewhere the
/// system already turns touches into mouse events, and `event` passes as it is.
pub fn touch_as_mouse(event: winit::event::WindowEvent, mut each: impl FnMut(winit::event::WindowEvent)) {
    #[cfg(target_os = "android")]
    if let winit::event::WindowEvent::Touch(touch) = &event {
        use std::sync::atomic::Ordering;
        use winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
        let finger = touch.id.wrapping_add(1);
        let held = POINTER_FINGER.load(Ordering::Relaxed);
        let moved = WindowEvent::CursorMoved { device_id: touch.device_id, position: touch.location };
        let button = |state| WindowEvent::MouseInput { device_id: touch.device_id, state, button: MouseButton::Left };
        match touch.phase {
            TouchPhase::Started if held == 0 => {
                POINTER_FINGER.store(finger, Ordering::Relaxed);
                TAPPED.store(true, Ordering::Relaxed);
                *TAP_AT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some([touch.location.x, touch.location.y]);
                each(moved);
                each(button(ElementState::Pressed));
            }
            TouchPhase::Moved if held == finger => each(moved),
            TouchPhase::Ended | TouchPhase::Cancelled if held == finger => {
                POINTER_FINGER.store(0, Ordering::Relaxed);
                each(moved);
                each(button(ElementState::Released));
                // A finger isn't a mouse resting on the screen: once it lifts, nothing is
                // pointed at, and no tooltip stays open (they are long, and drawn large here).
                each(WindowEvent::CursorMoved { device_id: touch.device_id, position: NO_FINGER });
            }
            _ => {}
        }
        return;
    }
    each(event);
}

/// The game's window surface is given up (Android took the window: another app on the screen, or
/// the phone locked): no frame is drawn until the window comes back and the surface is made again
/// (game/runtime/window_handler.rs). Drawing on the gone window's swapchain left the screen black
/// when the player came back.
#[cfg(target_os = "android")]
pub static SURFACE_GONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The phone's keyboard height over the window, in pixels, from the app (YOUlauncher's
/// `system::keyboard_height`, through JNI): the chat moves up over it.
pub static KEYBOARD_HEIGHT: std::sync::OnceLock<fn() -> u32> = std::sync::OnceLock::new();

/// [`KEYBOARD_HEIGHT`], asked at most every 120 ms (each ask goes through JNI); 0 elsewhere.
pub fn keyboard_height() -> u32 {
    #[cfg(target_os = "android")]
    {
        use std::sync::Mutex;
        use std::time::{Duration, Instant};
        static LAST: Mutex<Option<(Instant, u32)>> = Mutex::new(None);
        let Some(ask) = KEYBOARD_HEIGHT.get() else {
            return 0;
        };
        let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match *last {
            Some((when, height)) if when.elapsed() < Duration::from_millis(120) => height,
            _ => {
                let height = ask();
                *last = Some((Instant::now(), height));
                height
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        0
    }
}

/// A message from the app for the player, shown as one of the game's notices (a system toast,
/// top right) whatever screen is up: a title and its text. YOUlauncher's folder buttons say there
/// what the phone needs before they can open a folder (build 9).
#[cfg(any(target_os = "android", target_os = "horizon"))]
pub static NOTICE: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

/// Puts up `title` and `text` as the game's next notice (see [`NOTICE`]).
#[cfg(any(target_os = "android", target_os = "horizon"))]
pub fn notice(title: &str, text: &str) {
    *NOTICE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((title.to_owned(), text.to_owned()));
}

/// The notice waiting to be shown, taken (see [`NOTICE`]).
#[cfg(any(target_os = "android", target_os = "horizon"))]
pub fn take_notice() -> Option<(String, String)> {
    NOTICE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()
}
