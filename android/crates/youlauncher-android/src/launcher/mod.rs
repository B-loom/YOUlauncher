//! YOUlauncher's launcher on Android, before the game: the PC launcher's own look and pages, as on
//! the Switch, drawn with its theme.rs and icons.rs (`crate::theme`, `crate::icons`) through
//! eframe on the phone's OpenGL ES. The rail on the left (Accueil, Jouer, Serveurs, Captures et
//! mondes; the account, Paramètres and the news at the bottom), the banner with the big JOUER
//! button, the instance, the servers of servers.dat with their status, the worlds of saves/ and the
//! screenshots, the account (the PC's session, session.rs), the picture's quality (quality.rs),
//! the exchanges with the PC (transfer.rs) and the Switch (switch_link.rs).
//!
//! Played with the fingers, as the PC's mouse; Android's Back button goes back (closes a window,
//! then to Accueil, then asks to quit).

pub(crate) mod library;
mod mcnews;
mod pages;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Mutex;
use std::time::{Instant, SystemTime};

use egui::{Color32, Pos2, Rect, vec2};
use serde_json::json;

use crate::i18n::{tr, trf};
use crate::quality::Quality;
use crate::session::{Received, Receiver, Session, Wanted};
use crate::system::Paths;
use crate::theme;

/// `android/CHANGELOG.md`, the test builds' log.
const CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");
/// This build of the app: the number of `android/CHANGELOG.md`'s first `## Build <n>` section, so
/// that a new build's news and number come together.
pub const BUILD: u32 = first_build(CHANGELOG);

const fn first_build(text: &str) -> u32 {
    let bytes = text.as_bytes();
    let key = b"## Build ";
    let mut i = 0;
    while i + key.len() < bytes.len() {
        let mut j = 0;
        while j < key.len() && bytes[i + j] == key[j] {
            j += 1;
        }
        if j == key.len() && (i == 0 || bytes[i - 1] == b'\n') {
            let (mut k, mut n) = (i + j, 0u32);
            while k < bytes.len() && bytes[k].is_ascii_digit() {
                n = n * 10 + (bytes[k] - b'0') as u32;
                k += 1;
            }
            if k > i + j {
                return n;
            }
        }
        i += 1;
    }
    panic!("android/CHANGELOG.md has no `## Build <n>` section")
}
/// The public version of a release build (`android\build.ps1 -Version 1.0.0`); `None` for a test
/// build, which [`BUILD`] names. Build numbers stay out of the published app.
pub const VERSION: Option<&str> = option_env!("YOULAUNCHER_ANDROID_VERSION");
/// The news the launcher shows: a release's `android/NOUVEAUTES.md`, a test build's
/// `android/CHANGELOG.md`.
const NEWS: &str = match VERSION {
    Some(_) => include_str!("../../../../NOUVEAUTES.md"),
    None => CHANGELOG,
};
/// What this app is called on screen: "version 1.0.0", or "build 4" for a test build.
pub fn release_name() -> String {
    match VERSION {
        Some(version) => trf("version {}", &[&version]),
        None => trf("build {}", &[&BUILD]),
    }
}
const LOGO: &[u8] = include_bytes!("../../../../../assets/icons/youlauncher-256.png");
/// The launcher's height in points: the PC launcher's sizes then read as on a 1200x540 window on
/// a 20:9 phone, its buttons big enough for a finger.
const POINTS_HIGH: f32 = 540.0;
/// The PC launcher's rail (crates/app/src/app.rs).
const RAIL: f32 = 78.0;

pub enum Outcome {
    /// The game, with the player's Microsoft session if there is one, and its launch options: a
    /// world or a server to open at once (`--quickPlaySingleplayer`, `--quickPlayMultiplayer`).
    Play(Option<Session>, Vec<String>),
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Page {
    Home,
    Play,
    Servers,
    Worlds,
    Accounts,
    Settings,
}

/// What the launcher keeps between starts: `launcher.json` in the app's folder.
struct Saved {
    seen_build: u32,
    quality: Quality,
    light: bool,
    /// Unix seconds of the last Jouer; 0 before any.
    last_played: i64,
    /// Seconds played, counted when the game ends.
    play_secs: u64,
    /// Minecraft Java Edition seen on the player's PC (session.rs `Proof`), once: the official
    /// launcher's Minecraft profile there, or "PC". None: nothing plays yet.
    minecraft: Option<String>,
    /// The first start's setup has been gone through (finished or put off).
    setup_done: bool,
    /// Play with the offline profile though a Microsoft session is kept (Comptes).
    offline: bool,
    /// The tutorial (pages.rs `tutorial_window`) has been gone through.
    tutorial_done: bool,
}

/// The proof that the PC showed Minecraft for `profile`, tied to this phone (its own identity,
/// system.rs): launcher.json's `minecraft_proof`.
fn proof(profile: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::new()
        .chain_update(b"YOUlauncher Android: Minecraft Java Edition on the player's PC\0")
        .chain_update(crate::system::identity().as_bytes())
        .chain_update(b"\0")
        .chain_update(profile.as_bytes())
        .finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn skin_path() -> PathBuf {
    crate::system::data_file("skin.png")
}

/// A skin's face as a texture, its pixels kept square (nearest).
fn face_texture(ctx: &egui::Context, png: &[u8]) -> Option<egui::TextureHandle> {
    let face = library::skin_face(png)?;
    Some(ctx.load_texture("skin face", face, egui::TextureOptions::NEAREST))
}

fn saved_path() -> PathBuf {
    crate::system::data_file("launcher.json")
}

impl Saved {
    /// None before the first start.
    fn load() -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(saved_path()).ok()?).ok()?;
        Some(Self {
            seen_build: value["seen_build"].as_u64().unwrap_or(0) as u32,
            quality: value["quality"].as_str().and_then(Quality::from_key).unwrap_or(Quality::Balanced),
            light: value["light_theme"].as_bool().unwrap_or(false),
            last_played: value["last_played"].as_i64().unwrap_or(0),
            play_secs: value["play_secs"].as_u64().unwrap_or(0),
            // Only with its proof, made on this phone for this profile: copied from another
            // phone or written by hand, it does not count.
            minecraft: value["minecraft_profile"]
                .as_str()
                .filter(|who| !who.is_empty() && value["minecraft_proof"].as_str() == Some(proof(who).as_str()))
                .map(str::to_owned),
            setup_done: value["first_start_done"].as_bool().unwrap_or(false),
            offline: value["play_offline"].as_bool().unwrap_or(false),
            tutorial_done: value["tutorial_done"].as_bool().unwrap_or(false),
        })
    }

