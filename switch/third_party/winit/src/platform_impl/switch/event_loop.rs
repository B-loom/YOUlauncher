use std::cell::Cell;
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::dpi::PhysicalPosition;
use crate::error::EventLoopError;
use crate::event::{
    self, DeviceEvent, ElementState, KeyEvent, Modifiers, MouseButton, MouseScrollDelta,
    StartCause, TouchPhase, WindowEvent,
};
use crate::event_loop::{self, ControlFlow, DeviceEvents};
use crate::keyboard::{KeyLocation, ModifiersState, PhysicalKey};
use crate::window::{
    CustomCursor as RootCustomCursor, CustomCursorSource, Theme, WindowId as RootWindowId,
};

use super::{keymap, screen_size, DeviceId, KeyEventExtra, MonitorHandle, PlatformSpecificEventLoopAttributes, MAIN_WINDOW};

/// How long `ControlFlow::Wait` sleeps at most: input has no wake-up event, so it is polled.
const INPUT_POLL: Duration = Duration::from_millis(8);
/// How long the game gets to save and exit after the system asks it to close.
const CLOSE_GRACE: Duration = Duration::from_secs(15);

/// What the window and the event loop share.
pub(crate) struct Shared {
    pub(crate) window_open: AtomicBool,
    /// Set by a new window: the loop sends its first `Resized`.
    pub(crate) created: AtomicBool,
    pub(crate) redraw: AtomicBool,
    pub(crate) size: Mutex<(u32, u32)>,
    wake: Mutex<bool>,
    woken: Condvar,
}

impl Shared {
    pub(crate) fn wake(&self) {
        *self.wake.lock().unwrap() = true;
        self.woken.notify_one();
    }

    /// Sleeps until `deadline` or a wake-up; true if woken.
    fn sleep_until(&self, deadline: Instant) -> bool {
        let mut woken = self.wake.lock().unwrap();
        while !*woken {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            woken = self.woken.wait_timeout(woken, deadline - now).unwrap().0;
        }
        *woken = false;
        true
    }
}

pub struct EventLoop<T: 'static> {
    window_target: event_loop::ActiveEventLoop,
    user_events_sender: mpsc::Sender<T>,
    user_events_receiver: mpsc::Receiver<T>,
}

