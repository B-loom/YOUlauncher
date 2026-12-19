//! YOUlauncher's launcher on the Switch, before the game: the PC launcher's own look (1.0.2) and
//! pages, drawn with its theme.rs and icons.rs (`crate::theme`, `crate::icons`) through egui on the
//! console's OpenGL ES (egui_glow). The rail on the left (Accueil, Jouer, Serveurs, Captures et
//! mondes; the account, Paramètres and the news at the bottom), the banner with the big JOUER
//! button, the instance, the servers of servers.dat with their status, the worlds of saves/ and the
//! screenshots, the account (the PC's session, session.rs) and the picture's quality (quality.rs).
//! The PC's Versions, Mods and Téléchargements pages have no place on the console: it has one
//! instance, prepared on the PC.
//!
//! Played with the Joy-Con as the console's own menus are (egui's keyboard focus): the D-pad or
//! the left stick moves between the buttons, A presses, B goes back (closes a window, then to
//! Accueil), L and R change pages, + plays, − quits. The touch screen works as the PC's mouse.

mod library;
mod mcnews;
mod pages;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use egui::{Color32, Event, Key, Pos2, Rect, vec2};
use nx_sys as nx;
use serde_json::json;

use super::gfx::Gfx;
use super::i18n::{tr, trf};
use super::quality::Quality;
use super::session::{Received, Receiver, Session, Wanted};
use crate::log;
use crate::theme;

/// `switch/CHANGELOG.md`, the development builds' log, as build.rs found it (`## Build 0` without it).
const CHANGELOG: &str = include_str!(concat!(env!("OUT_DIR"), "/CHANGELOG.md"));
/// This build of the homebrew: the number of `switch/CHANGELOG.md`'s first `## Build <n>` section,
/// so that a new build's news and number come together (0 without that file).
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
    panic!("switch/CHANGELOG.md has no `## Build <n>` section")
}
/// The public version of a release build (`switch\build.ps1 -Version 1.0.0`); `None` for a
/// development build, which [`BUILD`] names. Build numbers stay out of the published homebrew.
pub const VERSION: Option<&str> = option_env!("YOULAUNCHER_SWITCH_VERSION");
/// The news the launcher shows: a release's `switch/NOUVEAUTES.md`, a development build's
/// `switch/CHANGELOG.md`.
const NEWS: &str = match VERSION {
    Some(_) => include_str!("../../../../../NOUVEAUTES.md"),
    None => CHANGELOG,
};
/// What this homebrew is called on screen: "version 1.0.0", or "build 55" for a development build.
pub fn release_name() -> String {
    match VERSION {
        Some(version) => trf("version {}", &[&version]),
        None => trf("build {}", &[&BUILD]),
    }
}
const LOGO: &[u8] = include_bytes!("../../../../../../assets/icons/youlauncher-256.png");
/// The launcher's height in points on either screen (720p in hand, 1080p on the TV): the PC
/// launcher's sizes then read as on a 1138x640 window, the letters sharp at the screen's own
/// resolution.
const POINTS_HIGH: f32 = 640.0;
/// The PC launcher's rail (crates/app/src/app.rs).
const RAIL: f32 = 78.0;

