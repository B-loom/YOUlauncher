//! Input method (IME) text: committed composition goes to the focused text
//! field through the same sinks the keyboard and `horizon-ctl type` use.
//! The window only asks the OS for an input method while such a field has
//! focus, so movement keys keep arriving as plain key events.
use super::{Game, Screen, books::BookScreen, editor_overlay::EditorOverlay};
use horizon_client::{
    hud::HudBatch,
    preedit::{self, PreeditEvent},
};

/// The focused field's caret as last drawn: its `x`, top and bottom in GUI pixels, and the GUI
/// scale (window pixels per GUI pixel).
#[cfg(target_os = "android")]
static FIELD_CARET: std::sync::Mutex<Option<[f32; 4]>> = std::sync::Mutex::new(None);

/// Whether the finger's tap (`android::TAP_AT`) landed on the focused field: on the caret's line,
/// within a field's width of the caret (it sits anywhere from the field's left end to its right
/// one). A creative inventory on its search tab keeps the field focused, and a tap anywhere else
/// (a slot, a tab, the ✕) brought the keyboard back after Back hid it (build 7). Without a tap's
/// place or a caret, any tap counts, as before.
#[cfg(target_os = "android")]
fn tap_near_field() -> bool {
    /// How far from the caret, left or right, the field still is (GUI pixels).
    const ACROSS: f32 = 110.0;
    /// The caret's line, a little taller for a finger (GUI pixels).
    const SLACK: f32 = 4.0;
    let tap = *horizon_client::android::TAP_AT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let caret = *FIELD_CARET.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (Some([tx, ty]), Some([x, top, bottom, scale])) = (tap, caret) else {
        return true;
    };
    if scale <= 0.0 {
        return true;
    }
    let (gx, gy) = (tx as f32 / scale, ty as f32 / scale);
    (gx - x).abs() <= ACROSS && gy >= top - SLACK && gy <= bottom + SLACK
}

