//! YOUlauncher (Android): the on-screen controls while a world is played, as the keyboard and
//! mouse a phone lacks. Outside play (menus, the inventory, chat) a finger is the mouse
//! (`horizon_client::android::touch_as_mouse`); while playing:
//!
//! - the left of the screen is a stick: where the finger lands is its centre, W A S D follow it,
//!   and pushed to its edge forward it sprints (Ctrl);
//! - a finger elsewhere turns the view as the mouse does; a short tap uses (right button), a
//!   finger held still breaks or attacks (left button) until it lifts;
//! - buttons: jump (Space), sneak (Shift, touched twice in a row it stays), break (left button
//!   held), place (right button held), the player list (Tab), the inventory (E), drop (Q), chat
//!   (T) and pause (Escape); a touch on the hotbar picks its slot;
//! - the pencil at the top left opens the editor: buttons move by dragging them, and any can be
//!   given another text, another key or size, removed, or new ones added. They are kept in
//!   `youlauncher-touch.json` beside `options.txt`.
//!
//! A screen over the world (the inventory, a chest...) gets a ✕ at the top right that closes it,
//! as Escape does.
//!
//! Every press goes through the player's key mappings (`mapped_key_event`), as a keyboard's.
#![cfg(target_os = "android")]

use super::*;
use horizon_client::held::Source;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use winit::event::{ElementState, Ime, MouseButton, Touch, TouchPhase, WindowEvent};
use winit::keyboard::{Key, NamedKey};

/// A finger held this long without moving breaks or attacks.
const HOLD: Duration = Duration::from_millis(320);
/// A finger that moved less than this (GUI pixels) is still a tap or a hold.
const STILL: f32 = 6.0;
/// The view turns this much per screen pixel the finger moves (the mouse's pixels).
const LOOK_SPEED: f64 = 1.1;
/// The touchpad's cursor moves this much per screen pixel the finger moves.
const POINTER_SPEED: f32 = 1.2;
/// The longest text a button takes.
const LABEL_MAX: usize = 16;

/// The editor's and the buttons' words, in the game's language (fr, en, es, de, it, pt).
const TEXTS: &[[&str; 6]] = &[
    ["Casser", "Break", "Romper", "Abbauen", "Rompi", "Partir"],
    ["Poser", "Place", "Colocar", "Setzen", "Piazza", "Pôr"],
    ["+ Ajouter", "+ Add", "+ Añadir", "+ Neu", "+ Aggiungi", "+ Adicionar"],
    ["Texte", "Text", "Texto", "Text", "Testo", "Texto"],
    ["Touche", "Key", "Tecla", "Taste", "Tasto", "Tecla"],
    ["Supprimer", "Delete", "Borrar", "Löschen", "Elimina", "Apagar"],
    ["Défaut", "Reset", "Restablecer", "Standard", "Ripristina", "Repor"],
    ["OK", "Done", "Listo", "Fertig", "Fatto", "Pronto"],
    [
        "Touche un bouton pour le choisir, glisse-le pour le déplacer",
        "Tap a button to pick it, drag it to move it",
        "Toca un botón para elegirlo, arrástralo para moverlo",
        "Tippe einen Knopf an zum Wählen, zieh ihn zum Verschieben",
        "Tocca un pulsante per sceglierlo, trascinalo per spostarlo",
        "Toca num botão para o escolher, arrasta-o para o mover",
    ],
    ["Texte du bouton : ", "Button text: ", "Texto del botón: ", "Knopftext: ", "Testo del pulsante: ", "Texto do botão: "],
    ["Choisis la touche du bouton", "Pick the button's key", "Elige la tecla del botón", "Wähle die Taste des Knopfs", "Scegli il tasto del pulsante", "Escolhe a tecla do botão"],
    ["Espace", "Space", "Espacio", "Leer", "Spazio", "Espaço"],
    ["Clic G", "L click", "Clic izq", "L-Klick", "Clic sx", "Clique E"],
    ["Clic D", "R click", "Clic der", "R-Klick", "Clic dx", "Clique D"],
    ["Molette", "Middle", "Rueda", "Mitte", "Rotella", "Roda"],
    ["Souris", "Mouse", "Ratón", "Maus", "Mouse", "Rato"],
];
const T_MOUSE: usize = 15;
const T_BREAK: usize = 0;
const T_PLACE: usize = 1;
const T_ADD: usize = 2;
const T_TEXT: usize = 3;
const T_KEY: usize = 4;
const T_DELETE: usize = 5;
const T_RESET: usize = 6;
const T_DONE: usize = 7;
const T_HINT: usize = 8;
const T_TYPING: usize = 9;
const T_PICK: usize = 10;
const T_SPACE: usize = 11;
const T_LEFT: usize = 12;
const T_RIGHT: usize = 13;
const T_MIDDLE: usize = 14;

fn t(text: usize) -> &'static str {
    let column = match horizon_client::lang::code().split('_').next() {
        Some("fr") => 0,
        Some("es") => 2,
        Some("de") => 3,
        Some("it") => 4,
        Some("pt") => 5,
        _ => 1,
    };
    TEXTS[text][column]
}

/// The keys the editor offers, by their mapping names (`keybinds::key_code`, `mouse_button`).
const PICKABLE: &[&str] = &[
    "key.keyboard.a", "key.keyboard.b", "key.keyboard.c", "key.keyboard.d", "key.keyboard.e",
    "key.keyboard.f", "key.keyboard.g", "key.keyboard.h", "key.keyboard.i", "key.keyboard.j",
    "key.keyboard.k", "key.keyboard.l", "key.keyboard.m", "key.keyboard.n", "key.keyboard.o",
    "key.keyboard.p", "key.keyboard.q", "key.keyboard.r", "key.keyboard.s", "key.keyboard.t",
    "key.keyboard.u", "key.keyboard.v", "key.keyboard.w", "key.keyboard.x", "key.keyboard.y",
    "key.keyboard.z", "key.keyboard.0", "key.keyboard.1", "key.keyboard.2", "key.keyboard.3",
    "key.keyboard.4", "key.keyboard.5", "key.keyboard.6", "key.keyboard.7", "key.keyboard.8",
    "key.keyboard.9", "key.keyboard.space", "key.keyboard.left.shift", "key.keyboard.left.control",
    "key.keyboard.left.alt", "key.keyboard.tab", "key.keyboard.escape", "key.keyboard.enter",
    "key.keyboard.slash", "key.keyboard.f1", "key.keyboard.f2", "key.keyboard.f3", "key.keyboard.f5",
    "key.mouse.left", "key.mouse.right", "key.mouse.middle",
];