pub enum Outcome {
    /// The game, with the player's Microsoft session if there is one, and its launch options: a
    /// world or a server to open at once (`--quickPlaySingleplayer`, `--quickPlayMultiplayer`).
    Play(Option<Session>, Vec<String>),
    /// The game started while the launcher showed its loading screen: its main thread.
    Started(std::thread::JoinHandle<()>),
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

impl Page {
    /// The pages L and R go through, in the rail's order.
    const CYCLE: [Page; 6] = [Page::Home, Page::Play, Page::Servers, Page::Worlds, Page::Accounts, Page::Settings];
}

/// What the launcher keeps between starts: `sdmc:/switch/YOUlauncher/launcher.json`.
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

/// The proof that the PC showed Minecraft for `profile`, tied to this console (its serial number):
/// launcher.json's `minecraft_proof`. Build 45 asks again once: earlier builds kept no proof.
fn proof(profile: &str) -> String {
    use sha2::{Digest, Sha256};
    static SERIAL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let serial = SERIAL.get_or_init(|| nx::serial_number().unwrap_or_default());
    let digest = Sha256::new()
        .chain_update(b"YOUlauncher Switch: Minecraft Java Edition on the player's PC\0")
        .chain_update(serial.as_bytes())
        .chain_update(b"\0")
        .chain_update(profile.as_bytes())
        .finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn skin_path() -> PathBuf {
    Path::new(super::DATA_DIR).join("skin.png")
}

/// A skin's face as a texture, its pixels kept square (nearest).
fn face_texture(ctx: &egui::Context, png: &[u8]) -> Option<egui::TextureHandle> {
    let face = library::skin_face(png)?;
    Some(ctx.load_texture("skin face", face, egui::TextureOptions::NEAREST))
}

/// The quality the launcher's Paramètres chose ("Équilibré" before any choice).
pub fn saved_quality() -> Quality {
    Saved::load().map_or(Quality::Balanced, |saved| saved.quality)
}

fn saved_path() -> PathBuf {
    Path::new(super::DATA_DIR).join("launcher.json")
}

impl Saved {
    /// None before the first start of a build with the launcher.
    fn load() -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(saved_path()).ok()?).ok()?;
        Some(Self {
            seen_build: value["seen_build"].as_u64().unwrap_or(0) as u32,
            quality: value["quality"].as_str().and_then(Quality::from_key).unwrap_or(Quality::Balanced),
            light: value["light_theme"].as_bool().unwrap_or(false),
            last_played: value["last_played"].as_i64().unwrap_or(0),
            play_secs: value["play_secs"].as_u64().unwrap_or(0),
            // Only with its proof, made on this console for this profile: copied from another
            // console or written by hand, it does not count.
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

/// The game has ended (back to the launcher, or log.rs's last `atexit` function): its time joins
/// the time played that Jouer shows.
pub fn game_ended() {
    let Some(since) = PLAYING_SINCE.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    if let Some(mut saved) = Saved::load() {
        saved.play_secs += since.elapsed().as_secs();
        saved.save();
    }
}

fn now_unix() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The Joy-Con this frame: presses, and the directions repeating while held.
#[derive(Default)]
struct Input {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    a: bool,
    b: bool,
    l: bool,
    r: bool,
    plus: bool,
    minus: bool,
}

impl Input {
    fn any(&self) -> bool {
        self.up || self.down || self.left || self.right || self.a || self.b || self.l || self.r || self.plus || self.minus
    }
}

/// A question before something that cannot be undone, answered with A or B.
struct Confirm {
    title: String,
    text: String,
    yes: String,
    action: Action,
    /// The button the pad is on: 0 Annuler, 1 the action.
    focus: usize,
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

struct Launcher {
    page: Page,
    /// egui's time when the page opened: its fade-in.
    page_since: f64,
    saved: Saved,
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
    /// Started in applet mode (the Homebrew Menu opened from the Album): too little memory for
    /// the game, so the launcher only says how to start it in full (pages.rs `applet_window`).
    applet: bool,
    /// The first start's setup (pages.rs `setup_window`), as the PC's: its step.
    setup: Option<usize>,
    /// The news window's scroll this frame (up and down).
    news_scroll: f32,
    confirm: Option<Confirm>,
    /// A screenshot shown over the page: its place in the list and its picture.
    viewer: Option<(usize, egui::TextureHandle)>,
    toasts: Vec<Toast>,
    library: library::Library,
    worlds_tab: pages::WorldsTab,
    outcome: Option<Outcome>,
    logo: egui::TextureHandle,
    /// The page's main button takes the pad's focus (a page just opened).
    focus_main: bool,
    /// The pad moved last (the focus shows), not a finger.
    pad: bool,
    /// The widget the focus was on last frame: a new one scrolls into view.
    last_focus: Option<egui::Id>,
    /// The game starting, and egui's time when Jouer was pressed: the loading screen shows until
    /// the game takes the screen.
    starting: Option<(std::thread::JoinHandle<()>, f64)>,
    /// The game starting without a usable `horizon-data.bin`: it reads the resources' files one by
    /// one, several minutes on the SD card (the loading screen says so).
    pub slow_start: bool,
    /// The player's skin face (skin.png, which the PC sent with its proof or the session).
    face: Option<egui::TextureHandle>,
    /// Updates from GitHub's releases (update.rs), looked for once at start.
    pub updater: super::update::Updater,
    /// A newer build was already told in a toast.
    update_told: bool,
    /// Jouer was pressed while a required update waits (frame tells it, with the time).
    play_refused: bool,
    /// Waiting for the PC's packs and worlds (transfer.rs), while its window is open.
    pub exchange: Option<super::transfer::Exchange>,
    /// What the exchange did, newest last.
    pub exchange_log: Vec<(String, bool)>,
}

/// Shows the launcher until the player plays or quits. The game's folder already holds its first
/// settings (`game::prepare`).
/// Whether the resources' `horizon-data.bin` is one the game uses (horizon-core's prepared_files.rs,
/// as on the Switch): its header, then the copy of `horizon-resources.json` it was written from,
/// the same as the folder's. Without it, the game reads about 22,000 files one by one.
fn data_file_ready(resources: &std::path::Path) -> bool {
    use std::io::Read;
    let check = || -> std::io::Result<bool> {
        let mut file = std::fs::File::open(resources.join("horizon-data.bin"))?;
        let mut header = [0u8; 40];
        file.read_exact(&mut header)?;
        let u64_at = |at: usize| u64::from_le_bytes(header[at..at + 8].try_into().unwrap());
        if &header[..8] != b"HZDATA\0\0" || u32::from_le_bytes(header[8..12].try_into().unwrap()) != 2 {
            return Ok(false);
        }
        let (root_len, source_len) = (u64_at(16), u64_at(24));
        let mut skip = vec![0u8; root_len.next_multiple_of(8) as usize];
        file.read_exact(&mut skip)?;
        let mut source = vec![0u8; source_len as usize];
        file.read_exact(&mut source)?;
        Ok(source == std::fs::read(resources.join("horizon-resources.json"))?)
    };
    check().unwrap_or(false)
}

pub fn run(paths: &super::game::Paths, player: &str) -> Outcome {
    let game_dir = paths.game_dir.as_path();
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
        // Build 42's 60 images/s, over the settings of earlier builds.
        if let Err(e) = saved.quality.apply(game_dir) {
            log!("launcher: quality: {e}");
        }
    }
    let news = saved.seen_build < BUILD;
    saved.seen_build = BUILD;
    saved.save();

    let docked = unsafe { nx::appletGetOperationMode() } == nx::AppletOperationMode_Console;
    let (width, height) = if docked { (1920, 1080) } else { (1280, 720) };
    let gfx = match Gfx::new(width, height) {
        Ok(gfx) => gfx,
        Err(e) if saved.minecraft.is_some() => {
            log!("launcher: graphics: {e}; the game directly");
            return Outcome::Play(Session::load(), Vec::new());
        },
        Err(e) => {
            log!("launcher: graphics: {e}; Minecraft not verified yet, nothing to play");
            return Outcome::Quit;
        },
    };
    // Back from the game the window may keep the game's frame: the launcher draws in that.
    let (width, height) = if gfx.width > 0 && gfx.height > 0 { (gfx.width, gfx.height) } else { (width, height) };
    let gl = Arc::new(unsafe { egui_glow::glow::Context::from_loader_function(|name| gfx.proc_address(name)) });
    let mut painter = match egui_glow::Painter::new(gl.clone(), "", None, false) {
        Ok(painter) => painter,
        Err(e) => {
            log!("launcher: painter: {e}; the game directly");
            return Outcome::Play(Session::load(), Vec::new());
        },
    };
    let setup = !saved.setup_done;
    log!(
        "launcher: build {BUILD}, {width}x{height}{}{}{}, {}",
        if news { ", news" } else { "" },
        if setup { ", first start" } else { "" },
        if saved.minecraft.is_none() { ", Minecraft not verified" } else { "" },
        match Session::load() {
            Some(session) => format!("Microsoft session ({} h left)", session.hours_left()),
            None => "no Microsoft session (offline servers only)".to_owned(),
        }
    );

    let ctx = egui::Context::default();
    fonts(&ctx);
    theme::apply(&ctx, saved.light);
    touch_friendly(&ctx);
    let logo = load_logo(&ctx);
    let tutorial_done = saved.tutorial_done;
    // In applet mode (the Homebrew Menu from the Album) only its explanation shows, and the memory
    // is short: no worlds, captures, servers, news or update check, whose pictures and threads
    // used it all up (an allocation refused, then the Homebrew Menu crashed).
    let applet = !super::full_memory();
    let mut launcher = Launcher {
        page: Page::Home,
        page_since: 0.0,
        saved,
        game_dir: game_dir.to_owned(),
        player: player.to_owned(),
        session: Session::load(),
        receiver: None,
        message: None,
        news: library::changelog(NEWS),
        news_open: news && !setup && tutorial_done && !applet,
        mc_feed: if applet { mcnews::Feed::default() } else { mcnews::Feed::start("YOUlauncher-Switch") },
        mc_news: Vec::new(),
        // The tutorial: once, after the setup (setup_end), else now for who never saw it.
        tutorial: (!setup && !tutorial_done && !applet).then_some(0),
        applet,
        setup: setup.then_some(0),
        news_scroll: 0.0,
        confirm: None,
        viewer: None,
        toasts: Vec::new(),
        library: if applet { library::Library::empty(game_dir) } else { library::Library::new(game_dir) },
        worlds_tab: pages::WorldsTab::Worlds,
        outcome: None,
        logo,
        focus_main: true,
        pad: true,
        last_focus: None,
        starting: None,
        slow_start: false,
        face: None,
        updater: super::update::Updater::new(),
        update_told: false,
        play_refused: false,
        exchange: None,
        exchange_log: Vec::new(),
    };
    if !applet {
        launcher.updater.check();
    }
    launcher.face = std::fs::read(skin_path()).ok().and_then(|png| face_texture(&ctx, &png));

    unsafe {
        nx::padConfigureInput(1, nx::HidNpadStyleSet_NpadStandard);
        nx::hidInitializeTouchScreen();
        nx::hidInitializeMouse();
        nx::hidInitializeKeyboard();
    }
    let mut pad = nx::PadState::new_default();
    let ppp = height as f32 / POINTS_HIGH;
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(width as f32, height as f32) / ppp);
    let start = Instant::now();
    let mut touching = false;
    let mut mouse_at: Option<Pos2> = None;
    let mut mouse_down = false;
    let mut keys_before = [0u64; 4];
    let mut repeat: Option<(u64, Instant)> = None;
    // Frames shown since JOUER: the loading screen is on screen (its fade done) before the
    // launcher stops drawing for the game.
    let mut starting_frames = 0u32;
    super::remote::launcher_shown(true);
    let outcome = loop {
        if !unsafe { nx::appletMainLoop() } {
            break Outcome::Quit;
        }
        // The game builds its GPU device: the launcher draws no more (its last frame stays on
        // screen) until the game takes the screen. Two OpenGL contexts submitting at once crash
        // the console's driver (build 60: pushbuf_submit in this loop's swap).
        if launcher.starting.is_some() && starting_frames >= STARTING_FRAMES && nx::handover::quiet_wanted() {
            nx::handover::quieted();
            if launcher.starting.as_ref().is_some_and(|(thread, _)| nx::handover::wanted() || thread.is_finished()) {
                if let Some((thread, _)) = launcher.starting.take() {
                    break Outcome::Started(thread);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(16));
            continue;
        }
        // The PC's test (remote.rs): `go` is the JOUER button.
        if super::remote::take_go() && launcher.starting.is_none() {
            log!("launcher: go from the PC");
            launcher.play(Vec::new());
        }
        pad.update();
        let mut input = read_input(&pad, &mut repeat);
        usb_keyboard(&mut input, &mut keys_before);

        let mut raw = egui::RawInput { screen_rect: Some(screen), time: Some(start.elapsed().as_secs_f64()), ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
        // The touch screen is 1280x720 whatever the frame.
        match super::touch() {
            Some((x, y)) => {
                launcher.pad = false;
                let pos = Pos2::new(x, y) * (width as f32 / 1280.0) / ppp;
                raw.events.push(Event::PointerMoved(pos));
                if !touching {
                    raw.events.push(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
                }
                touching = true;
            },
            None if touching => {
                touching = false;
                let pos = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
                raw.events.push(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
                raw.events.push(Event::PointerGone);
            },
            None => {},
        }
        // A USB mouse on the dock: the pointer, its left button and its wheel.
        let mut mouse = nx::HidMouseState::default();
        if unsafe { nx::hidGetMouseStates(&mut mouse, 1) } > 0 && mouse.attributes & nx::HidMouseAttribute_IsConnected != 0 {
            let pos = Pos2::new(mouse.x as f32, mouse.y as f32) * (width as f32 / 1280.0) / ppp;
            if mouse_at != Some(pos) {
                if mouse_at.is_some() {
                    launcher.pad = false;
                }
                mouse_at = Some(pos);
                raw.events.push(Event::PointerMoved(pos));
            }
            let left = mouse.buttons & nx::HidMouseButton_Left != 0;
            if left != mouse_down {
                mouse_down = left;
                launcher.pad = false;
                raw.events.push(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: left, modifiers: Default::default() });
            }
            let wheel = if mouse.wheel_delta_y != 0 { mouse.wheel_delta_y } else { mouse.wheel_delta_x };
            if wheel != 0 {
                let lines = if wheel.abs() >= 120 { wheel as f32 / 120.0 } else { wheel.signum() as f32 };
                raw.events.push(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, lines), modifiers: Default::default() });
            }
        }
        launcher.pad_events(&ctx, &input, &mut raw.events);

        let output = ctx.run(raw, |ctx| launcher.frame(ctx, &input));
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        let bg = theme::BG();
        gfx.clear(bg.r(), bg.g(), bg.b());
        painter.paint_and_update_textures([width, height], output.pixels_per_point, &primitives, &output.textures_delta);
        if super::remote::frame_wanted() {
            super::remote::give_frame(frame_png(&gl, width, height));
        }
        gfx.swap();
        if launcher.starting.is_some() {
            starting_frames = starting_frames.saturating_add(1);
        }
        match launcher.outcome.take() {
            // The game starts on its own thread; the loading screen shows meanwhile.
            Some(Outcome::Play(session, args)) => {
                launcher.slow_start = !data_file_ready(&paths.resources);
                if launcher.slow_start {
                    log!("launcher: no usable horizon-data.bin, the resources are read file by file");
                }
                nx::handover::begin();
                match super::game::start(paths, session, args) {
                    Some(thread) => launcher.starting = Some((thread, ctx.input(|i| i.time))),
                    None => {
                        nx::handover::released();
                        launcher.toast(tr("Le jeu n'a pas pu démarrer.").to_owned(), false, ctx.input(|i| i.time));
                    },
                }
            },
            Some(outcome) => break outcome,
            None => {},
        }
        // The game asks for the screen (its window), or ended before.
        if launcher.starting.as_ref().is_some_and(|(thread, _)| nx::handover::wanted() || thread.is_finished()) {
            if let Some((thread, _)) = launcher.starting.take() {
                break Outcome::Started(thread);
            }
        }
    };
    super::remote::launcher_shown(false);
    painter.destroy();
    drop(gfx);
    nx::handover::released();
    outcome
}

/// Frames of « Le jeu se lance… » drawn before the launcher stops drawing for the game (half a
/// second at 60 frames a second): its last frame is that screen, not the page JOUER was on.
const STARTING_FRAMES: u32 = 30;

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
    ctx.set_fonts(fonts);
}

/// The frame just drawn, before the swap, as a PNG (the PC's `shot`, remote.rs).
fn frame_png(gl: &egui_glow::glow::Context, width: u32, height: u32) -> Result<Vec<u8>, String> {
    use egui_glow::glow::{self, HasContext};
    let row = width as usize * 4;
    let mut pixels = vec![0u8; row * height as usize];
    unsafe {
        gl.read_pixels(0, 0, width as i32, height as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut pixels)));
    }
    // OpenGL's rows go up from the bottom.
    let flipped: Vec<u8> = pixels.chunks_exact(row).rev().flatten().copied().collect();
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&flipped).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(png)
}

