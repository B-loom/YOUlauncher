//! The Joy-Con and Pro Controller as the game's controller, read through libnx's HID: horizon-client
//! plays it as it plays gilrs' pad on a PC (docs/controllers.md), so the menus have their cursor
//! and focus, the inventory its slots, the radial menu and the on-screen keyboard work, and the
//! glyphs are Nintendo's letters. winit's Switch platform no longer turns the controller into a
//! keyboard and mouse; the touch screen and a USB keyboard or mouse still play as those.

use std::sync::Mutex;

use horizon_client::gamepad::{Button, GlyphStyle, PadState, PlatformPad};
use nx_sys as nx;

use crate::log;

/// Player 1's controller and the Joy-Con on the console; read on the game's main thread.
static PAD: Mutex<Option<nx::PadState>> = Mutex::new(None);

/// Each libnx button and the one at its place on the pad (`Button` is by position: South is
/// Nintendo's B). The game reads a Nintendo pad by its letters (`nintendoLetters`): A confirms
/// and jumps, B goes back.
const BUTTONS: [(u64, Button); 14] = [
    (nx::HidNpadButton_A, Button::East),
    (nx::HidNpadButton_B, Button::South),
    (nx::HidNpadButton_X, Button::North),
    (nx::HidNpadButton_Y, Button::West),
    (nx::HidNpadButton_L, Button::LeftBumper),
    (nx::HidNpadButton_R, Button::RightBumper),
    (nx::HidNpadButton_Minus, Button::Select),
    (nx::HidNpadButton_Plus, Button::Start),
    (nx::HidNpadButton_StickL, Button::LeftStick),
    (nx::HidNpadButton_StickR, Button::RightStick),
    (nx::HidNpadButton_Up, Button::DPadUp),
    (nx::HidNpadButton_Down, Button::DPadDown),
    (nx::HidNpadButton_Left, Button::DPadLeft),
    (nx::HidNpadButton_Right, Button::DPadRight),
];

/// Gives the game the controller, before it starts.
pub fn install() {
    unsafe { nx::padConfigureInput(1, nx::HidNpadStyleSet_NpadStandard) };
    let pad = PlatformPad { read, name: "Nintendo Switch", style: GlyphStyle::Nintendo };
    if !horizon_client::gamepad::set_platform_pad(pad) {
        log!("pad: the game already has a controller");
    }
}

fn read() -> Option<PadState> {
    let mut pad = PAD.lock().unwrap_or_else(|e| e.into_inner());
    let pad = pad.get_or_insert_with(nx::PadState::new_default);
    pad.update();
    if !pad.is_connected() {
        return None;
    }
    let held = pad.buttons();
    let mut state = PadState::default();
    for (bit, button) in BUTTONS {
        state.set(button, held & bit != 0);
    }
    // ZL and ZR are buttons: a trigger all the way or not at all.
    let pulled = |bit: u64| if held & bit != 0 { 1.0 } else { 0.0 };
    state.triggers = [pulled(nx::HidNpadButton_ZL), pulled(nx::HidNpadButton_ZR)];
    // Right and up positive, as gilrs gives them.
    let stick = |i: usize| {
        let s = pad.stick(i);
        let axis = |v: i32| (v as f32 / nx::JOYSTICK_MAX as f32).clamp(-1.0, 1.0);
        [axis(s.x), axis(s.y)]
    };
    state.left = stick(0);
    state.right = stick(1);
    Some(state)
}