/// A button: what it presses, where it is and how it reads.
#[derive(Clone, Serialize, Deserialize, Debug)]
struct Pad {
    /// A built-in button's role ("jump", "sneak", "break"...), empty for the player's own.
    #[serde(default)]
    id: String,
    /// The text the player gave it; empty: the role's own picture or word.
    #[serde(default)]
    label: String,
    /// The key or mouse button it presses, by its mapping name ("key.keyboard.space").
    bind: String,
    /// Its centre, as a fraction of the screen's width and height.
    x: f32,
    y: f32,
    /// Its height in GUI pixels (its width grows with its text).
    size: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bind {
    Key(KeyCode),
    Mouse(MouseButton),
}

fn bind_of(name: &str) -> Option<Bind> {
    horizon_client::keybinds::key_code(name)
        .map(Bind::Key)
        .or_else(|| horizon_client::keybinds::mouse_button(name).map(Bind::Mouse))
}

/// A short name for a key or mouse button, for its button and the key grid.
fn bind_text(name: &str) -> String {
    match name {
        "key.mouse.left" => t(T_LEFT).to_owned(),
        "key.mouse.right" => t(T_RIGHT).to_owned(),
        "key.mouse.middle" => t(T_MIDDLE).to_owned(),
        "key.keyboard.space" => t(T_SPACE).to_owned(),
        "key.keyboard.left.shift" => "Maj".to_owned(),
        "key.keyboard.left.control" => "Ctrl".to_owned(),
        "key.keyboard.left.alt" => "Alt".to_owned(),
        "key.keyboard.escape" => "Échap".to_owned(),
        "key.keyboard.enter" => "Entrée".to_owned(),
        "key.keyboard.slash" => "/".to_owned(),
        other => {
            let tail = other.rsplit('.').next().unwrap_or(other);
            let mut chars = tail.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        }
    }
}

/// The text a button shows (none for the ones drawn as a picture).
fn pad_text(pad: &Pad) -> String {
    if !pad.label.is_empty() {
        return pad.label.clone();
    }
    match pad.id.as_str() {
        "jump" | "sneak" | "pause" => String::new(),
        "break" => t(T_BREAK).to_owned(),
        "place" => t(T_PLACE).to_owned(),
        "inventory" => "...".to_owned(),
        "mouse" => t(T_MOUSE).to_owned(),
        _ => bind_text(&pad.bind),
    }
}

/// What the screen looks like for the controls: the HUD's size in GUI pixels and its scale
/// (screen pixels per GUI pixel), from the last frame drawn.
#[derive(Clone, Copy)]
struct View {
    width: f32,
    height: f32,
    scale: f32,
}

/// The buttons as they come: the old fixed layout, with break, place and the player list.
fn defaults(view: View) -> Vec<Pad> {
    let (w, h) = (view.width.max(1.0), view.height.max(1.0));
    let pad = |id: &str, bind: &str, cx: f32, cy: f32, size: f32| Pad {
        id: id.to_owned(),
        label: String::new(),
        bind: bind.to_owned(),
        x: cx / w,
        y: cy / h,
        size,
    };
    vec![
        pad("jump", "key.keyboard.space", w - 32.0, h - 40.0, 40.0),
        pad("sneak", "key.keyboard.left.shift", w - 80.0, h - 24.0, 32.0),
        pad("break", "key.mouse.left", w - 36.0, h - 92.0, 28.0),
        pad("place", "key.mouse.right", w - 92.0, h - 68.0, 28.0),
        pad("inventory", "key.keyboard.e", w / 2.0 + 91.0 + 15.0, h - 11.0, 22.0),
        pad("drop", "key.keyboard.q", w / 2.0 - 91.0 - 15.0, h - 11.0, 22.0),
        pad("pause", "key.keyboard.escape", w - 17.0, 17.0, 22.0),
        pad("chat", "key.keyboard.t", w - 43.0, 17.0, 22.0),
        pad("tab", "key.keyboard.tab", w - 73.0, 17.0, 22.0),
        // The mouse: on, a finger over a screen moves a cursor as a touchpad does.
        pad("mouse", "", w - 112.0, 17.0, 22.0),
    ]
}

/// The built-in buttons a file from an older build lacks, added where they come.
fn add_missing(pads: &mut Vec<Pad>, view: View) {
    for pad in defaults(view) {
        if pad.id == "mouse" && !pads.iter().any(|p| p.id == pad.id) {
            pads.push(pad);
        }
    }
}

/// The mouse button is on: over a screen a finger is a touchpad.
static MOUSE_MODE: AtomicBool = AtomicBool::new(false);

enum Finger {
    /// The stick: where the finger landed and where it is (GUI pixels).
    Stick { origin: [f32; 2], at: [f32; 2] },
    /// Turning the view: the finger's last place (screen pixels), how far it went (GUI pixels),
    /// since when, and whether it holds the attack.
    Look { last: [f32; 2], travelled: f32, since: Instant, attacking: bool },
    /// A button held: which one and what it presses.
    Pad { index: usize, bind: Bind, sneak: bool },
    /// A hotbar slot's key held.
    Slot(KeyCode),
    /// The editor dragging a button: which one, and where the finger holds it from its centre.
    Drag { index: usize, grab: [f32; 2] },
    /// A finger the editor or the ✕ took, that does nothing more.
    Spent,
    /// The ✕ over a screen: closes it when lifted over it.
    Close,
    /// The mouse button on, over a screen: a finger moving the cursor (screen pixels), how far
    /// it went (GUI pixels), since when, whether it holds the left button (a drag), and whether
    /// another finger was down (a right click).
    Pointer { last: [f32; 2], travelled: f32, since: Instant, dragging: bool, right: bool },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Add,
    Text,
    Key,
    Smaller,
    Bigger,
    Delete,
    Reset,
    Done,
}

#[derive(Default, Clone)]
struct Editor {
    selected: Option<usize>,
    /// The phone's keyboard writes the selected button's text.
    typing: bool,
    /// The text the keyboard is still composing.
    preedit: String,
    /// The key grid is open for the selected button.
    picking: bool,
}

#[derive(Default)]
struct TouchState {
    fingers: HashMap<u64, Finger>,
    view: Option<View>,
    /// The buttons, once read from their file (or made).
    pads: Option<Vec<Pad>>,
    file: Option<PathBuf>,
    /// Where the last frame drew each button, the editor's tools and the key grid.
    rects: Vec<[f32; 4]>,
    tools: Vec<(Tool, [f32; 4])>,
    grid: Vec<(&'static str, [f32; 4])>,
    edit: Option<Editor>,
    /// The keys the stick holds now.
    stick_keys: Vec<KeyCode>,
    /// Sneaking stays on (Sneak touched twice in a row), with the key it holds.
    sneak_locked: Option<Bind>,
    last_sneak: Option<Instant>,
    /// The touchpad's cursor (screen pixels), while the mouse button is on.
    cursor: Option<[f32; 2]>,
    /// Where the mouse button was last drawn (GUI pixels).
    mouse_rect: Option<[f32; 4]>,
    /// The controls hold something: released all at once when play stops.
    active: bool,
}

static TOUCH: Mutex<Option<TouchState>> = Mutex::new(None);
/// The editor asked for the keyboard again (ime.rs shows it once more after Back hid it).
static RESHOW: AtomicBool = AtomicBool::new(false);

/// What the controls do to the game, applied once the state's lock is let go.
enum Act {
    Key(KeyCode, bool),
    Mouse(MouseButton, bool),
    Look(f64, f64),
    /// Escape for the screen over the world.
    Close,
}

fn with_state<R>(f: impl FnOnce(&mut TouchState) -> R) -> R {
    let mut slot = TOUCH.lock().unwrap_or_else(|e| e.into_inner());
    f(slot.get_or_insert_with(TouchState::default))
}

/// The editor is writing a button's text: the phone's keyboard stays up (ime.rs).
pub(super) fn typing() -> bool {
    TOUCH
        .lock()
        .ok()
        .and_then(|s| s.as_ref().and_then(|s| s.edit.as_ref().map(|e| e.typing)))
        .unwrap_or(false)
}

/// Whether the editor asked for the keyboard again since the last frame.
pub(super) fn take_reshow() -> bool {
    RESHOW.swap(false, Ordering::Relaxed)
}

/// The pencil that opens the editor, top left.
const EDIT_BUTTON: [f32; 4] = [6.0, 6.0, 22.0, 22.0];

/// The ✕ that closes a screen over the world, top right.
fn close_rect(view: View) -> [f32; 4] {
    [view.width - 26.0, 4.0, 22.0, 22.0]
}

fn hotbar(view: View) -> [f32; 4] {
    [view.width / 2.0 - 91.0, view.height - 22.0, 182.0, 22.0]
}

fn inside([x, y, w, h]: [f32; 4], [px, py]: [f32; 2]) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// The stick's radius and its place while no finger holds it.
const STICK_RADIUS: f32 = 32.0;

/// The keys a stick pushed by `[dx, dy]` (GUI pixels, `radius` at its edge) holds.
fn stick_keys([dx, dy]: [f32; 2], radius: f32) -> Vec<KeyCode> {
    let (x, y) = (dx / radius, dy / radius);
    let mut keys = Vec::new();
    if y < -0.35 {
        keys.push(KeyCode::KeyW);
    }
    if y > 0.35 {
        keys.push(KeyCode::KeyS);
    }
    if x < -0.35 {
        keys.push(KeyCode::KeyA);
    }
    if x > 0.35 {
        keys.push(KeyCode::KeyD);
    }
    // Pushed to the edge, forward: sprint.
    if y < -0.85 {
        keys.push(KeyCode::ControlLeft);
    }
    keys
}

fn press(bind: Bind, acts: &mut Vec<Act>) {
    acts.push(match bind {
        Bind::Key(key) => Act::Key(key, true),
        Bind::Mouse(button) => Act::Mouse(button, true),
    });
}

fn release(bind: Bind, acts: &mut Vec<Act>) {
    acts.push(match bind {
        Bind::Key(key) => Act::Key(key, false),
        Bind::Mouse(button) => Act::Mouse(button, false),
    });
}

impl TouchState {
    fn pads(&self) -> &[Pad] {
        self.pads.as_deref().unwrap_or(&[])
    }