/// Bigger buttons and a finger's wobble still a tap: a touch that moves a few points, or rests
/// a moment, was taken for a drag or a long press and pressed nothing.
fn touch_friendly(ctx: &egui::Context) {
    ctx.style_mut(|style| {
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.interact_size.y = style.spacing.interact_size.y.max(34.0);
        style.spacing.button_padding = egui::vec2(style.spacing.button_padding.x.max(12.0), style.spacing.button_padding.y.max(8.0));
    });
    ctx.options_mut(|o| {
        o.input_options.max_click_dist = 24.0;
        o.input_options.max_click_duration = 1.5;
    });
}

fn read_input(pad: &nx::PadState, repeat: &mut Option<(u64, Instant)>) -> Input {
    const UP: u64 = nx::HidNpadButton_Up | nx::HidNpadButton_StickLUp;
    const DOWN: u64 = nx::HidNpadButton_Down | nx::HidNpadButton_StickLDown;
    const LEFT: u64 = nx::HidNpadButton_Left | nx::HidNpadButton_StickLLeft;
    const RIGHT: u64 = nx::HidNpadButton_Right | nx::HidNpadButton_StickLRight;
    let down = pad.buttons_down();
    let held = pad.buttons();
    // A direction held: again after 0.4 s, then every 0.12 s.
    let mut pressed = |mask: u64| {
        if down & mask != 0 {
            *repeat = Some((mask, Instant::now() + Duration::from_millis(400)));
            return true;
        }
        match repeat {
            Some((m, at)) if *m == mask && held & mask != 0 && Instant::now() >= *at => {
                *at = Instant::now() + Duration::from_millis(120);
                true
            },
            _ => false,
        }
    };
    let (up, dn, left, right) = (pressed(UP), pressed(DOWN), pressed(LEFT), pressed(RIGHT));
    Input {
        up,
        down: dn,
        left,
        right,
        a: down & nx::HidNpadButton_A != 0,
        b: down & nx::HidNpadButton_B != 0,
        l: down & (nx::HidNpadButton_L | nx::HidNpadButton_ZL) != 0,
        r: down & (nx::HidNpadButton_R | nx::HidNpadButton_ZR) != 0,
        plus: down & nx::HidNpadButton_Plus != 0,
        minus: down & nx::HidNpadButton_Minus != 0,
    }
}