impl Game<'_> {
    /// Whether a text box has focus right now (the fields `ime_commit` can fill).
    pub(super) fn text_field_focused(&mut self) -> bool {
        if self.dialog_open() {
            return self.dialog_has_text_field();
        }
        if self.title_input_active()
            && let Some(title) = self.title.as_mut()
        {
            // A caret field, an append-only one (`focused_field`), or a game
            // rule's box (`has_caret_field` asks the rules screen itself, and
            // `title_edit` types into it).
            return title.has_caret_field() || title.focused_field().is_some();
        }
        if let Some(editor) = self.active_editor_overlay() {
            return editor == EditorOverlay::Sign
                || matches!(self.book, Some(BookScreen::Edit { .. }));
        }
        match self.screen {
            Screen::Chat | Screen::CommandBlock | Screen::Social => true,
            Screen::DebugOptions => self
                .debug_options
                .as_ref()
                .is_some_and(|s| s.search_focused()),
            // The language list's search, the settings search and the pack
            // screen's search (OptionsUi::typing).
            Screen::Options => self.ui.options.typing(),
            Screen::WorldOptions => self.world_options_typing(),
            Screen::Creative => self.mod_browser_typing() || self.creative_screen.tab().search,
            Screen::BlockEditor => self.block_editor.as_ref().is_some_and(|s| s.text_focused()),
            Screen::Inventory => {
                self.mod_browser_typing() || self.recipe_search_focused() || self.station_typing()
            }
            _ => false,
        }
    }

    /// Allow the input method only while a text box has focus.
    pub(super) fn sync_ime(&mut self) {
        let want = self.text_field_focused();
        #[cfg(target_os = "android")]
        let want = self.phone_keyboard(want);
        if want != self.ime_allowed
            && let Some(window) = &self.window
        {
            window.set_ime_allowed(want);
            self.ime_allowed = want;
            // The field lost the focus (or a new one took it): the composition
            // and the candidate window's place belong to the old one.
            self.ime_area = None;
            if !want {
                preedit::reset();
            }
        }
    }

    /// On a phone the input method is its on-screen keyboard, which covers half the screen. The
    /// chat, signs, books and command blocks ask for it at once; a menu's field (the world list's
    /// search, a world's name, the creative inventory's search) only once the player taps it while
    /// it has the focus, so a screen that opens with its search focused keeps its buttons in view.
    /// A tap on a focused field also brings the keyboard back after Back hid it.
    #[cfg(target_os = "android")]
    fn phone_keyboard(&mut self, field: bool) -> bool {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        static WAS_FOCUSED: AtomicBool = AtomicBool::new(false);
        static ASKED: AtomicBool = AtomicBool::new(false);
        // The touch controls' editor naming a button (touch_controls.rs).
        if super::touch_controls::typing() {
            // Asked again (its Text tool touched after Back hid the keyboard): shown again.
            if super::touch_controls::take_reshow()
                && self.ime_allowed
                && let Some(window) = &self.window
            {
                window.set_ime_allowed(true);
            }
            return true;
        }
        // YOUlauncher: a tap stays a candidate for a few frames. A tap on another field (a
        // server's address under its name) moves the focus there first; only the next frames
        // draw that field's caret, which the tap is then near (the keyboard never came).
        static RECENT_TAP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        const TAP_FRAMES: u32 = 8;
        let tapped = horizon_client::android::TAPPED.swap(false, Relaxed);
        if tapped {
            RECENT_TAP.store(TAP_FRAMES, Relaxed);
        }
        let recent = RECENT_TAP.load(Relaxed);
        if recent > 0 {
            RECENT_TAP.store(recent - 1, Relaxed);
        }
        let was_focused = WAS_FOCUSED.swap(field, Relaxed);
        if !field {
            ASKED.store(false, Relaxed);
            *FIELD_CARET.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
            return false;
        }
        let tap_on_field = was_focused && recent > 0 && tap_near_field();
        if tap_on_field {
            RECENT_TAP.store(0, Relaxed);
        }
        if tap_on_field {
            ASKED.store(true, Relaxed);
            if self.ime_allowed
                && let Some(window) = &self.window
            {
                window.set_ime_allowed(true);
            }
        }
        self.keyboard_at_once() || ASKED.load(Relaxed)
    }

    /// The text boxes that are the screen's whole point, typed into as soon as they open (the
    /// chat, a sign, a book, a command block): the phone's keyboard comes with them.
    #[cfg(target_os = "android")]
    fn keyboard_at_once(&mut self) -> bool {
        if self.dialog_open() || self.title_input_active() {
            return false;
        }
        if self.active_editor_overlay().is_some() {
            return true;
        }
        matches!(self.screen, Screen::Chat | Screen::CommandBlock | Screen::Social)
    }

    /// `WindowEvent::Ime(Preedit)`: `KeyboardHandler.textEditing`. The text
    /// still being composed is shown under the focused field's caret.
    pub(super) fn ime_preedit(&mut self, text: &str, cursor: Option<(usize, usize)>) {
        let taken = self.text_field_focused();
        let event = PreeditEvent::from_winit(text, cursor);
        // ScreenEvent.Preedit.Pre, then the screen's handler (the focused
        // field takes it), then Preedit.Post when no field did.
        let empty = PreeditEvent::default();
        let shown = event.as_ref().unwrap_or(&empty);
        if self.dispatch_preedit_pre_hook(shown) {
            return;
        }
        if taken {
            preedit::set_preedit(event);
        } else {
            preedit::set_preedit(None);
            self.dispatch_preedit_post_hook(shown);
        }
    }

    /// `native_screen_preedit_pre` for the open screen: whether it cancelled.
    /// An empty `event` is a composition that ended. Nothing fires with no
    /// mod listening or no screen open.
    fn dispatch_preedit_pre_hook(&self, event: &PreeditEvent) -> bool {
        let mut canceled = false;
        if mod_api::__private::listened(mod_api::HookId::ScreenPreeditPre)
            && let Some(view) = self.observed_screen_view()
        {
            self.native_screen_preedit_pre(
                &view,
                &event.full_text,
                event.caret_position,
                &event.blocks,
                event.focused_block,
                &mut canceled,
            );
        }
        canceled
    }

    /// `native_screen_preedit_post` for the open screen, as the Pre.
    fn dispatch_preedit_post_hook(&self, event: &PreeditEvent) {
        if mod_api::__private::listened(mod_api::HookId::ScreenPreeditPost)
            && let Some(view) = self.observed_screen_view()
        {
            self.native_screen_preedit_post(
                &view,
                &event.full_text,
                event.caret_position,
                &event.blocks,
                event.focused_block,
            );
        }
    }

    /// With the frame's GUI built: draw the composition over it and move the
    /// input method's candidate window to the caret
    /// (`TextInputManager.setTextInputArea`, in window pixels).
    pub(super) fn flush_ime(&mut self, hud: &mut HudBatch) {
        preedit::draw_overlay(hud, &self.gui.atlas);
        let Some([x0, y0, x1, y1]) = preedit::take_text_input_area() else {
            return;
        };
        let scale = hud.scale;
        #[cfg(target_os = "android")]
        {
            *FIELD_CARET.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some([x0, y0, y1, scale]);
        }
        let x = (x0 * scale).round() as i32;
        let y = (y0 * scale).round() as i32;
        let width = (((x1 - x0) * scale).round() as i32).max(1);
        let height = (((y1 - y0) * scale).round() as i32).max(1);
        let area = [x, y, width, height];
        if self.ime_area == Some(area) {
            return;
        }
        if let Some(window) = &self.window
            && self.ime_allowed
        {
            window.set_ime_cursor_area(
                winit::dpi::PhysicalPosition::new(x, y),
                winit::dpi::PhysicalSize::new(width as u32, height as u32),
            );
            self.ime_area = Some(area);
        }
    }

    /// Text the input method committed (`WindowEvent::Ime(Commit)`).
    pub(super) fn ime_commit(&mut self, text: &str) {
        preedit::mark_committed();
        if text.is_empty() {
            return;
        }
        // Dialogs have their own fields; the other topmost prompts take no text.
        if self.prompt_open() && !self.dialog_open() {
            return;
        }
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        // ScreenEvent.CharacterTyped.Pre: the input method's committed text
        // reaches a text box by characters, as a key's own text does, so the
        // open screen hears of each of them first and a cancelled one never
        // reaches the box.
        self.screen_text_each(&text, |game, c| game.ime_type(c));
    }

    /// A committed character into the focused text box.
    fn ime_type(&mut self, text: &str) {
        if !self.text_field_focused() {
            return;
        }
        if self.dialog_type(text) {
            return;
        }
        if self.title_input_active() {
            self.title_edit(Some(text), false);
        } else if let Some(editor) = self.active_editor_overlay() {
            self.editor_input(editor, None, Some(text));
        } else {
            match self.screen {
                Screen::Chat => self.chat_type(text),
                Screen::CommandBlock => self.command_block_type(text),
                Screen::Social => self.social_type(text),
                Screen::DebugOptions => self.debug_options_type(text),
                Screen::Options => self.ui.options.type_text(&self.gui.atlas, text),
                Screen::WorldOptions => self.world_options_text(Some(text)),
                Screen::BlockEditor => self.block_editor_type(text),
                Screen::Inventory | Screen::Creative if self.mod_browser_typing() => {
                    self.mod_browser_text(Some(text), false)
                }
                Screen::Creative => self.creative_search_edit(Some(text)),
                Screen::Inventory if self.recipe_search_focused() => {
                    self.recipe_text(Some(text), false)
                }
                Screen::Inventory => self.station_text(Some(text), false),
                _ => {}
            }
        }
    }
}