    /// The buttons to their file.
    fn save(&self) {
        let (Some(file), Some(pads)) = (&self.file, &self.pads) else { return };
        match serde_json::to_string_pretty(pads) {
            Ok(json) => {
                if let Err(e) = std::fs::write(file, json) {
                    log::warn!("YOUlauncher: touch controls not saved in {}: {e}", file.display());
                }
            }
            Err(e) => log::warn!("YOUlauncher: touch controls not saved: {e}"),
        }
    }

    /// The buttons from their file, else as they come.
    fn load(&mut self, file: PathBuf, view: View) {
        let pads = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Vec<Pad>>(&text).ok())
            .unwrap_or_else(|| defaults(view));
        let mut pads = pads;
        // Builds 6 and 7 had an Accroupir button: the down arrow (Sneak) already does it,
        // held or touched twice.
        pads.retain(|p| p.id != "crouch");
        add_missing(&mut pads, view);
        self.pads = Some(pads);
        self.file = Some(file);
    }

    /// The button under `gui`, the last drawn on top.
    fn pad_at(&self, gui: [f32; 2]) -> Option<usize> {
        self.rects.iter().rposition(|r| inside(*r, gui))
    }

    /// A finger on the screen while a world is played: what the game must do.
    fn touch(&mut self, touch: &Touch, acts: &mut Vec<Act>) {
        let Some(view) = self.view else { return };
        let at = [touch.location.x as f32, touch.location.y as f32];
        let gui = [at[0] / view.scale, at[1] / view.scale];
        match touch.phase {
            TouchPhase::Started => {
                // Android gives a finger's id again to the next finger: one still here lost
                // its lifting (the stick left stuck), so it ends now.
                if self.fingers.contains_key(&touch.id) {
                    self.end(touch.id, false, acts);
                }
                let finger = if self.edit.is_some() {
                    self.edit_start(gui, view)
                } else if inside(EDIT_BUTTON, gui) {
                    self.release_all(acts);
                    self.edit = Some(Editor::default());
                    Finger::Spent
                } else if let Some(index) = self.pad_at(gui) {
                    let pad = &self.pads()[index];
                    let sneak = pad.id == "sneak";
                    if pad.id == "mouse" {
                        MOUSE_MODE.fetch_xor(true, Ordering::Relaxed);
                        self.fingers.insert(touch.id, Finger::Spent);
                        return;
                    }
                    match bind_of(&pad.bind) {
                        Some(bind) => {
                            self.press_pad(bind, sneak, acts);
                            Finger::Pad { index, bind, sneak }
                        }
                        None => Finger::Spent,
                    }
                } else if inside(hotbar(view), gui) {
                    let slot = ((gui[0] - hotbar(view)[0]) / 20.0).floor().clamp(0.0, 8.0) as usize;
                    let key = [
                        KeyCode::Digit1,
                        KeyCode::Digit2,
                        KeyCode::Digit3,
                        KeyCode::Digit4,
                        KeyCode::Digit5,
                        KeyCode::Digit6,
                        KeyCode::Digit7,
                        KeyCode::Digit8,
                        KeyCode::Digit9,
                    ][slot];
                    acts.push(Act::Key(key, true));
                    Finger::Slot(key)
                } else if gui[0] < view.width * 0.4
                    && gui[1] > view.height * 0.3
                    && !self.fingers.values().any(|f| matches!(f, Finger::Stick { .. }))
                {
                    Finger::Stick { origin: gui, at: gui }
                } else {
                    Finger::Look { last: at, travelled: 0.0, since: Instant::now(), attacking: false }
                };
                self.fingers.insert(touch.id, finger);
                self.active = true;
            }
            TouchPhase::Moved => {
                let mut stick = None;
                match self.fingers.get_mut(&touch.id) {
                    Some(Finger::Stick { origin, at: stick_at }) => {
                        *stick_at = gui;
                        stick = Some(stick_keys([gui[0] - origin[0], gui[1] - origin[1]], STICK_RADIUS));
                    }
                    Some(Finger::Look { last, travelled, .. }) => {
                        let (dx, dy) = (at[0] - last[0], at[1] - last[1]);
                        *last = at;
                        *travelled += (dx * dx + dy * dy).sqrt() / view.scale;
                        if dx != 0.0 || dy != 0.0 {
                            acts.push(Act::Look(dx as f64 * LOOK_SPEED, dy as f64 * LOOK_SPEED));
                        }
                    }
                    Some(Finger::Drag { index, grab }) => {
                        let (index, grab) = (*index, *grab);
                        if let Some(pad) = self.pads.as_mut().and_then(|p| p.get_mut(index)) {
                            pad.x = ((gui[0] - grab[0]) / view.width).clamp(0.0, 1.0);
                            pad.y = ((gui[1] - grab[1]) / view.height).clamp(0.0, 1.0);
                        }
                    }
                    _ => {}
                }
                if let Some(keys) = stick {
                    self.set_stick(keys, acts);
                }
            }
            TouchPhase::Ended => self.end(touch.id, true, acts),
            TouchPhase::Cancelled => self.end(touch.id, false, acts),
        }
    }