/// A USB keyboard on the dock as the Joy-Con: the arrows move, Enter is A, Escape and Backspace
/// are B, Tab is R.
fn usb_keyboard(input: &mut Input, before: &mut [u64; 4]) {
    let mut keyboard = nx::HidKeyboardState::default();
    if unsafe { nx::hidGetKeyboardStates(&mut keyboard, 1) } == 0 {
        return;
    }
    let pressed = |usage: u8| keyboard.is_down(usage) && before[(usage / 64) as usize] & (1u64 << (usage % 64)) == 0;
    input.right |= pressed(0x4F);
    input.left |= pressed(0x50);
    input.down |= pressed(0x51);
    input.up |= pressed(0x52);
    input.a |= pressed(0x28) || pressed(0x58);
    input.b |= pressed(0x29) || pressed(0x2A);
    input.r |= pressed(0x2B);
    *before = keyboard.keys;
}

fn key(key: Key, pressed: bool) -> Event {
    Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }
}

impl Launcher {
    /// The pad as egui's keyboard: the directions move the focus (egui's arrow keys), A presses
    /// the focused button (Enter). In a window (the news, a question) the pad acts on it instead.
    fn pad_events(&mut self, ctx: &egui::Context, input: &Input, events: &mut Vec<Event>) {
        if input.any() {
            self.pad = true;
        }
        if self.news_open || self.setup.is_some() || self.confirm.is_some() || self.viewer.is_some() || self.starting.is_some() || self.exchange.is_some() {
            return;
        }
        let focused = ctx.memory(|m| m.focused()).is_some();
        let arrows = [(input.up, Key::ArrowUp), (input.down, Key::ArrowDown), (input.left, Key::ArrowLeft), (input.right, Key::ArrowRight)];
        for (on, k) in arrows {
            if on {
                // Nothing focused yet: the page's main button first.
                if focused {
                    events.push(key(k, true));
                    events.push(key(k, false));
                } else {
                    self.focus_main = true;
                }
            }
        }
        if input.a {
            events.push(key(Key::Enter, true));
            events.push(key(Key::Enter, false));
        }
    }

