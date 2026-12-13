//! USB HID usage ids (libnx's `HidKeyboardKey`) to winit keys, with a US layout for text.

use smol_str::SmolStr;

use crate::keyboard::{Key, KeyCode, NamedKey, NativeKeyCode, PhysicalKey};

/// The physical key of a USB HID usage id.
pub(crate) fn physical(usage: u8) -> PhysicalKey {
    use KeyCode::*;
    let code = match usage {
        4..=29 => [
            KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN,
            KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
        ][usage as usize - 4],
        30..=39 => {
            [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0]
                [usage as usize - 30]
        },
        40 => Enter,
        41 => Escape,
        42 => Backspace,
        43 => Tab,
        44 => Space,
        45 => Minus,
        46 => Equal,
        47 => BracketLeft,
        48 => BracketRight,
        49 => Backslash,
        50 => IntlBackslash,
        51 => Semicolon,
        52 => Quote,
        53 => Backquote,
        54 => Comma,
        55 => Period,
        56 => Slash,
        57 => CapsLock,
        58..=69 => [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12][usage as usize - 58],
        70 => PrintScreen,
        71 => ScrollLock,
        72 => Pause,
        73 => Insert,
        74 => Home,
        75 => PageUp,
        76 => Delete,
        77 => End,
        78 => PageDown,
        79 => ArrowRight,
        80 => ArrowLeft,
        81 => ArrowDown,
        82 => ArrowUp,
        83 => NumLock,
        84 => NumpadDivide,
        85 => NumpadMultiply,
        86 => NumpadSubtract,
        87 => NumpadAdd,
        88 => NumpadEnter,
        89..=98 => [
            Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
            Numpad0,
        ][usage as usize - 89],
        99 => NumpadDecimal,
        100 => IntlBackslash,
        101 => ContextMenu,
        103 => NumpadEqual,
        104..=115 => [F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24]
            [usage as usize - 104],
        135 => IntlRo,
        137 => IntlYen,
        224 => ControlLeft,
        225 => ShiftLeft,
        226 => AltLeft,
        227 => SuperLeft,
        228 => ControlRight,
        229 => ShiftRight,
        230 => AltRight,
        231 => SuperRight,
        _ => return PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
    };
    PhysicalKey::Code(code)
}

/// The USB HID usage id of a key, for `PhysicalKeyExtScancode`.
pub(crate) fn usage_of(key: PhysicalKey) -> Option<u8> {
    (0..=255u8).find(|&u| physical(u) == key && key != PhysicalKey::Unidentified(NativeKeyCode::Unidentified))
}

/// The logical key and its text on a US layout.
pub(crate) fn logical(usage: u8, shift: bool, caps: bool) -> (Key, Option<SmolStr>) {
    let named = |n: NamedKey| (Key::Named(n), None);
    let text = |c: char| (Key::Character(SmolStr::new(c.to_string())), Some(SmolStr::new(c.to_string())));
    match usage {
        4..=29 => {
            let c = (b'a' + usage - 4) as char;
            text(if shift ^ caps { c.to_ascii_uppercase() } else { c })
        },
        30..=39 => {
            let plain = b"1234567890"[usage as usize - 30] as char;
            let shifted = b"!@#$%^&*()"[usage as usize - 30] as char;
            text(if shift { shifted } else { plain })
        },
        44 => (Key::Named(NamedKey::Space), Some(SmolStr::new(" "))),
        45..=56 if usage != 50 => {
            let i = usage as usize - 45;
            let plain = b"-=[]\\\\;'`,./"[i] as char;
            let shifted = b"_+{}||:\"~<>?"[i] as char;
            text(if shift { shifted } else { plain })
        },
        40 | 88 => named(NamedKey::Enter),
        41 => named(NamedKey::Escape),
        42 => named(NamedKey::Backspace),
        43 => named(NamedKey::Tab),
        57 => named(NamedKey::CapsLock),
        58..=69 => named(
            [
                NamedKey::F1,
                NamedKey::F2,
                NamedKey::F3,
                NamedKey::F4,
                NamedKey::F5,
                NamedKey::F6,
                NamedKey::F7,
                NamedKey::F8,
                NamedKey::F9,
                NamedKey::F10,
                NamedKey::F11,
                NamedKey::F12,
            ][usage as usize - 58],
        ),
        70 => named(NamedKey::PrintScreen),
        71 => named(NamedKey::ScrollLock),
        72 => named(NamedKey::Pause),
        73 => named(NamedKey::Insert),
        74 => named(NamedKey::Home),
        75 => named(NamedKey::PageUp),
        76 => named(NamedKey::Delete),
        77 => named(NamedKey::End),
        78 => named(NamedKey::PageDown),
        79 => named(NamedKey::ArrowRight),
        80 => named(NamedKey::ArrowLeft),
        81 => named(NamedKey::ArrowDown),
        82 => named(NamedKey::ArrowUp),
        83 => named(NamedKey::NumLock),
        84..=87 => text(b"/*-+"[usage as usize - 84] as char),
        89..=98 => text(b"1234567890"[usage as usize - 89] as char),
        99 => text('.'),
        101 => named(NamedKey::ContextMenu),
        224 | 228 => named(NamedKey::Control),
        225 | 229 => named(NamedKey::Shift),
        226 | 230 => named(NamedKey::Alt),
        227 | 231 => named(NamedKey::Super),
        _ => (Key::Unidentified(crate::keyboard::NativeKey::Unidentified), None),
    }
}