    /// A finger lifts (`lifted`) or is taken away.
    fn end(&mut self, id: u64, lifted: bool, acts: &mut Vec<Act>) {
        match self.fingers.remove(&id) {
            Some(Finger::Stick { .. }) => self.set_stick(Vec::new(), acts),
            Some(Finger::Look { travelled, since, attacking, .. }) => {
                if attacking {
                    acts.push(Act::Mouse(MouseButton::Left, false));
                } else if lifted && travelled < STILL && since.elapsed() < HOLD {
                    // A tap: use what is aimed at (place a block, open a door, eat).
                    acts.push(Act::Mouse(MouseButton::Right, true));
                    acts.push(Act::Mouse(MouseButton::Right, false));
                }
            }
            Some(Finger::Pad { bind, sneak, .. }) => {
                if !(sneak && self.sneak_locked.is_some()) {
                    release(bind, acts);
                }
            }
            Some(Finger::Slot(key)) => acts.push(Act::Key(key, false)),
            Some(Finger::Drag { .. }) => self.save(),
            Some(Finger::Close) => {
                if lifted {
                    acts.push(Act::Close);
                }
            }
            // The touchpad's fingers end in `pointer`.
            Some(Finger::Pointer { .. }) | Some(Finger::Spent) | None => {}
        }
    }

    /// A finger over a screen while the mouse button is on: the cursor's moves and clicks, as
    /// window events for the game (true if the finger is the touchpad's).
    fn pointer(&mut self, touch: &Touch, size: [f32; 2], events: &mut Vec<WindowEvent>) -> bool {
        let Some(view) = self.view else { return false };
        let at = [touch.location.x as f32, touch.location.y as f32];
        let cursor = *self.cursor.get_or_insert([size[0] / 2.0, size[1] / 2.0]);
        let moved = |pos: [f32; 2]| WindowEvent::CursorMoved {
            device_id: touch.device_id,
            position: winit::dpi::PhysicalPosition::new(pos[0] as f64, pos[1] as f64),
        };
        let button = |state, button| WindowEvent::MouseInput { device_id: touch.device_id, state, button };
        match touch.phase {
            TouchPhase::Started => {
                // A second finger down: the first one's tap is a right click.
                let mut right = false;
                for finger in self.fingers.values_mut() {
                    if let Finger::Pointer { right: r, .. } = finger {
                        *r = true;
                        right = true;
                    }
                }
                if right {
                    self.fingers.insert(touch.id, Finger::Spent);
                } else {
                    self.fingers.insert(
                        touch.id,
                        Finger::Pointer { last: at, travelled: 0.0, since: Instant::now(), dragging: false, right: false },
                    );
                    events.push(moved(cursor));
                }
                true
            }
            TouchPhase::Moved => {
                let Some(Finger::Pointer { last, travelled, since, dragging, right }) = self.fingers.get_mut(&touch.id)
                else {
                    return self.fingers.contains_key(&touch.id);
                };
                let (dx, dy) = (at[0] - last[0], at[1] - last[1]);
                *last = at;
                let was_still = *travelled < STILL;
                *travelled += (dx * dx + dy * dy).sqrt() / view.scale;
                // Held still for a moment, then moved: a drag with the left button down. A finger
                // that moves at once only moves the cursor, however slowly.
                if !*dragging && !*right && was_still && *travelled >= STILL && since.elapsed() >= HOLD {
                    *dragging = true;
                    events.push(button(ElementState::Pressed, MouseButton::Left));
                }
                let next = [
                    (cursor[0] + dx * POINTER_SPEED).clamp(0.0, size[0] - 1.0),
                    (cursor[1] + dy * POINTER_SPEED).clamp(0.0, size[1] - 1.0),
                ];
                self.cursor = Some(next);
                events.push(moved(next));
                true
            }
            TouchPhase::Ended | TouchPhase::Cancelled => match self.fingers.remove(&touch.id) {
                Some(Finger::Pointer { travelled, since, dragging, right, .. }) => {
                    if dragging {
                        events.push(button(ElementState::Released, MouseButton::Left));
                    } else if touch.phase == TouchPhase::Ended && travelled < STILL && since.elapsed() < HOLD * 2 {
                        let which = if right { MouseButton::Right } else { MouseButton::Left };
                        events.push(moved(cursor));
                        events.push(button(ElementState::Pressed, which));
                        events.push(button(ElementState::Released, which));
                    }
                    true
                }
                Some(_) => true,
                None => false,
            },
        }
    }

    fn press_pad(&mut self, bind: Bind, sneak: bool, acts: &mut Vec<Act>) {
        if sneak {
            // Touched twice within half a second: sneaking stays on until touched again.
            let double = self.last_sneak.is_some_and(|at| at.elapsed() < Duration::from_millis(450));
            self.last_sneak = Some(Instant::now());
            if let Some(held) = self.sneak_locked.take() {
                release(held, acts);
                return;
            }
            if double {
                self.sneak_locked = Some(bind);
            }
        }
        press(bind, acts);
    }

    fn set_stick(&mut self, keys: Vec<KeyCode>, acts: &mut Vec<Act>) {
        for key in &self.stick_keys {
            if !keys.contains(key) {
                acts.push(Act::Key(*key, false));
            }
        }
        for key in &keys {
            if !self.stick_keys.contains(key) {
                acts.push(Act::Key(*key, true));
            }
        }
        self.stick_keys = keys;
    }

    /// A still finger past `HOLD` starts breaking.
    fn tick(&mut self, acts: &mut Vec<Act>) {
        for finger in self.fingers.values_mut() {
            if let Finger::Look { travelled, since, attacking, .. } = finger {
                if !*attacking && *travelled < STILL && since.elapsed() >= HOLD {
                    *attacking = true;
                    acts.push(Act::Mouse(MouseButton::Left, true));
                }
            }
        }
    }