    fn frame(&mut self, ctx: &egui::Context, input: &Input) {
        let now = ctx.input(|i| i.time);
        if !self.update_told {
            if let super::update::State::Available { name, .. } = self.updater.state() {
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
        if let Some((_, since)) = &self.starting {
            pages::loading(self, ctx, now - since);
            return;
        }
        if self.applet {
            pages::applet_window(self, ctx);
            return;
        }
        self.poll_receiver(ctx, now);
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
        egui::TopBottomPanel::bottom("hints")
            .exact_height(30.0)
            .frame(egui::Frame::new().fill(theme::BG()).inner_margin(egui::Margin { left: 30, right: 22, top: 0, bottom: 6 }))
            .show(ctx, |ui| pages::hints(ui, self.page));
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
                    self.follow_focus(ui);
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
        if self.exchange.is_some() {
            pages::exchange_window(self, ctx);
        }
        if self.confirm.is_some() {
            pages::confirm_window(self, ctx);
        }
        self.show_toasts(ctx, now);
        self.focus_ring(ctx);
        // A focus asked for and given to no button (an empty page): none.
        self.focus_main = false;
    }

    /// B, L, R, + and −, and the pad in a window.
    fn buttons(&mut self, ctx: &egui::Context, input: &Input, now: f64) {
        self.news_scroll = 0.0;
        if let Some(step) = self.setup {
            self.setup_buttons(ctx, input, step, now);
            return;
        }
        // The tutorial: A next, B back, − skips it.
        if let Some(page) = self.tutorial {
            if input.a {
                pages::tutorial_go(self, Some(page + 1), now);
            } else if input.b && page > 0 {
                pages::tutorial_go(self, Some(page - 1), now);
            } else if input.minus {
                pages::tutorial_go(self, None, now);
            }
            return;
        }
        if let Some((index, _)) = &self.viewer {
            let index = *index;
            let count = self.library.captures.len();
            if input.a || input.b {
                self.viewer = None;
                self.focus_main = true;
            } else if (input.left && index > 0) || (input.right && index + 1 < count) {
                let next = if input.left { index - 1 } else { index + 1 };
                if let Some(texture) = self.library.open_capture(ctx, next) {
                    self.viewer = Some((next, texture));
                }
            }
            return;
        }
        if self.exchange.is_some() {
            if input.a || input.b {
                self.close_exchange();
            }
            return;
        }
        if self.news_open {
            if input.a || input.b {
                self.news_open = false;
                self.focus_main = true;
            }
            self.news_scroll = if input.up { 70.0 } else if input.down { -70.0 } else { 0.0 };
            return;
        }
        if let Some(confirm) = &mut self.confirm {
            if input.left || input.up {
                confirm.focus = 0;
            }
            if input.right || input.down {
                confirm.focus = 1;
            }
            if input.b {
                self.confirm = None;
                self.focus_main = true;
            } else if input.a {
                let yes = confirm.focus == 1;
                if let Some(confirm) = self.confirm.take() {
                    if yes {
                        self.act(confirm.action, now);
                    }
                }
                self.focus_main = true;
            }
            return;
        }
        let at = Page::CYCLE.iter().position(|p| *p == self.page).unwrap_or(0);
        if input.l {
            self.go(Page::CYCLE[(at + Page::CYCLE.len() - 1) % Page::CYCLE.len()], now);
        } else if input.r {
            self.go(Page::CYCLE[(at + 1) % Page::CYCLE.len()], now);
        } else if input.b && self.page != Page::Home {
            self.go(Page::Home, now);
        }
        if input.plus {
            self.play(Vec::new());
        }
        if input.minus {
            self.ask(tr("Quitter YOUlauncher ?"), tr("Tu reviens au menu HOME de la console."), tr("Quitter"), Action::Quit);
        }
    }

    fn go(&mut self, page: Page, now: f64) {
        if self.page != page {
            self.page = page;
            self.page_since = now;
            self.focus_main = true;
            if matches!(page, Page::Servers | Page::Worlds) {
                self.library.refresh();
            }
        }
    }

    /// The game, with `args` (a world or a server), once Minecraft is verified (else the setup's
    /// Minecraft step).
    fn play(&mut self, args: Vec<String>) {
        // A required update (release.ps1 -Obligatoire): installed and YOUlauncher restarted first.
        if self.updater.required() {
            self.play_refused = true;
            return;
        }
        if self.saved.minecraft.is_none() {
            self.setup = Some(pages::SETUP_MINECRAFT);
            return;
        }
        self.receiver = None;
        self.saved.last_played = now_unix();
        self.saved.save();
        *PLAYING_SINCE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        log!("launcher: play {args:?}");
        self.outcome = Some(Outcome::Play(self.active_session().cloned(), args));
    }

    /// Waits for the PC's packs and worlds (transfer.rs), in a window.
    pub fn open_exchange(&mut self, now: f64) {
        self.receiver = None;
        let packs = self.game_dir.join("resourcepacks");
        let saves = self.game_dir.join("saves");
        // The game's resources may come too (the game is not running here).
        let resources = self.game_dir.parent().map(|root| root.join("resources"));
        // The PC's file explorer sees the worlds' folder alone.
        let share = saves.clone();
        match super::transfer::Exchange::start(packs, saves, resources, share) {
            Ok(exchange) => {
                self.exchange_log.clear();
                self.exchange = Some(exchange);
            },
            Err(e) => self.toast(trf("Échange impossible : {}", &[&e]), false, now),
        }
    }

    /// Stops waiting for the PC; the worlds it sent show in the list.
    pub fn close_exchange(&mut self) {
        self.exchange = None;
        self.library.refresh();
        self.focus_main = true;
    }

    /// Waits for the PC: the proof of Minecraft (the setup) or the account's session (Comptes).
    fn receive(&mut self, wanted: Wanted) {
        self.receiver = None;
        match Receiver::start(wanted) {
            Ok(r) if r.address.is_unspecified() => self.message = Some((tr("La Switch n'est pas connectée au Wi-Fi.").to_owned(), false)),
            Ok(r) => {
                self.message = None;
                self.receiver = Some(r);
            },
            Err(e) => self.message = Some((e, false)),
        }
    }

    /// The pad in the first start's setup: the directions choose (the theme, the quality), A goes
    /// on, B back, − puts it off. Its Minecraft step listens for the PC.
    fn setup_buttons(&mut self, ctx: &egui::Context, input: &Input, step: usize, now: f64) {
        if step == pages::SETUP_MINECRAFT && self.saved.minecraft.is_none() {
            let listening = self.receiver.as_ref().is_some_and(|r| r.wanted == Wanted::Minecraft);
            // Once: a failure (no Wi-Fi) stays shown instead of a new try each frame.
            if !listening && self.message.is_none() {
                self.receive(Wanted::Minecraft);
            }
        }
        match step {
            0 if input.left || input.right => self.set_light(ctx, input.right),
            1 if input.up || input.down => {
                let all = Quality::ALL;
                let at = all.iter().position(|q| *q == self.saved.quality).unwrap_or(0);
                let next = if input.up { at.saturating_sub(1) } else { (at + 1).min(all.len() - 1) };
                self.set_quality(all[next], now);
            },
            _ => {},
        }
        if input.a {
            self.setup_next(step);
        } else if input.b && step > 0 {
            self.setup = Some(step - 1);
        } else if input.minus {
            self.setup_end();
        }
    }

    /// The setup's next step, or its end; not past the Minecraft step before the PC answered.
    fn setup_next(&mut self, step: usize) {
        if step == pages::SETUP_MINECRAFT && self.saved.minecraft.is_none() {
            return;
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
        self.message = None;
        self.focus_main = true;
    }

    fn set_light(&mut self, ctx: &egui::Context, light: bool) {
        if light != self.saved.light {
            self.saved.light = light;
            self.saved.save();
            theme::apply(ctx, light);
            touch_friendly(ctx);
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
            },
            Err(e) => self.toast(trf("Qualité non changée : {}", &[&e]), false, now),
        }
    }

    fn ask(&mut self, title: &str, text: &str, yes: &str, action: Action) {
        self.confirm = Some(Confirm { title: title.to_owned(), text: text.to_owned(), yes: yes.to_owned(), action, focus: 0 });
    }

    fn act(&mut self, action: Action, now: f64) {
        match action {
            Action::RemoveServer { name, ip } => match self.library.remove_server(&name, &ip) {
                Ok(()) => self.toast(trf("« {} » est retiré de tes serveurs.", &[&name]), true, now),
                Err(e) => self.toast(trf("Serveur non retiré : {}", &[&e]), false, now),
            },
            Action::ForgetSession => {
                super::session::forget();
                self.session = None;
                self.toast(tr("Session oubliée : le compte Microsoft est déconnecté de la Switch.").to_owned(), true, now);
            },
            Action::Quit => {
                self.receiver = None;
                self.outcome = Some(Outcome::Quit);
            },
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
            .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-22.0, -40.0))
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

    /// A button newly focused by the pad scrolls into view (egui leaves that to the page).
    fn follow_focus(&mut self, ui: &egui::Ui) {
        let focus = ui.ctx().memory(|m| m.focused());
        if focus != self.last_focus {
            self.last_focus = focus;
            if let Some(response) = focus.and_then(|id| ui.ctx().read_response(id)) {
                if self.pad && response.rect.left() > RAIL + 1.0 {
                    ui.scroll_to_rect(response.rect.expand(18.0), None);
                }
            }
        }
    }

    /// The console's highlight around the focused button, while the pad leads.
    fn focus_ring(&self, ctx: &egui::Context) {
        if !self.pad {
            return;
        }
        let Some(response) = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)) else { return };
        let rect = response.interact_rect;
        if rect.width() < 2.0 || rect.height() < 2.0 {
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("focus ring")));
        let pulse = (ctx.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
        ctx.request_repaint();
        let color = theme::ACCENT2();
        painter.rect_stroke(rect.expand(5.0), egui::CornerRadius::same(14), egui::Stroke::new(4.0_f32, color.gamma_multiply(0.18 + 0.12 * pulse)), egui::StrokeKind::Outside);
        painter.rect_stroke(rect.expand(3.0), egui::CornerRadius::same(12), egui::Stroke::new(2.5_f32, color), egui::StrokeKind::Outside);
    }