impl<T: 'static> EventLoop<T> {
    pub(crate) fn new(_: &PlatformSpecificEventLoopAttributes) -> Result<Self, EventLoopError> {
        let (user_events_sender, user_events_receiver) = mpsc::channel();
        unsafe {
            nx_sys::hidInitializeTouchScreen();
            nx_sys::hidInitializeKeyboard();
            nx_sys::hidInitializeMouse();
        }
        let shared = Arc::new(Shared {
            window_open: AtomicBool::new(false),
            created: AtomicBool::new(false),
            redraw: AtomicBool::new(false),
            size: Mutex::new(screen_size()),
            wake: Mutex::new(false),
            woken: Condvar::new(),
        });
        Ok(Self {
            window_target: event_loop::ActiveEventLoop {
                p: ActiveEventLoop {
                    control_flow: Cell::new(ControlFlow::default()),
                    exit: Cell::new(false),
                    shared,
                },
                _marker: PhantomData,
            },
            user_events_sender,
            user_events_receiver,
        })
    }

    pub fn run<F>(self, mut handler: F) -> Result<(), EventLoopError>
    where
        F: FnMut(event::Event<T>, &event_loop::ActiveEventLoop),
    {
        let target = &self.window_target;
        let shared = target.p.shared.clone();
        let window_id = RootWindowId(MAIN_WINDOW);
        let mut send = |event: WindowEvent, handler: &mut F| {
            handler(event::Event::WindowEvent { window_id, event }, target)
        };
        let mut input = Input::default();
        let mut focused = true;
        // The screen last seen (docked or handheld), for the log line when it changes.
        let mut screen: Option<(u32, u32)> = None;
        let mut closing: Option<Instant> = None;
        let mut start_cause = StartCause::Init;

        loop {
            // The system asks to close (HOME menu > Close, or power off): the game saves.
            if closing.is_none() && !unsafe { nx_sys::appletMainLoop() } {
                closing = Some(Instant::now());
                if shared.window_open.load(Ordering::Acquire) {
                    send(WindowEvent::CloseRequested, &mut handler);
                } else {
                    target.p.exit();
                }
            }

            handler(event::Event::NewEvents(start_cause), target);
            if start_cause == StartCause::Init {
                handler(event::Event::Resumed, target);
            }

            if shared.created.swap(false, Ordering::AcqRel) {
                let size = *shared.size.lock().unwrap();
                send(WindowEvent::Resized(size.into()), &mut handler);
                send(WindowEvent::Focused(true), &mut handler);
                shared.redraw.store(true, Ordering::Release);
            }

            if shared.window_open.load(Ordering::Acquire) {
                // Docking or undocking changes the screen (1080p on the TV, 720p in hand), not
                // the frame: switch-mesa configured its buffers at the window's size when the EGL
                // surface was made, so libnx's nwindowSetDimensions fails from then on, and a game
                // told the new size drew a 1080p picture into the 720p frame (only its lower left
                // showed, docked on the console, 09/12/2026). The system scales the frame to
                // either screen.
                let now = screen_size();
                if screen != Some(now) {
                    if screen.is_some() {
                        let frame = *shared.size.lock().unwrap();
                        eprintln!(
                            "winit: the screen is {}x{} now, the frame stays {}x{}",
                            now.0, now.1, frame.0, frame.1
                        );
                    }
                    screen = Some(now);
                }

                let in_focus = unsafe { nx_sys::appletGetFocusState() } == nx_sys::AppletFocusState_InFocus;
                if in_focus != focused {
                    focused = in_focus;
                    send(WindowEvent::Focused(focused), &mut handler);
                }

                let mut events = Vec::new();
                input.poll(now, &mut events);
                for event in events {
                    match event {
                        Polled::Window(event) => send(event, &mut handler),
                        Polled::Device(event) => handler(
                            event::Event::DeviceEvent {
                                device_id: event::DeviceId(DeviceId),
                                event,
                            },
                            target,
                        ),
                    }
                }
            }

            while let Ok(event) = self.user_events_receiver.try_recv() {
                handler(event::Event::UserEvent(event), target);
            }

            if shared.window_open.load(Ordering::Acquire) && shared.redraw.swap(false, Ordering::AcqRel) {
                send(WindowEvent::RedrawRequested, &mut handler);
            }

            handler(event::Event::AboutToWait, target);

            if target.p.exiting() {
                break;
            }
            if closing.is_some_and(|at| at.elapsed() > CLOSE_GRACE) {
                break;
            }

            let start = Instant::now();
            let (deadline, requested_resume) = match target.p.control_flow() {
                ControlFlow::Poll => {
                    start_cause = StartCause::Poll;
                    continue;
                },
                ControlFlow::Wait => (start + INPUT_POLL, None),
                ControlFlow::WaitUntil(at) => (at.min(start + INPUT_POLL), Some(at)),
            };
            let woken = shared.sleep_until(deadline);
            start_cause = match requested_resume {
                Some(at) if !woken && Instant::now() >= at => {
                    StartCause::ResumeTimeReached { start, requested_resume: at }
                },
                _ => StartCause::WaitCancelled { start, requested_resume },
            };
        }

        handler(event::Event::LoopExiting, target);
        Ok(())
    }

    pub fn window_target(&self) -> &event_loop::ActiveEventLoop {
        &self.window_target
    }

    pub fn create_proxy(&self) -> EventLoopProxy<T> {
        EventLoopProxy {
            user_events_sender: self.user_events_sender.clone(),
            shared: self.window_target.p.shared.clone(),
        }
    }
}

pub(crate) enum Polled {
    Window(WindowEvent),
    Device(DeviceEvent),
}

/// A key press or release of the USB HID usage id `usage`, on a US layout.
pub(crate) fn key_event(usage: u8, pressed: bool, shift: bool, caps: bool) -> WindowEvent {
    let physical_key = keymap::physical(usage);
    let (logical_key, text) = keymap::logical(usage, shift, caps);
    let (key_without_modifiers, _) = keymap::logical(usage, false, false);
    let location = match usage {
        224..=227 => KeyLocation::Left,
        228..=231 => KeyLocation::Right,
        83..=99 => KeyLocation::Numpad,
        _ => KeyLocation::Standard,
    };
    WindowEvent::KeyboardInput {
        device_id: event::DeviceId(DeviceId),
        event: KeyEvent {
            physical_key,
            logical_key,
            text: if pressed { text.clone() } else { None },
            location,
            state: if pressed { ElementState::Pressed } else { ElementState::Released },
            repeat: false,
            platform_specific: KeyEventExtra {
                key_without_modifiers,
                text_with_all_modifiers: if pressed { text } else { None },
            },
        },
        is_synthetic: false,
    }
}