    /// Play stopped (a screen opened, the world closed) or the editor opened: everything the
    /// controls hold goes.
    fn release_all(&mut self, acts: &mut Vec<Act>) {
        for (_, finger) in self.fingers.drain() {
            match finger {
                Finger::Look { attacking: true, .. } => acts.push(Act::Mouse(MouseButton::Left, false)),
                Finger::Pad { bind, .. } => release(bind, acts),
                Finger::Slot(key) => acts.push(Act::Key(key, false)),
                _ => {}
            }
        }
        for key in self.stick_keys.drain(..) {
            acts.push(Act::Key(key, false));
        }
        if let Some(held) = self.sneak_locked.take() {
            release(held, acts);
        }
        self.active = false;
    }

    /// A finger down while the editor is open.
    fn edit_start(&mut self, gui: [f32; 2], view: View) -> Finger {
        let picking = self.edit.as_ref().is_some_and(|e| e.picking);
        if picking {
            let hit = self.grid.iter().find(|(_, r)| inside(*r, gui)).map(|(name, _)| *name);
            let selected = self.edit.as_ref().and_then(|e| e.selected);
            if let (Some(name), Some(i)) = (hit, selected)
                && let Some(pad) = self.pads.as_mut().and_then(|p| p.get_mut(i))
            {
                pad.bind = name.to_owned();
                self.save();
            }
            if let Some(edit) = &mut self.edit {
                edit.picking = false;
            }
            return Finger::Spent;
        }
        if let Some(tool) = self.tools.iter().find(|(_, r)| inside(*r, gui)).map(|(t, _)| *t) {
            self.use_tool(tool, view);
            return Finger::Spent;
        }
        if inside(EDIT_BUTTON, gui) {
            self.use_tool(Tool::Done, view);
            return Finger::Spent;
        }
        if let Some(index) = self.pad_at(gui) {
            let pad = &self.pads()[index];
            let centre = [pad.x * view.width, pad.y * view.height];
            if let Some(edit) = &mut self.edit {
                if edit.selected != Some(index) {
                    edit.typing = false;
                    edit.preedit.clear();
                }
                edit.selected = Some(index);
            }
            return Finger::Drag { index, grab: [gui[0] - centre[0], gui[1] - centre[1]] };
        }
        if let Some(edit) = &mut self.edit {
            edit.selected = None;
            edit.typing = false;
            edit.preedit.clear();
        }
        Finger::Spent
    }

    fn use_tool(&mut self, tool: Tool, view: View) {
        let selected = self.edit.as_ref().and_then(|e| e.selected);
        match tool {
            Tool::Add => {
                let pads = self.pads.get_or_insert_with(Vec::new);
                pads.push(Pad {
                    id: String::new(),
                    label: String::new(),
                    bind: "key.keyboard.r".to_owned(),
                    x: 0.5,
                    y: 0.45,
                    size: 24.0,
                });
                let index = pads.len() - 1;
                if let Some(edit) = &mut self.edit {
                    edit.selected = Some(index);
                    edit.typing = false;
                    edit.picking = true;
                }
            }
            Tool::Text => {
                if selected.is_some()
                    && let Some(edit) = &mut self.edit
                {
                    edit.typing = !edit.typing;
                    edit.preedit.clear();
                    edit.picking = false;
                    RESHOW.store(edit.typing, Ordering::Relaxed);
                }
            }
            Tool::Key => {
                if selected.is_some()
                    && let Some(edit) = &mut self.edit
                {
                    edit.picking = true;
                    edit.typing = false;
                }
            }
            Tool::Smaller | Tool::Bigger => {
                if let Some(pad) = selected.and_then(|i| self.pads.as_mut()?.get_mut(i)) {
                    let step = if tool == Tool::Bigger { 4.0 } else { -4.0 };
                    pad.size = (pad.size + step).clamp(14.0, 64.0);
                }
            }
            Tool::Delete => {
                if let Some(i) = selected
                    && let Some(pads) = self.pads.as_mut()
                    && i < pads.len()
                {
                    pads.remove(i);
                    if let Some(edit) = &mut self.edit {
                        *edit = Editor::default();
                    }
                }
            }
            Tool::Reset => {
                self.pads = Some(defaults(view));
                if let Some(edit) = &mut self.edit {
                    *edit = Editor::default();
                }
            }
            Tool::Done => {
                self.edit = None;
            }
        }
        self.save();
    }
}

/// A snapshot of the controls for one frame's drawing, taken under the lock.
struct Frame {
    /// Played on a server: the Tab button shows.
    multi: bool,
    pads: Vec<Pad>,
    held: Vec<usize>,
    sneak_locked: bool,
    stick: Option<([f32; 2], [f32; 2])>,
    edit: Option<Editor>,
}

impl Game<'_> {
    /// The controls show and take the fingers: a world is played, nothing over it.
    fn touch_controls_on(&self) -> bool {
        self.title.is_none()
            && self.screen == Screen::Playing
            && self.player.is_some()
            && !self.screen_over_playing()
            && self.sleeping.is_none()
    }

    /// A screen over the world that a ✕ closes (the inventory, a chest, a furnace...), and the
    /// credits, from the title screen too: they have no button and close with Escape only.
    fn touch_close_shown(&self) -> bool {
        self.screen == Screen::Win
            || self.title.is_none()
            && self.player.is_some()
            && (matches!(
                self.screen,
                Screen::Inventory
                    | Screen::Chat
                    | Screen::Creative
                    | Screen::Stats
                    | Screen::Advancements
                    | Screen::Social
                    | Screen::Friends
                    | Screen::ServerLinks
                    | Screen::GameModeSwitcher
                    | Screen::EmoteWheel
                    | Screen::Mod
            ) || (self.screen == Screen::Playing && self.screen_over_playing()))
    }

    /// A screen opened over play (the pointer let go): with no finger down, the cursor sits off
    /// the window instead of at its centre, so the item there shows no tooltip before a finger
    /// lands (the creative inventory, build 8). The touchpad's mouse starts from the centre.
    pub(super) fn touch_cursor_after_release() -> Option<(f32, f32)> {
        (!MOUSE_MODE.load(Ordering::Relaxed)).then_some((-10_000.0, -10_000.0))
    }

    /// The mouse button over a screen of the world (the inventory, the pause menu, chat...), and
    /// over Minecraft's own menus (the title screen and what it opens: Solo, Options...).
    fn touch_mouse_shown(&self) -> bool {
        self.title.is_some() || (self.player.is_some() && !self.touch_controls_on())
    }