    fn save(&self) {
        let value = json!({
            "seen_build": self.seen_build,
            "quality": self.quality.key(),
            "light_theme": self.light,
            "last_played": self.last_played,
            "play_secs": self.play_secs,
            "minecraft_profile": self.minecraft,
            "minecraft_proof": self.minecraft.as_deref().map(proof),
            "first_start_done": self.setup_done,
            "play_offline": self.offline,
            "tutorial_done": self.tutorial_done,
        });
        if let Err(e) = std::fs::write(saved_path(), value.to_string()) {
            log!("launcher: {}: {e}", saved_path().display());
        }
    }
}

/// When the launcher's Jouer started the game.
static PLAYING_SINCE: Mutex<Option<Instant>> = Mutex::new(None);

/// A game has run in this process: the launcher no longer starts one by itself.
static GAME_PLAYED: Mutex<bool> = Mutex::new(false);

/// The game has ended (back to the launcher): its time joins the time played that Jouer shows.
pub fn game_ended() {
    *GAME_PLAYED.lock().unwrap_or_else(|e| e.into_inner()) = true;
    let Some(since) = PLAYING_SINCE.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    if let Some(mut saved) = Saved::load() {
        saved.play_secs += since.elapsed().as_secs();
        saved.save();
    }
}

fn now_unix() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The phone's buttons this frame: Android's Back (winit gives it as Escape).
#[derive(Default)]
struct Input {
    b: bool,
}

/// A question before something that cannot be undone.
struct Confirm {
    title: String,
    text: String,
    yes: String,
    action: Action,
}

enum Action {
    RemoveServer { name: String, ip: String },
    ForgetSession,
    Quit,
}

/// A message at the bottom right for a few seconds, as the PC launcher's toasts.
struct Toast {
    text: String,
    good: bool,
    until: f64,
}

/// A text the player types (a server, their name), in a window with Android's keyboard.
pub enum Form {
    Server { address: String, name: String },
    Name(String),
    /// The Switch to exchange with: its address and code, as its "Échanger avec le PC" shows.
    Switch { address: String, code: String },
}

pub struct Launcher {
    page: Page,
    /// egui's time when the page opened: its fade-in.
    page_since: f64,
    saved: Saved,
    paths: &'static Paths,
    game_dir: PathBuf,
    player: String,
    session: Option<Session>,
    receiver: Option<Receiver>,
    /// A line under the account's buttons, and whether it is good news.
    message: Option<(String, bool)>,
    news: Vec<library::Line>,
    news_open: bool,
    /// The Minecraft news (mcnews.rs): fetching, then its cards.
    mc_feed: mcnews::Feed,
    mc_news: Vec<NewsCard>,
    /// The tutorial window's page (pages.rs `tutorial_window`), while it is open.
    pub tutorial: Option<usize>,
    /// The first start's setup (pages.rs `setup_window`), as the PC's: its step.
    setup: Option<usize>,
    news_scroll: f32,
    confirm: Option<Confirm>,
    /// A screenshot shown over the page: its place in the list and its picture.
    viewer: Option<(usize, egui::TextureHandle)>,
    toasts: Vec<Toast>,
    library: library::Library,
    worlds_tab: pages::WorldsTab,
    outcome: Option<Outcome>,
    logo: egui::TextureHandle,
    /// Kept for the Switch's pages: a pad leads the focus (never on the phone).
    focus_main: bool,
    pad: bool,
    last_focus: Option<egui::Id>,
    /// The player's skin face (skin.png, which the PC sent with its proof or the session).
    face: Option<egui::TextureHandle>,
    /// Updates from GitHub's releases (update.rs), looked for once at start.
    pub updater: crate::update::Updater,
    /// A newer app was already told in a toast.
    update_told: bool,
    /// Jouer was pressed while a required update waits (frame tells it, with the time).
    play_refused: bool,
    /// Waiting for the PC's packs, worlds and resources (transfer.rs), while its window is open.
    pub exchange: Option<crate::transfer::Exchange>,
    /// What the exchange did, newest last.
    pub exchange_log: Vec<(String, bool)>,
    /// The game's resources are on the phone (the PC sent them).
    resources_ready: bool,
    /// The text window open, if any.
    pub form: Option<Form>,
    /// Connected to a Switch (switch_link.rs), while its window is open.
    pub switch: Option<crate::switch_link::Link>,
    /// Android's keyboard is shown (a text field has the focus).
    keyboard: bool,
    /// The keyboard's height in pixels while shown, asked again every few frames: the window's
    /// layout ends above it, so the field being typed in stays in sight.
    keyboard_px: f32,
    keyboard_asked: u32,
    /// The game's files going to the visible `YOUlauncher` folder (files.rs), until it answers.
    files_moving: Option<std::sync::mpsc::Receiver<Result<PathBuf, String>>>,
    /// Android's "All files access" page was opened: the launcher looks each second whether
    /// the player gave it.
    pub files_asked: bool,
    /// egui's time of the next look.
    files_check: f64,
}