/// Input state between frames, to turn libnx's polled states into events.
#[derive(Default)]
struct Input {
    touching: bool,
    keys: [u64; 4],
    modifiers: ModifiersState,
    mouse_buttons: u32,
    mouse_position: Option<(i32, i32)>,
}

impl Input {
    /// `size` is the window's: libnx reports touch and mouse positions in 1280x720.
    fn poll(&mut self, size: (u32, u32), out: &mut Vec<Polled>) {
        let device_id = event::DeviceId(DeviceId);
        let scale = |x: f64, y: f64| {
            PhysicalPosition::new(x * size.0 as f64 / 1280.0, y * size.1 as f64 / 720.0)
        };

        // The touch screen is the mouse: the first finger moves the cursor and holds the left
        // button, so the game's menus and inventory work by touch.
        let mut touch = nx_sys::HidTouchScreenState::default();
        let n = unsafe { nx_sys::hidGetTouchScreenStates(&mut touch, 1) };
        if n > 0 {
            let finger = (touch.count > 0).then(|| touch.touches[0]);
            match (finger, self.touching) {
                (Some(t), was) => {
                    let position = scale(t.x as f64, t.y as f64);
                    out.push(Polled::Window(WindowEvent::CursorMoved { device_id, position }));
                    if !was {
                        self.touching = true;
                        out.push(Polled::Window(WindowEvent::MouseInput {
                            device_id,
                            state: ElementState::Pressed,
                            button: MouseButton::Left,
                        }));
                    }
                },
                (None, true) => {
                    self.touching = false;
                    out.push(Polled::Window(WindowEvent::MouseInput {
                        device_id,
                        state: ElementState::Released,
                        button: MouseButton::Left,
                    }));
                },
                (None, false) => {},
            }
        }

        // A USB mouse.
        let mut mouse = nx_sys::HidMouseState::default();
        let n = unsafe { nx_sys::hidGetMouseStates(&mut mouse, 1) };
        if n > 0 && mouse.attributes & nx_sys::HidMouseAttribute_IsConnected != 0 {
            if mouse.delta_x != 0 || mouse.delta_y != 0 {
                out.push(Polled::Device(DeviceEvent::MouseMotion {
                    delta: (mouse.delta_x as f64, mouse.delta_y as f64),
                }));
            }
            if self.mouse_position != Some((mouse.x, mouse.y)) {
                self.mouse_position = Some((mouse.x, mouse.y));
                let position = scale(mouse.x as f64, mouse.y as f64);
                out.push(Polled::Window(WindowEvent::CursorMoved { device_id, position }));
            }
            if mouse.wheel_delta_x != 0 || mouse.wheel_delta_y != 0 {
                let notch = |d: i32| d.signum() as f32;
                out.push(Polled::Window(WindowEvent::MouseWheel {
                    device_id,
                    delta: MouseScrollDelta::LineDelta(notch(mouse.wheel_delta_x), notch(mouse.wheel_delta_y)),
                    phase: TouchPhase::Moved,
                }));
            }
            for (bit, button) in [
                (nx_sys::HidMouseButton_Left, MouseButton::Left),
                (nx_sys::HidMouseButton_Right, MouseButton::Right),
                (nx_sys::HidMouseButton_Middle, MouseButton::Middle),
                (nx_sys::HidMouseButton_Back, MouseButton::Back),
                (nx_sys::HidMouseButton_Forward, MouseButton::Forward),
            ] {
                let now = mouse.buttons & bit != 0;
                if now != (self.mouse_buttons & bit != 0) {
                    out.push(Polled::Window(WindowEvent::MouseInput {
                        device_id,
                        state: if now { ElementState::Pressed } else { ElementState::Released },
                        button,
                    }));
                }
            }
            self.mouse_buttons = mouse.buttons;
        }

        // A USB keyboard.
        let mut keyboard = nx_sys::HidKeyboardState::default();
        let n = unsafe { nx_sys::hidGetKeyboardStates(&mut keyboard, 1) };
        if n > 0 {
            let m = keyboard.modifiers;
            let mut modifiers = ModifiersState::empty();
            modifiers.set(ModifiersState::SHIFT, m & nx_sys::HidKeyboardModifier_Shift != 0);
            modifiers.set(ModifiersState::CONTROL, m & nx_sys::HidKeyboardModifier_Control != 0);
            modifiers.set(
                ModifiersState::ALT,
                m & (nx_sys::HidKeyboardModifier_LeftAlt | nx_sys::HidKeyboardModifier_RightAlt) != 0,
            );
            modifiers.set(ModifiersState::SUPER, m & nx_sys::HidKeyboardModifier_Gui != 0);
            if modifiers != self.modifiers {
                self.modifiers = modifiers;
                out.push(Polled::Window(WindowEvent::ModifiersChanged(Modifiers::from(modifiers))));
            }
            let shift = modifiers.shift_key();
            let caps = m & nx_sys::HidKeyboardModifier_CapsLock != 0;
            for usage in 0..=255u8 {
                let now = keyboard.is_down(usage);
                let was = self.keys[(usage / 64) as usize] & (1u64 << (usage % 64)) != 0;
                if now == was {
                    continue;
                }
                if matches!(keymap::physical(usage), PhysicalKey::Unidentified(_)) {
                    continue;
                }
                out.push(Polled::Window(key_event(usage, now, shift, caps)));
            }
            self.keys = keyboard.keys;
        }
    }
}