    /// A finger for the controls: true if they took it (else it is the mouse). The touchpad's
    /// cursor moves and clicks go to `mouse`, for the window to hand to the game.
    pub(super) fn touch_controls_take(&mut self, touch: &Touch, mouse: &mut Vec<WindowEvent>) -> bool {
        let on = self.touch_controls_on();
        let close = !on && self.touch_close_shown();
        let mouse_shown = self.touch_mouse_shown();
        let mut acts = Vec::new();
        let taken = with_state(|state| {
            if !on {
                if state.active {
                    state.release_all(&mut acts);
                }
                if state.edit.take().is_some() {
                    state.save();
                }
                // The ✕ over a screen.
                if close && let Some(view) = state.view {
                    let gui = [touch.location.x as f32 / view.scale, touch.location.y as f32 / view.scale];
                    match touch.phase {
                        TouchPhase::Started if inside(close_rect(view), gui) => {
                            state.fingers.insert(touch.id, Finger::Close);
                            return true;
                        }
                        TouchPhase::Ended | TouchPhase::Cancelled
                            if matches!(state.fingers.get(&touch.id), Some(Finger::Close)) =>
                        {
                            let over = inside(close_rect(view), gui);
                            state.end(touch.id, over && touch.phase == TouchPhase::Ended, &mut acts);
                            return true;
                        }
                        TouchPhase::Moved if matches!(state.fingers.get(&touch.id), Some(Finger::Close)) => {
                            return true;
                        }
                        _ => {}
                    }
                }
                if mouse_shown && let Some(view) = state.view {
                    let gui = [touch.location.x as f32 / view.scale, touch.location.y as f32 / view.scale];
                    // The mouse button itself.
                    if touch.phase == TouchPhase::Started
                        && state.mouse_rect.is_some_and(|r| inside(r, gui))
                    {
                        MOUSE_MODE.fetch_xor(true, Ordering::Relaxed);
                        state.fingers.insert(touch.id, Finger::Spent);
                        return true;
                    }
                    if touch.phase != TouchPhase::Started
                        && matches!(state.fingers.get(&touch.id), Some(Finger::Spent))
                        && !MOUSE_MODE.load(Ordering::Relaxed)
                    {
                        if matches!(touch.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                            state.fingers.remove(&touch.id);
                        }
                        return true;
                    }
                    if MOUSE_MODE.load(Ordering::Relaxed) {
                        let size = [view.width * view.scale, view.height * view.scale];
                        return state.pointer(touch, size, mouse);
                    }
                }
                return false;
            }
            if touch.phase != TouchPhase::Started && !state.fingers.contains_key(&touch.id) {
                return false;
            }
            state.touch(touch, &mut acts);
            true
        });
        self.touch_apply(acts);
        taken
    }

    /// The phone's keyboard while the editor writes a button's text: true if it took the event.
    pub(super) fn touch_controls_text(&mut self, event: &WindowEvent) -> bool {
        with_state(|state| {
            let Some(edit) = state.edit.as_mut() else { return false };
            if !edit.typing {
                return false;
            }
            let Some(pad) = edit.selected.and_then(|i| state.pads.as_mut()?.get_mut(i)) else {
                return false;
            };
            let push = |label: &mut String, text: &str| {
                for c in text.chars().filter(|c| !c.is_control()) {
                    if label.chars().count() < LABEL_MAX {
                        label.push(c);
                    }
                }
            };
            let mut done = false;
            let taken = match event {
                WindowEvent::KeyboardInput { event, .. } => {
                    if event.state == ElementState::Pressed {
                        match &event.logical_key {
                            Key::Named(NamedKey::Backspace) => {
                                pad.label.pop();
                            }
                            Key::Named(NamedKey::Enter | NamedKey::Escape | NamedKey::GoBack) => done = true,
                            _ => {
                                if let Some(text) = &event.text {
                                    push(&mut pad.label, text);
                                }
                            }
                        }
                    }
                    true
                }
                WindowEvent::Ime(Ime::Commit(text)) => {
                    push(&mut pad.label, text);
                    edit.preedit.clear();
                    // The phone keyboard's Enter comes as a line break in the text.
                    done = text.contains(['\n', '\r']);
                    true
                }
                WindowEvent::Ime(Ime::Preedit(text, _)) => {
                    edit.preedit = text.clone();
                    true
                }
                WindowEvent::Ime(_) => true,
                _ => false,
            };
            if done {
                edit.typing = false;
                edit.preedit.clear();
            }
            if taken {
                state.save();
            }
            taken
        })
    }

    fn touch_apply(&mut self, acts: Vec<Act>) {
        for act in acts {
            let result = match act {
                Act::Key(key, pressed) => {
                    if pressed {
                        self.physical_keys.insert(key);
                    } else {
                        self.physical_keys.remove(&key);
                    }
                    // A Shift or Control the controls hold is one the keyboard holds:
                    // `heal_hold_latches` lets it go each frame unless the modifier state says
                    // it is down, and a phone has no keyboard to say so (Accroupir and the
                    // stick's sprint did nothing, build 7).
                    let modifier = match key {
                        KeyCode::ShiftLeft | KeyCode::ShiftRight => Some(winit::keyboard::ModifiersState::SHIFT),
                        KeyCode::ControlLeft | KeyCode::ControlRight => {
                            Some(winit::keyboard::ModifiersState::CONTROL)
                        }
                        _ => None,
                    };
                    if let Some(modifier) = modifier {
                        self.modifiers.set(modifier, pressed);
                    }
                    self.mapped_key_event(key, pressed, false)
                }
                Act::Mouse(button, pressed) => self.mouse_mapping(button, pressed, Source::Agent),
                Act::Look(dx, dy) => {
                    self.mouse.add_motion(dx, dy);
                    Ok(())
                }
                Act::Close => self.key_pressed(KeyCode::Escape, KeyCode::Escape),
            };
            if let Err(e) = result {
                log::warn!("YOUlauncher: touch controls: {e}");
            }
        }
    }