/// Frames of the loading screen before the launcher closes: enough for one to be presented.
const LOADING_FRAMES: u32 = 3;

/// The app's eframe side: the launcher, and where its outcome goes when it closes.
struct App {
    launcher: Launcher,
    done: Rc<RefCell<Option<Outcome>>>,
    closing: bool,
    /// Jouer was pressed: the loading screen's frames drawn so far, before the game takes over.
    loading: Option<u32>,
}

impl eframe::App for App {
    /// The phone's GPU allows a 16k texture, and egui then makes its font atlas that wide: the
    /// shaders' medium-precision coordinates no longer land on one glyph that far in, and the
    /// letters added after the first frame come out mixed with their neighbours.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        raw_input.max_texture_side = Some(raw_input.max_texture_side.unwrap_or(4096).min(4096));
        // The keyboard covers the bottom of the screen: everything (the window being typed in
        // included) is laid out above it.
        if self.launcher.keyboard {
            if self.launcher.keyboard_asked % 15 == 0 {
                self.launcher.keyboard_px = crate::system::keyboard_height() as f32;
            }
            self.launcher.keyboard_asked = self.launcher.keyboard_asked.wrapping_add(1);
            if let Some(rect) = &mut raw_input.screen_rect {
                let above = self.launcher.keyboard_px / ctx.pixels_per_point();
                if above > 0.0 && above < rect.height() - 120.0 {
                    rect.max.y -= above;
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        } else {
            self.launcher.keyboard_px = 0.0;
            self.launcher.keyboard_asked = 0;
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.closing {
            // eframe draws once more after Close: the loading screen again, not an empty
            // frame, since that last picture stays on the window until the game's first one.
            if self.loading.is_some() {
                scale(ctx);
                pages::loading(&self.launcher, ctx);
            }
            return;
        }
        scale(ctx);
        // Jouer: the loading screen for a few frames (so it is on the screen, presented), then the
        // game takes the window; the picture stays until the game's own loading screen.
        if let Some(frames) = &mut self.loading {
            pages::loading(&self.launcher, ctx);
            *frames += 1;
            if *frames >= LOADING_FRAMES {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
            return;
        }
        let input = Input { b: ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) };
        self.launcher.frame(ctx, &input);
        self.launcher.soft_keyboard(ctx);
        if let Some(outcome) = self.launcher.outcome.take() {
            let play = matches!(outcome, Outcome::Play(..));
            *self.done.borrow_mut() = Some(outcome);
            if play {
                self.loading = Some(0);
                ctx.request_repaint();
            } else {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::BG().to_normalized_gamma_f32()
    }
}

/// The launcher's points: [`POINTS_HIGH`] on the screen's height, whatever its density.
fn scale(ctx: &egui::Context) {
    // Before the window reports its size egui assumes a 10 000-point screen: scaling to that
    // would ask for a font atlas bigger than the GPU allows.
    let Some((native, pixels_high)) = ctx.input(|i| {
        let native = i.viewport().native_pixels_per_point.unwrap_or(1.0);
        let screen = i.raw.screen_rect?;
        Some((native, screen.height() * i.pixels_per_point()))
    }) else {
        return;
    };
    if !(1.0..=8192.0).contains(&pixels_high) {
        return;
    }
    let wanted = (pixels_high / POINTS_HIGH).clamp(1.0, 6.0);
    let zoom = wanted / native;
    if (ctx.zoom_factor() - zoom).abs() > 0.01 {
        ctx.set_zoom_factor(zoom);
    }
}

/// Lets go of the EGL surface and context eframe leaves behind. At its exit (unlike on a
/// suspend) eframe drops them while they are still current on this thread: EGL only marks them
/// for deletion, and the Mali driver keeps the window bound to that surface. The game's Vulkan
/// still gets the window, but the next launcher's `eglCreateWindowSurface` failed with
/// EGL_BAD_ALLOC ("out of memory"), so "Quitter le jeu" never came back (builds 5 to 7).
/// Releasing the thread makes nothing current, and the marked surface and context go.
fn release_egl() {
    #[link(name = "EGL")]
    unsafe extern "C" {
        fn eglReleaseThread() -> u32;
    }
    // SAFETY: no argument; it only makes no context current on this thread and frees what was
    // waiting for that. eframe is done with its context here.
    let released = unsafe { eglReleaseThread() };
    if released == 0 {
        log!("launcher: eglReleaseThread failed");
    }
}

/// Shows the launcher until the player plays or quits.
pub fn run(paths: &'static Paths, player: &str) -> Outcome {
    let Some(app) = horizon_client::android::APP.get().cloned() else { return Outcome::Quit };
    let done: Rc<RefCell<Option<Outcome>>> = Rc::default();
    // Back from a game, the window can still be busy for a moment ("out of memory" from EGL
    // while the game's surface goes): the launcher tries again before giving up.
    // A Mali phone took more than a second to let the game's Vulkan swapchain go (build 5): up
    // to about 10 s now, before giving up.
    let mut result = Ok(());
    for attempt in 0..20 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(if attempt < 5 { 250 } else { 600 }));
        }
        let options = eframe::NativeOptions { android_app: Some(app.clone()), run_and_return: true, ..Default::default() };
        let player = player.to_owned();
        let outcome = done.clone();
        result = eframe::run_native(
            "YOUlauncher",
            options,
            Box::new(move |cc| {
                let launcher = Launcher::new(&cc.egui_ctx, paths, &player);
                Ok(Box::new(App { launcher, done: outcome, closing: false, loading: None }))
            }),
        );
        release_egl();
        match &result {
            Err(e) if done.borrow().is_none() => log!("launcher: attempt {}: {e}", attempt + 1),
            _ => {
                if attempt > 0 {
                    log!("launcher: shown at attempt {}", attempt + 1);
                }
                break;
            }
        }
    }
    if let Err(e) = result {
        log!("launcher: {e}");
        // Without the launcher, the game straight away once Minecraft is verified, but only at
        // the app's start: back from a game, starting it again looked like the game frozen
        // ("Quitter le jeu", build 5); the app closes instead, and opens on the launcher.
        if !*GAME_PLAYED.lock().unwrap_or_else(|e| e.into_inner())
            && Saved::load().is_some_and(|s| s.minecraft.is_some())
            && paths.resources_ready()
        {
            return Outcome::Play(Session::load(), Vec::new());
        }
        return Outcome::Quit;
    }
    done.borrow_mut().take().unwrap_or(Outcome::Quit)
}

/// The PC launcher's letters: Segoe UI there, the engine's Geist here (horizon-theme, under the SIL
/// Open Font License), regular and semibold for theme.rs's "bold" family; egui's own fonts after
/// them for the symbols Geist lacks (▶ …).
fn fonts(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions, FontFamily};
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("geist".into(), FontData::from_static(horizon_theme::fonts::GEIST_REGULAR).into());
    fonts.font_data.insert("geist-semibold".into(), FontData::from_static(horizon_theme::fonts::GEIST_SEMIBOLD).into());
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "geist".into());
    let mut bold = vec!["geist-semibold".to_owned()];
    bold.extend(proportional.iter().skip(1).cloned());
    fonts.families.insert(FontFamily::Name("bold".into()), bold);
    // Symbols Geist lacks (✓ ▾ ▶ …), from the phone's own fonts, last in every family so
    // letters keep Geist: the PC takes the same from Windows' Segoe UI Symbol.
    for (i, file) in ["NotoSansSymbols-Regular-Subsetted2.ttf", "NotoSansSymbols-Regular-Subsetted.ttf", "NotoSansSymbols2-Regular.ttf"].iter().enumerate() {
        if let Ok(bytes) = std::fs::read(std::path::Path::new("/system/fonts").join(file)) {
            let name = format!("system-symbols-{i}");
            fonts.font_data.insert(name.clone(), FontData::from_owned(bytes).into());
            for family in fonts.families.values_mut() {
                family.push(name.clone());
            }
        }
    }
    ctx.set_fonts(fonts);
}