pub struct EventLoopProxy<T: 'static> {
    user_events_sender: mpsc::Sender<T>,
    shared: Arc<Shared>,
}

impl<T> EventLoopProxy<T> {
    pub fn send_event(&self, event: T) -> Result<(), event_loop::EventLoopClosed<T>> {
        self.user_events_sender
            .send(event)
            .map_err(|mpsc::SendError(x)| event_loop::EventLoopClosed(x))?;
        self.shared.wake();
        Ok(())
    }
}

impl<T> Clone for EventLoopProxy<T> {
    fn clone(&self) -> Self {
        Self { user_events_sender: self.user_events_sender.clone(), shared: self.shared.clone() }
    }
}

impl<T> Unpin for EventLoopProxy<T> {}

pub struct ActiveEventLoop {
    control_flow: Cell<ControlFlow>,
    exit: Cell<bool>,
    pub(super) shared: Arc<Shared>,
}

impl ActiveEventLoop {
    pub fn create_custom_cursor(&self, source: CustomCursorSource) -> RootCustomCursor {
        let _ = source.inner;
        RootCustomCursor { inner: super::PlatformCustomCursor }
    }

    pub fn primary_monitor(&self) -> Option<MonitorHandle> {
        Some(MonitorHandle)
    }

    pub fn available_monitors(&self) -> VecDeque<MonitorHandle> {
        VecDeque::from([MonitorHandle])
    }

    #[inline]
    pub fn listen_device_events(&self, _allowed: DeviceEvents) {}

    #[inline]
    pub fn system_theme(&self) -> Option<Theme> {
        Some(Theme::Dark)
    }

    #[cfg(feature = "rwh_05")]
    #[inline]
    pub fn raw_display_handle_rwh_05(&self) -> rwh_05::RawDisplayHandle {
        rwh_05::RawDisplayHandle::Android(rwh_05::AndroidDisplayHandle::empty())
    }

    #[cfg(feature = "rwh_06")]
    #[inline]
    pub fn raw_display_handle_rwh_06(
        &self,
    ) -> Result<rwh_06::RawDisplayHandle, rwh_06::HandleError> {
        Ok(rwh_06::RawDisplayHandle::Android(rwh_06::AndroidDisplayHandle::new()))
    }

    pub fn set_control_flow(&self, control_flow: ControlFlow) {
        self.control_flow.set(control_flow)
    }

    pub fn control_flow(&self) -> ControlFlow {
        self.control_flow.get()
    }

    pub(crate) fn exit(&self) {
        self.exit.set(true);
    }

    pub(crate) fn exiting(&self) -> bool {
        self.exit.get()
    }

    pub(crate) fn owned_display_handle(&self) -> OwnedDisplayHandle {
        OwnedDisplayHandle
    }
}

#[derive(Clone)]
pub(crate) struct OwnedDisplayHandle;

impl OwnedDisplayHandle {
    #[cfg(feature = "rwh_05")]
    #[inline]
    pub fn raw_display_handle_rwh_05(&self) -> rwh_05::RawDisplayHandle {
        rwh_05::AndroidDisplayHandle::empty().into()
    }

    #[cfg(feature = "rwh_06")]
    #[inline]
    pub fn raw_display_handle_rwh_06(
        &self,
    ) -> Result<rwh_06::RawDisplayHandle, rwh_06::HandleError> {
        Ok(rwh_06::AndroidDisplayHandle::new().into())
    }
}