    /// The controls over the HUD, while they are on; also where a held finger starts breaking.
    pub(in crate::game) fn draw_touch_controls(&mut self, batch: &mut HudBatch) {
        let on = self.touch_controls_on();
        let close = !on && self.touch_close_shown();
        let view = View { width: batch.width, height: batch.height, scale: batch.scale };
        // A solo world talks to its own server through `remote` too: vanilla's isMultiplayerServer
        // (another's server, or this world open to LAN) says whether the player list means
        // something.
        let multi = self.is_multiplayer_server();
        let mouse_shown = self.touch_mouse_shown();
        let in_menu = self.title.is_some();
        let mut acts = Vec::new();
        let mut over_screen = None;
        let frame = with_state(|state| {
            state.view = Some(view);
            if state.pads.is_none() {
                state.load(Self::options_path().with_file_name("youlauncher-touch.json"), view);
            }
            if !on {
                if state.active {
                    state.release_all(&mut acts);
                }
                if state.edit.take().is_some() {
                    state.save();
                }
                // Over a screen of the world: the mouse button alone, and its cursor.
                state.mouse_rect = None;
                if mouse_shown && let Some(pad) = state.pads().iter().find(|p| p.id == "mouse").cloned() {
                    let cursor = MOUSE_MODE.load(Ordering::Relaxed).then(|| {
                        let c = *state.cursor.get_or_insert([view.width * view.scale / 2.0, view.height * view.scale / 2.0]);
                        [c[0] / view.scale, c[1] / view.scale]
                    });
                    over_screen = Some((pad, cursor));
                }
                return None;
            }
            state.tick(&mut acts);
            let stick = state.fingers.values().find_map(|f| match f {
                Finger::Stick { origin, at } => Some((*origin, *at)),
                _ => None,
            });
            let held = state
                .fingers
                .values()
                .filter_map(|f| match f {
                    Finger::Pad { index, .. } => Some(*index),
                    _ => None,
                })
                .collect();
            Some(Frame {
                multi,
                pads: state.pads().to_vec(),
                held,
                sneak_locked: state.sneak_locked.is_some(),
                stick,
                edit: state.edit.clone(),
            })
        });
        self.touch_apply(acts);
        let atlas = &self.gui.atlas;
        if close {
            let [x, y, w, h] = close_rect(view);
            batch.fill(atlas, x, y, w, h, 0xB0000000);
            batch.fill(atlas, x, y, w, 1.0, 0x60FFFFFF);
            cross(batch, atlas, [x + w / 2.0, y + h / 2.0], 6.0, 0xFFFFFFFF);
        }
        if let Some((mut pad, cursor)) = over_screen {
            // Minecraft's menus have no ✕ and no other button: the mouse in the top right
            // corner, whatever its place in play.
            if in_menu {
                let width = pad.size.max(HudBatch::text_width(atlas, &pad_text(&pad)) + 10.0);
                pad.x = (view.width - 4.0 - width / 2.0) / view.width.max(1.0);
                pad.y = (4.0 + pad.size / 2.0) / view.height.max(1.0);
            }
            let rect = draw_pad_box(batch, atlas, view, &pad, cursor.is_some(), None);
            with_state(|state| state.mouse_rect = Some(rect));
            if let Some([cx, cy]) = cursor {
                mouse_cursor(batch, atlas, [cx, cy]);
            }
        }
        let Some(frame) = frame else { return };
        let editing = frame.edit.is_some();
        if editing {
            batch.fill(atlas, 0.0, 0.0, view.width, view.height, 0x50000000);
        } else {
            // The stick: its ring where the finger landed (else its place), the knob under the finger.
            let home = [48.0, view.height - 52.0];
            let (centre, knob) = match frame.stick {
                Some((origin, at)) => {
                    let (dx, dy) = (at[0] - origin[0], at[1] - origin[1]);
                    let length = (dx * dx + dy * dy).sqrt().max(1e-3);
                    let reach = length.min(STICK_RADIUS);
                    (origin, [origin[0] + dx / length * reach, origin[1] + dy / length * reach])
                }
                None => (home, home),
            };
            disc(batch, atlas, centre, STICK_RADIUS, 0x40000000);
            disc(batch, atlas, centre, STICK_RADIUS - 2.0, 0x30FFFFFF);
            disc(batch, atlas, knob, 13.0, if frame.stick.is_some() { 0xC0FFFFFF } else { 0x80FFFFFF });
        }
        // The buttons.
        let selected = frame.edit.as_ref().and_then(|e| e.selected);
        let mut rects = Vec::with_capacity(frame.pads.len());
        let mouse_on = MOUSE_MODE.load(Ordering::Relaxed);
        let mut mouse_rect = None;
        for (i, pad) in frame.pads.iter().enumerate() {
            // Tab (the player list) means something on a server only; the editor shows it.
            if pad.id == "tab" && !frame.multi && !editing {
                rects.push([-100.0, -100.0, 0.0, 0.0]);
                continue;
            }
            let pressed = frame.held.contains(&i)
                || (pad.id == "sneak" && frame.sneak_locked)
                || (pad.id == "mouse" && mouse_on);
            let outline = editing.then(|| if selected == Some(i) { 0xFFFFD84A } else { 0xA0FFFFFF });
            let rect = draw_pad_box(batch, atlas, view, pad, pressed, outline);
            if pad.id == "mouse" {
                mouse_rect = Some(rect);
            }
            rects.push(rect);
        }
        with_state(|state| state.mouse_rect = mouse_rect);
        // The pencil that opens (and closes) the editor.
        {
            let [x, y, w, h] = EDIT_BUTTON;
            batch.fill(atlas, x, y, w, h, if editing { 0xC0FFD84A } else { 0x60000000 });
            batch.fill(atlas, x, y, w, 1.0, 0x50FFFFFF);
            pencil(batch, atlas, [x + w / 2.0, y + h / 2.0], if editing { 0xFF202020 } else { 0xFFFFFFFF });
        }
        let mut tools = Vec::new();
        let mut grid = Vec::new();
        if let Some(edit) = &frame.edit {
            // The tools along the top.
            let has = edit.selected.is_some();
            let entries: [(Tool, String, bool); 8] = [
                (Tool::Add, t(T_ADD).to_owned(), true),
                (Tool::Text, t(T_TEXT).to_owned(), has),
                (Tool::Key, t(T_KEY).to_owned(), has),
                (Tool::Smaller, "-".to_owned(), has),
                (Tool::Bigger, "+".to_owned(), has),
                (Tool::Delete, t(T_DELETE).to_owned(), has),
                (Tool::Reset, t(T_RESET).to_owned(), true),
                (Tool::Done, t(T_DONE).to_owned(), true),
            ];
            let widths: Vec<f32> = entries
                .iter()
                .map(|(_, text, _)| (HudBatch::text_width(atlas, text) + 10.0).max(18.0))
                .collect();
            let total: f32 = widths.iter().sum::<f32>() + 3.0 * (entries.len() - 1) as f32;
            let mut x = ((view.width - total) / 2.0).max(32.0);
            for ((tool, text, enabled), width) in entries.iter().zip(&widths) {
                let rect = [x, 6.0, *width, 18.0];
                let active = (*tool == Tool::Text && edit.typing) || (*tool == Tool::Key && edit.picking);
                batch.fill(
                    atlas,
                    rect[0],
                    rect[1],
                    rect[2],
                    rect[3],
                    if active { 0xE0FFD84A } else { 0xC0202020 },
                );
                frame_rect(batch, atlas, rect, 0x80FFFFFF);
                let colour = match (enabled, active) {
                    (_, true) => 0xFF202020,
                    (true, false) => 0xFFFFFFFF,
                    (false, false) => 0xFF808080,
                };
                batch.text(atlas, text, x + (width - HudBatch::text_width(atlas, text)) / 2.0, 11.0, colour, false);
                if *enabled {
                    tools.push((*tool, rect));
                }
                x += width + 3.0;
            }
            // The line under them: what to do, or the text being written.
            let line = match (edit.typing, edit.selected.and_then(|i| frame.pads.get(i))) {
                (true, Some(pad)) => format!("{}{}{}_", t(T_TYPING), pad.label, edit.preedit),
                _ if edit.picking => t(T_PICK).to_owned(),
                _ => t(T_HINT).to_owned(),
            };
            let width = HudBatch::text_width(atlas, &line);
            batch.fill(atlas, (view.width - width) / 2.0 - 4.0, 28.0, width + 8.0, 12.0, 0xA0000000);
            batch.text(atlas, &line, (view.width - width) / 2.0, 30.0, 0xFFFFFFFF, true);
            // The key grid.
            if edit.picking {
                let columns = 12usize;
                let (cell_w, cell_h, gap) = (36.0f32, 16.0f32, 2.0f32);
                let rows = PICKABLE.len().div_ceil(columns);
                let grid_w = columns as f32 * (cell_w + gap) - gap;
                let left = ((view.width - grid_w) / 2.0).max(2.0);
                let top = 44.0;
                batch.fill(
                    atlas,
                    left - 4.0,
                    top - 4.0,
                    grid_w + 8.0,
                    rows as f32 * (cell_h + gap) - gap + 8.0,
                    0xE0101010,
                );
                let current = edit.selected.and_then(|i| frame.pads.get(i)).map(|p| p.bind.as_str());
                for (n, name) in PICKABLE.iter().enumerate() {
                    let (col, row) = (n % columns, n / columns);
                    let rect = [
                        left + col as f32 * (cell_w + gap),
                        top + row as f32 * (cell_h + gap),
                        cell_w,
                        cell_h,
                    ];
                    let chosen = current == Some(*name);
                    batch.fill(atlas, rect[0], rect[1], rect[2], rect[3], if chosen { 0xE0FFD84A } else { 0xC0404040 });
                    let text = bind_text(name);
                    let width = HudBatch::text_width(atlas, &text);
                    batch.text(
                        atlas,
                        &text,
                        rect[0] + (cell_w - width) / 2.0,
                        rect[1] + 4.0,
                        if chosen { 0xFF202020 } else { 0xFFFFFFFF },
                        false,
                    );
                    grid.push((*name, rect));
                }
            }
        }
        with_state(|state| {
            state.rects = rects;
            state.tools = tools;
            state.grid = grid;
        });
    }
}