impl Launcher {
    fn new(ctx: &egui::Context, paths: &'static Paths, player: &str) -> Self {
        let game_dir_now = paths.game_dir();
        let game_dir = game_dir_now.as_path();
        let saved = Saved::load();
        let first = saved.is_none();
        let mut saved = saved.unwrap_or(Saved {
            seen_build: 0,
            quality: Quality::Balanced,
            light: false,
            last_played: 0,
            play_secs: 0,
            minecraft: None,
            setup_done: false,
            offline: false,
            tutorial_done: false,
        });
        if first {
            if let Err(e) = saved.quality.apply(game_dir) {
                log!("launcher: quality: {e}");
            }
        }
        let news = saved.seen_build < BUILD;
        let tutorial_done = saved.tutorial_done;
        saved.seen_build = BUILD;
        saved.save();
        let setup = !saved.setup_done;
        let resources_ready = paths.resources_ready();
        log!(
            "launcher: build {BUILD}{}{}{}{}, {}",
            if news { ", news" } else { "" },
            if setup { ", first start" } else { "" },
            if saved.minecraft.is_none() { ", Minecraft not verified" } else { "" },
            if resources_ready { "" } else { ", no resources" },
            match Session::load() {
                Some(session) => format!("Microsoft session ({} h left)", session.hours_left()),
                None => "no Microsoft session (offline servers only)".to_owned(),
            }
        );

        theme::apply(ctx, saved.light);
        fonts(ctx);
        ctx.style_mut(|style| {
            style.spacing.scroll.bar_width = 6.0;
            // Fingers: a scroll follows the finger, a tap is a click.
            style.interaction.selectable_labels = false;
        });
        ctx.options_mut(|o| o.input_options.max_click_dist = 18.0);
        scale(ctx);
        let logo = load_logo(ctx);
        let mut launcher = Launcher {
            page: Page::Home,
            page_since: 0.0,
            saved,
            paths,
            game_dir: game_dir.to_owned(),
            player: player.to_owned(),
            session: Session::load(),
            receiver: None,
            message: None,
            news: library::changelog(NEWS),
            news_open: news && !setup && tutorial_done,
            mc_feed: mcnews::Feed::start("YOUlauncher-Android", ctx.clone()),
            mc_news: Vec::new(),
            // The tutorial: once, after the setup (setup_end), else now for who never saw it.
            tutorial: (!setup && !tutorial_done).then_some(0),
            setup: setup.then_some(0),
            news_scroll: 0.0,
            confirm: None,
            viewer: None,
            toasts: Vec::new(),
            library: library::Library::new(game_dir),
            worlds_tab: pages::WorldsTab::Worlds,
            outcome: None,
            logo,
            focus_main: false,
            pad: false,
            last_focus: None,
            face: None,
            updater: crate::update::Updater::new(),
            update_told: false,
            play_refused: false,
            exchange: None,
            exchange_log: Vec::new(),
            resources_ready,
            form: None,
            switch: None,
            keyboard: false,
            keyboard_px: 0.0,
            keyboard_asked: 0,
            files_moving: None,
            files_asked: false,
            files_check: 0.0,
        };
        launcher.updater.check();
        // "All files access" given (here or from the game's folder buttons): the worlds and packs
        // go to the visible folder now.
        if crate::files::move_waits(&paths.root) {
            launcher.start_files_move();
        }
        launcher.face = std::fs::read(skin_path()).ok().and_then(|png| face_texture(ctx, &png));
        launcher
    }