    /// The page's main button takes the pad's focus when the page opens.
    fn main_button(&mut self, response: &egui::Response) {
        if self.focus_main {
            response.request_focus();
            self.focus_main = false;
        }
    }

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
            Received::Nothing => {},
            Received::Session(session) => {
                self.message = Some((trf("Session de {} reçue : serveurs en ligne ouverts.", &[&session.name]), true));
                self.toast(trf("Compte Microsoft {} sur la Switch.", &[&session.name]), true, now);
                self.session = Some(session);
                // A session just sent is for playing with it.
                self.saved.offline = false;
                self.saved.save();
                self.receiver = None;
            },
            Received::Verified(proof) => {
                let who = proof.profile.clone();
                log!("launcher: Minecraft verified ({who}, {} versions)", proof.versions);
                self.saved.minecraft = Some(who);
                self.saved.save();
                self.message = None;
                self.receiver = None;
                self.toast(tr("Minecraft Java Edition vérifié sur ton PC.").to_owned(), true, now);
                if self.setup == Some(pages::SETUP_MINECRAFT) {
                    self.setup = Some(pages::SETUP_MINECRAFT + 1);
                }
            },
            Received::Refused(why) => self.message = Some((trf("Refusé : {}.", &[&why]), false)),
            Received::GaveUp => {
                self.message = Some((tr("Trop de codes faux : réessaie.").to_owned(), false));
                self.receiver = None;
            },
        }
    }

    /// The narrow bar on the left, as the PC's (app.rs `rail`): the logo, one icon per page (its
    /// name beside it while focused), and at the bottom the news, Paramètres and the account.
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
                    if self.tip(&resp, &format!("YOUlauncher Switch · {}", release_name())).clicked() {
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
                    if self.rail_item(ui, crate::icons::Icon::Bell, tr("Nouveautés"), self.news_open, None).clicked() {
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
        let hover = ui.ctx().animate_bool(resp.id, (resp.hovered() || resp.has_focus()) && !active);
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

    /// The PC's hover text, shown too while the pad's focus is on it.
    fn tip(&self, resp: &egui::Response, text: &str) -> egui::Response {
        if self.pad && resp.has_focus() && !self.news_open && self.setup.is_none() && self.confirm.is_none() {
            resp.show_tooltip_text(text);
        }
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