/// A button drawn: its box, its outline in the editor, its arrow, bars or text; its rectangle.
fn draw_pad_box(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    view: View,
    pad: &Pad,
    pressed: bool,
    outline: Option<u32>,
) -> [f32; 4] {
    let text = pad_text(pad);
    let width = pad.size.max(HudBatch::text_width(atlas, &text) + 10.0);
    let (cx, cy) = (pad.x * view.width, pad.y * view.height);
    let rect = [cx - width / 2.0, cy - pad.size / 2.0, width, pad.size];
    let [x, y, w, h] = rect;
    batch.fill(atlas, x, y, w, h, if pressed { 0xA0FFFFFF } else { 0x60000000 });
    batch.fill(atlas, x, y, w, 1.0, 0x50FFFFFF);
    if let Some(outline) = outline {
        frame_rect(batch, atlas, rect, outline);
    }
    let colour = if pressed { 0xFF202020 } else { 0xFFFFFFFF };
    let (mx, my) = (x + w / 2.0, y + h / 2.0);
    match (pad.id.as_str(), text.is_empty()) {
        ("jump", true) => arrow(batch, atlas, [mx, my], (h * 0.25).max(5.0), true, colour),
        ("sneak", true) => arrow(batch, atlas, [mx, my], (h * 0.22).max(5.0), false, colour),
        ("pause", true) => {
            batch.fill(atlas, mx - 4.0, my - 5.0, 3.0, 10.0, colour);
            batch.fill(atlas, mx + 1.0, my - 5.0, 3.0, 10.0, colour);
        }
        _ => {
            let width = HudBatch::text_width(atlas, &text);
            batch.text(atlas, &text, mx - width / 2.0, my - 4.0, colour, !pressed);
        }
    }
    rect
}

/// The touchpad's arrow, its tip at `at` (GUI pixels): white with a dark edge.
fn mouse_cursor(batch: &mut HudBatch, atlas: &HudAtlas, [x, y]: [f32; 2]) {
    for row in 0..11 {
        let r = row as f32;
        let w = if row < 8 { r + 1.0 } else { 11.0 - r };
        batch.fill(atlas, x - 0.5, y + r - 0.5, w + 1.0, 1.0, 0xFF000000);
        batch.fill(atlas, x, y + r, w, 1.0, 0xFFFFFFFF);
    }
}

/// A filled circle from horizontal strips (the HUD draws rectangles).
fn disc(batch: &mut HudBatch, atlas: &HudAtlas, [cx, cy]: [f32; 2], radius: f32, colour: u32) {
    let strips = (radius as i32).clamp(4, 24);
    let step = radius * 2.0 / strips as f32;
    for i in 0..strips {
        let y = -radius + (i as f32 + 0.5) * step;
        let half = (radius * radius - y * y).max(0.0).sqrt();
        batch.fill(atlas, cx - half, cy + y - step / 2.0, half * 2.0, step, colour);
    }
}

/// An arrow up (jump) or down (sneak), `size` high, from strips.
fn arrow(batch: &mut HudBatch, atlas: &HudAtlas, [cx, cy]: [f32; 2], size: f32, up: bool, colour: u32) {
    let rows = size as i32;
    for i in 0..rows {
        let t = i as f32 / rows as f32;
        let half = size * 0.8 * if up { t } else { 1.0 - t };
        let y = cy - size / 2.0 + i as f32;
        batch.fill(atlas, cx - half, y, half * 2.0, 1.0, colour);
    }
}

/// A rectangle's outline, one GUI pixel wide.
fn frame_rect(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], colour: u32) {
    batch.fill(atlas, x, y, w, 1.0, colour);
    batch.fill(atlas, x, y + h - 1.0, w, 1.0, colour);
    batch.fill(atlas, x, y, 1.0, h, colour);
    batch.fill(atlas, x + w - 1.0, y, 1.0, h, colour);
}

/// A ✕, `half` from its centre to each end, from small squares.
fn cross(batch: &mut HudBatch, atlas: &HudAtlas, [cx, cy]: [f32; 2], half: f32, colour: u32) {
    let steps = (half * 2.0) as i32;
    for i in 0..=steps {
        let d = -half + i as f32;
        batch.fill(atlas, cx + d - 1.0, cy + d - 1.0, 2.0, 2.0, colour);
        batch.fill(atlas, cx + d - 1.0, cy - d - 1.0, 2.0, 2.0, colour);
    }
}

/// A pencil, drawn slanted: its body, then its tip at the bottom left.
fn pencil(batch: &mut HudBatch, atlas: &HudAtlas, [cx, cy]: [f32; 2], colour: u32) {
    for i in 0..9 {
        let d = i as f32 - 4.0;
        batch.fill(atlas, cx + d - 1.0, cy - d - 1.5, 3.0, 3.0, colour);
    }
    batch.fill(atlas, cx - 7.0, cy + 5.0, 2.0, 2.0, colour);
}