    fn frame(&mut self, ctx: &egui::Context, input: &Input) {
        let now = ctx.input(|i| i.time);
        if !self.update_told {
            if let crate::update::State::Available { name, .. } = self.updater.state() {
                self.update_told = true;
                if self.updater.required() {
                    self.toast(trf("Mise à jour obligatoire : {}. Paramètres > Mettre à jour.", &[&name]), false, now);
                    self.go(Page::Settings, now);
                } else {
                    self.toast(trf("Nouvelle {} disponible : Paramètres > Mettre à jour.", &[&name]), true, now);
                }
            }
        }
        if std::mem::take(&mut self.play_refused) {
            self.toast(tr("Mise à jour obligatoire : installe-la dans Paramètres, puis relance YOUlauncher.").to_owned(), false, now);
            self.go(Page::Settings, now);
        }
        self.poll_receiver(ctx, now);
        self.poll_files(ctx, now);
        self.library.poll(ctx);
        if let Some(entries) = self.mc_feed.take() {
            self.mc_news = entries
                .into_iter()
                .enumerate()
                .map(|(i, e)| NewsCard {
                    picture: e.picture.map(|p| ctx.load_texture(format!("mc-news-{i}"), p, egui::TextureOptions::LINEAR)),
                    title: e.title,
                    kind: e.kind,
                    day: e.day,
                })
                .collect();
        }
        self.buttons(ctx, input, now);

        self.rail(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG()).inner_margin(egui::Margin { left: 30, right: 22, top: 24, bottom: 0 }))
            .show(ctx, |ui| {
                let t = ((now - self.page_since) as f32 / ui.style().animation_time.max(0.001) / 1.4).clamp(0.0, 1.0);
                if t < 1.0 {
                    ctx.request_repaint();
                }
                ui.set_opacity(0.25 + 0.75 * t);
                ui.add_space((1.0 - t) * 10.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(self.page).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 8.0);
                    match self.page {
                        Page::Home => pages::home(self, ui),
                        Page::Play => pages::play(self, ui),
                        Page::Servers => pages::servers(self, ui),
                        Page::Worlds => pages::worlds(self, ui),
                        Page::Accounts => pages::accounts(self, ui),
                        Page::Settings => pages::settings(self, ui),
                    }
                    ui.add_space(24.0);
                });
            });
        if self.setup.is_some() {
            pages::setup_window(self, ctx);
        } else if self.tutorial.is_some() {
            pages::tutorial_window(self, ctx);
        } else if self.news_open {
            pages::news_window(self, ctx);
        }
        if self.viewer.is_some() {
            pages::viewer_window(self, ctx);
        }
        if self.exchange.is_some() && self.setup.is_none() {
            pages::exchange_window(self, ctx);
        }
        if self.switch.is_some() {
            pages::switch_window(self, ctx);
        }
        if self.form.is_some() {
            pages::form_window(self, ctx);
        }
        if self.confirm.is_some() {
            pages::confirm_window(self, ctx);
        }
        self.show_toasts(ctx, now);
        // The exchange and the PC's session wait on the network: look again soon.
        if self.receiver.is_some() || self.exchange.is_some() || self.switch.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    /// Android's keyboard while a text field has the focus (winit does not show it).
    fn soft_keyboard(&mut self, ctx: &egui::Context) {
        let wanted = ctx.wants_keyboard_input();
        if wanted == self.keyboard {
            return;
        }
        self.keyboard = wanted;
        if let Some(app) = horizon_client::android::APP.get() {
            if wanted {
                app.show_soft_input(true);
            } else {
                app.hide_soft_input(true);
            }
        }
    }

    /// Android's Back: closes the window on top, else goes to Accueil, else asks to quit.
    fn buttons(&mut self, _ctx: &egui::Context, input: &Input, now: f64) {
        self.news_scroll = 0.0;
        if !input.b {
            return;
        }
        if self.confirm.take().is_some() {
            return;
        }
        if self.form.take().is_some() {
            return;
        }
        if self.viewer.take().is_some() {
            return;
        }
        if self.switch.as_ref().is_some_and(|s| !s.busy()) {
            self.close_switch();
            return;
        }
        if self.exchange.is_some() && self.setup.is_none() {
            self.close_exchange();
            return;
        }
        if self.news_open {
            self.news_open = false;
            return;
        }
        if let Some(step) = self.setup {
            if step > 0 {
                self.setup = Some(step - 1);
            }
            return;
        }
        if self.page != Page::Home {
            self.go(Page::Home, now);
        } else {
            self.ask(tr("Quitter YOUlauncher ?"), tr("L'application se ferme. Tes mondes restent sur le téléphone."), tr("Quitter"), Action::Quit);
        }
    }

    fn go(&mut self, page: Page, now: f64) {
        if self.page != page {
            self.page = page;
            self.page_since = now;
            if matches!(page, Page::Servers | Page::Worlds) {
                self.library.refresh();
            }
        }
    }

    /// Moves the game's files to the visible folder on a thread of its own (a big world takes a
    /// while); [`Self::poll_files`] takes the answer.
    fn start_files_move(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        let root = self.paths.root.clone();
        let spawned = std::thread::Builder::new().name("files move".into()).spawn(move || {
            let _ = tx.send(crate::files::move_to_visible(&root));
        });
        match spawned {
            Ok(_) => self.files_moving = Some(rx),
            Err(e) => log!("launcher: files move: {e}"),
        }
    }

    /// Opens Android's "All files access" page for this app; the launcher then watches for it.
    pub fn ask_files_access(&mut self, now: f64) {
        match crate::files::ask_access() {
            Ok(()) => {
                self.files_asked = true;
                self.files_check = now + 1.0;
            }
            Err(e) => self.toast(trf("Réglage introuvable : {}", &[&e]), false, now),
        }
    }

    /// The files' move: its end, or whether the player just gave the access it waits for.
    fn poll_files(&mut self, ctx: &egui::Context, now: f64) {
        if let Some(rx) = &self.files_moving {
            match rx.try_recv() {
                Ok(Ok(dir)) => {
                    self.files_moving = None;
                    self.library = library::Library::new(&dir);
                    self.game_dir = dir;
                    self.toast(tr("Tes mondes et packs sont maintenant dans le dossier YOUlauncher du téléphone.").to_owned(), true, now);
                }
                Ok(Err(e)) => {
                    self.files_moving = None;
                    self.toast(trf("Déplacement impossible, tes fichiers restent où ils étaient : {}", &[&e]), false, now);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.files_moving = None,
            }
            return;
        }
        if self.files_asked {
            if now >= self.files_check {
                self.files_check = now + 1.0;
                if !crate::files::needs_access() {
                    self.files_asked = false;
                    if crate::files::move_waits(&self.paths.root) {
                        self.toast(tr("Déplacement de tes mondes et packs vers le dossier YOUlauncher…").to_owned(), true, now);
                        self.start_files_move();
                    } else {
                        let dir = self.paths.game_dir();
                        if dir != self.game_dir {
                            self.library = library::Library::new(&dir);
                            self.game_dir = dir;
                        }
                    }
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
    }

    /// The game's files are in the visible `YOUlauncher` folder.
    pub fn files_visible(&self) -> bool {
        self.game_dir == crate::files::visible_dir(&self.paths.root)
    }

    /// The game's files are being moved (Jouer waits for it).
    pub fn files_moving(&self) -> bool {
        self.files_moving.is_some()
    }

    /// The game, with `args` (a world or a server), once Minecraft is verified (else the setup's
    /// Minecraft step) and its resources are on the phone (else the setup's resources step), and
    /// not while its files move.
    fn play(&mut self, args: Vec<String>) {
        // A required update (release.ps1 -Obligatoire): installed and YOUlauncher restarted first.
        if self.updater.required() {
            self.play_refused = true;
            return;
        }
        if self.files_moving.is_some() {
            return;
        }
        if self.saved.minecraft.is_none() {
            self.setup = Some(pages::SETUP_MINECRAFT);
            return;
        }
        self.resources_ready = self.paths.resources_ready();
        if !self.resources_ready {
            self.setup = Some(pages::SETUP_RESOURCES);
            return;
        }
        self.receiver = None;
        self.exchange = None;
        self.switch = None;
        self.saved.last_played = now_unix();
        self.saved.save();
        *PLAYING_SINCE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        log!("launcher: play {args:?}");
        self.outcome = Some(Outcome::Play(self.active_session().cloned(), args));
    }

    /// Waits for the PC's packs, worlds and the game's resources (transfer.rs), in a window.
    pub fn open_exchange(&mut self, now: f64) {
        self.receiver = None;
        let packs = self.game_dir.join("resourcepacks");
        let saves = self.game_dir.join("saves");
        match crate::transfer::Exchange::start(packs, saves, Some(self.paths.resources.clone())) {
            Ok(exchange) if exchange.address.is_unspecified() => {
                let text = tr("Le téléphone n'est pas connecté au Wi-Fi.").to_owned();
                self.exchange_log.push((text.clone(), false));
                self.toast(text, false, now);
            }
            Ok(exchange) => {
                self.exchange_log.clear();
                self.exchange = Some(exchange);
            }
            Err(e) => {
                let text = trf("Échange impossible : {}", &[&e]);
                self.exchange_log.push((text.clone(), false));
                self.toast(text, false, now);
            }
        }
    }

    /// Stops waiting for the PC; the worlds it sent show in the list.
    pub fn close_exchange(&mut self) {
        self.exchange = None;
        self.library.refresh();
        self.resources_ready = self.paths.resources_ready();
    }

    /// Connects to a Switch's "Échanger avec le PC" window and lists its worlds.
    pub fn open_switch(&mut self, address: String, code: String) {
        let link = crate::switch_link::Link::new(address, code);
        link.list();
        self.switch = Some(link);
    }

    pub fn close_switch(&mut self) {
        self.switch = None;
        self.library.refresh();
    }

    /// Waits for the PC: the proof of Minecraft (the setup) or the account's session (Comptes).
    fn receive(&mut self, wanted: Wanted) {
        self.receiver = None;
        match Receiver::start(wanted) {
            Ok(r) if r.address.is_unspecified() => self.message = Some((tr("Le téléphone n'est pas connecté au Wi-Fi.").to_owned(), false)),
            Ok(r) => {
                self.message = None;
                self.receiver = Some(r);
            }
            Err(e) => self.message = Some((e, false)),
        }
    }

    /// The setup's next step, or its end; not past the Minecraft step before the PC answered.
    fn setup_next(&mut self, step: usize) {
        if step == pages::SETUP_MINECRAFT && self.saved.minecraft.is_none() {
            return;
        }
        if step == pages::SETUP_RESOURCES {
            self.exchange = None;
        }
        if step + 1 >= pages::SETUP_STEPS {
            self.setup_end();
        } else {
            self.setup = Some(step + 1);
        }
    }

    /// The setup is over (finished or put off): it does not open by itself again.
    /// The tutorial is over (finished or skipped): it opens again only from Paramètres.
    pub fn tutorial_end(&mut self) {
        self.tutorial = None;
        self.saved.tutorial_done = true;
        self.saved.save();
        self.focus_main = true;
    }

    fn setup_end(&mut self) {
        self.setup = None;
        self.saved.setup_done = true;
        if !self.saved.tutorial_done {
            self.tutorial = Some(0);
        }
        self.saved.save();
        if self.receiver.as_ref().is_some_and(|r| r.wanted == Wanted::Minecraft) {
            self.receiver = None;
        }
        self.exchange = None;
        self.message = None;
    }

    fn set_light(&mut self, ctx: &egui::Context, light: bool) {
        if light != self.saved.light {
            self.saved.light = light;
            self.saved.save();
            theme::apply(ctx, light);
            fonts(ctx);
            ctx.style_mut(|style| style.spacing.scroll.bar_width = 6.0);
        }
    }

    /// The picture's quality, written into the game's options at once.
    fn set_quality(&mut self, quality: Quality, now: f64) {
        if quality == self.saved.quality {
            return;
        }
        match quality.apply(&self.game_dir) {
            Ok(()) => {
                self.saved.quality = quality;
                self.saved.save();
            }
            Err(e) => self.toast(trf("Qualité non changée : {}", &[&e]), false, now),
        }
    }

    fn ask(&mut self, title: &str, text: &str, yes: &str, action: Action) {
        self.confirm = Some(Confirm { title: title.to_owned(), text: text.to_owned(), yes: yes.to_owned(), action });
    }

    fn act(&mut self, action: Action, now: f64) {
        match action {
            Action::RemoveServer { name, ip } => match self.library.remove_server(&name, &ip) {
                Ok(()) => self.toast(trf("« {} » est retiré de tes serveurs.", &[&name]), true, now),
                Err(e) => self.toast(trf("Serveur non retiré : {}", &[&e]), false, now),
            },
            Action::ForgetSession => {
                crate::session::forget();
                self.session = None;
                self.toast(tr("Session oubliée : le compte Microsoft est déconnecté du téléphone.").to_owned(), true, now);
            }
            Action::Quit => {
                self.receiver = None;
                self.outcome = Some(Outcome::Quit);
            }
        }
    }

    pub fn toast(&mut self, text: String, good: bool, now: f64) {
        self.toasts.push(Toast { text, good, until: now + 4.0 });
    }

    fn show_toasts(&mut self, ctx: &egui::Context, now: f64) {
        self.toasts.retain(|t| t.until > now);
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint();
        egui::Area::new(egui::Id::new("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-22.0, -20.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                for t in &self.toasts {
                    theme::card().inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
                        ui.set_max_width(360.0);
                        ui.horizontal(|ui| {
                            theme::dot(ui, if t.good { theme::SUCCESS() } else { theme::WARNING() });
                            ui.add(egui::Label::new(&t.text).wrap());
                        });
                    });
                    ui.add_space(6.0);
                }
            });
    }

    /// Kept from the Switch's pad: a page's main button took the focus (not on the phone).
    fn main_button(&mut self, _response: &egui::Response) {}

    fn poll_receiver(&mut self, ctx: &egui::Context, now: f64) {
        let Some(receiver) = &mut self.receiver else { return };
        let received = receiver.poll();
        // The skin that came with it: the heads show the player's face from now on.
        if let Some(png) = receiver.skin.take().and_then(|text| library::base64(&text)) {
            if let Some(face) = face_texture(ctx, &png) {
                if let Err(e) = std::fs::write(skin_path(), &png) {
                    log!("launcher: {}: {e}", skin_path().display());
                }
                self.face = Some(face);
            }
        }
        match received {
            Received::Nothing => {}
            Received::Session(session) => {
                self.message = Some((trf("Session de {} reçue : serveurs en ligne ouverts.", &[&session.name]), true));
                self.toast(trf("Compte Microsoft {} sur le téléphone.", &[&session.name]), true, now);
                self.session = Some(session);
                // A session just sent is for playing with it.
                self.saved.offline = false;
                self.saved.save();
                self.receiver = None;
            }
            Received::Verified(proof) => {
                let who = proof.profile.clone();
                log!("launcher: Minecraft verified ({} versions)", proof.versions);
                self.saved.minecraft = Some(who);
                self.saved.save();
                self.message = None;
                self.receiver = None;
                self.toast(tr("Minecraft Java Edition vérifié sur ton PC.").to_owned(), true, now);
                if self.setup == Some(pages::SETUP_MINECRAFT) {
                    self.setup = Some(pages::SETUP_MINECRAFT + 1);
                }
            }
            Received::Refused(why) => self.message = Some((trf("Refusé : {}.", &[&why]), false)),
            Received::GaveUp => {
                self.message = Some((tr("Trop de codes faux : réessaie.").to_owned(), false));
                self.receiver = None;
            }
        }
    }

    /// The narrow bar on the left, as the PC's (app.rs `rail`): the logo, one icon per page, and at
    /// the bottom the news, Paramètres and the account.
    fn rail(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        egui::SidePanel::left("nav")
            .exact_width(RAIL)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(theme::SIDEBAR())
                    .inner_margin(egui::Margin { left: 0, right: 0, top: 14, bottom: 14 })
                    .stroke(egui::Stroke::new(1.0_f32, theme::BORDER())),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(46.0), egui::Sense::click());
                    ui.painter().image(self.logo.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    if self.tip(&resp, &format!("YOUlauncher Android · {}", release_name())).clicked() {
                        self.go(Page::Home, now);
                    }
                    ui.add_space(10.0);
                    let (line, _) = ui.allocate_exact_size(vec2(36.0, 1.0), egui::Sense::hover());
                    ui.painter().rect_filled(line, 0.0, theme::BORDER());
                    ui.add_space(10.0);
                    let nav = [
                        (Page::Home, tr("Accueil"), crate::icons::Icon::Home),
                        (Page::Play, tr("Jouer"), crate::icons::Icon::Play),
                        (Page::Servers, tr("Serveurs"), crate::icons::Icon::Servers),
                        (Page::Worlds, tr("Captures et mondes"), crate::icons::Icon::Worlds),
                    ];
                    for (page, label, icon) in nav {
                        if self.rail_item(ui, icon, label, page == self.page, None).clicked() {
                            self.go(page, now);
                        }
                    }
                });
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(40.0), egui::Sense::click());
                    pages::head(ui, rect.shrink(2.0), self.shown_name(), self.shown_face());
                    if self.page == Page::Accounts {
                        ui.painter().rect_stroke(rect, egui::CornerRadius::same(10), egui::Stroke::new(2.0_f32, theme::ACCENT()), egui::StrokeKind::Inside);
                    }
                    let (status, kind) = if self.active_session().is_some() { (theme::SUCCESS(), tr("Microsoft")) } else { (theme::WARNING(), tr("Hors ligne")) };
                    ui.painter().circle_filled(rect.right_bottom() - egui::Vec2::splat(3.0), 6.0, theme::SIDEBAR());
                    ui.painter().circle_filled(rect.right_bottom() - egui::Vec2::splat(3.0), 4.0, status);
                    let tip = format!("{} · {kind}", self.shown_name());
                    if self.tip(&resp, &tip).clicked() {
                        self.go(Page::Accounts, now);
                    }
                    ui.add_space(8.0);
                    if self.rail_item(ui, crate::icons::Icon::Settings, tr("Paramètres"), self.page == Page::Settings, None).clicked() {
                        self.go(Page::Settings, now);
                    }
                    let badge = matches!(self.updater.state(), crate::update::State::Available { .. }).then(|| (String::new(), theme::SUCCESS()));
                    if self.rail_item(ui, crate::icons::Icon::Bell, tr("Nouveautés"), self.news_open, badge).clicked() {
                        self.news_open = true;
                    }
                });
            });
    }

    /// One icon of the rail (app.rs `rail_item`): a rounded square, filled with the accent when
    /// its page is open.
    fn rail_item(&self, ui: &mut egui::Ui, icon: crate::icons::Icon, label: &str, active: bool, badge: Option<(String, Color32)>) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(RAIL, 52.0), egui::Sense::click());
        let square = Rect::from_center_size(rect.center(), egui::Vec2::splat(44.0));
        let hover = ui.ctx().animate_bool(resp.id, resp.is_pointer_button_down_on() && !active);
        let on = ui.ctx().animate_bool(resp.id.with("on"), active);
        if on > 0.0 {
            ui.painter().rect_filled(square, egui::CornerRadius::same(12), theme::ACCENT().gamma_multiply(0.16 * on));
            let bar = Rect::from_min_size(Pos2::new(rect.left(), square.top() + 10.0), vec2(3.0, square.height() - 20.0));
            theme::gradient_rect(ui.painter(), bar, theme::ACCENT(), theme::ACCENT2(), egui::CornerRadius::same(2));
        }
        if hover > 0.0 {
            ui.painter().rect_filled(square, egui::CornerRadius::same(12), theme::veil((10.0 * hover) as u8));
        }
        let color = if active { theme::ACCENT() } else { theme::lerp_color(theme::MUTED(), theme::TEXT(), hover) };
        crate::icons::paint(ui.painter(), Rect::from_center_size(square.center(), egui::Vec2::splat(21.0)), icon, color);
        if let Some((text, color)) = badge {
            let c = square.right_top() + vec2(-6.0, 7.0);
            if text.is_empty() {
                ui.painter().circle_filled(c, 5.0, color);
            } else {
                ui.painter().circle_filled(c, 8.0, color);
                ui.painter().text(c, egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(10.0), Color32::WHITE);
            }
        }
        self.tip(&resp, label)
    }

    /// The PC's hover text: on a phone, shown while the finger holds the button.
    fn tip(&self, resp: &egui::Response, text: &str) -> egui::Response {
        resp.clone().on_hover_text(text)
    }

    /// The name the player plays under: the session's, else the offline one.
    fn shown_name(&self) -> &str {
        self.active_session().map_or(self.player.as_str(), |s| s.name.as_str())
    }

    /// The session the game gets: none while the offline profile is chosen (Comptes).
    pub fn active_session(&self) -> Option<&Session> {
        self.session.as_ref().filter(|_| !self.saved.offline)
    }

    /// The skin's face, only for the Microsoft account it belongs to: offline, the initial.
    pub fn shown_face(&self) -> Option<&egui::TextureHandle> {
        self.face.as_ref().filter(|_| self.active_session().is_some())
    }

    /// Plays with the Microsoft session (kept) or the offline profile, without forgetting either.
    pub fn use_offline(&mut self, offline: bool, now: f64) {
        self.saved.offline = offline;
        self.saved.save();
        let text = if offline { trf("Tu joues hors ligne sous le nom {}.", &[&self.player]) } else { trf("Tu joues avec le compte Microsoft {}.", &[&self.shown_name()]) };
        self.toast(text, true, now);
    }
}

fn load_logo(ctx: &egui::Context) -> egui::TextureHandle {
    let image = library::decode_png(LOGO, 256).unwrap_or_else(|| egui::ColorImage::new([1, 1], Color32::TRANSPARENT));
    ctx.load_texture("logo", image, library::SMOOTH)
}

/// A Minecraft news card on the home (pages.rs `minecraft_news`), its picture a texture.
pub struct NewsCard {
    pub title: String,
    pub kind: String,
    pub day: String,
    pub picture: Option<egui::TextureHandle>,
}
