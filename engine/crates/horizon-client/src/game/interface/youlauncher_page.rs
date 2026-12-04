//! YOUlauncher's own settings: Options > Horizon Settings > YOUlauncher, kept in
//! `horizon-extras.txt`.
//! - Windowed fullscreen (`horizon_client::window::set_windowed_fullscreen`): the Fullscreen option
//!   fills the screen with a borderless window rather than a fullscreen one, so the screen doesn't
//!   go black when it switches. On by default.
//! - Server version (`horizon_client::net::set_server_version`): the release servers are joined
//!   as, translated by the engine, as ViaFabricPlus lets one pick; Auto by default (each server's
//!   own, from its status or its refusal).
use std::sync::atomic::{AtomicBool, Ordering};

use horizon_hooks::pages::{Act, Label, Page, Place, Row};
use horizon_hooks::settings::Store;
use horizon_protocol::adapter::ServerVersion;

const KEY_WINDOWED: &str = "youlauncherWindowedFullscreen";
const KEY_SERVER_VERSION: &str = "youlauncherServerVersion";

static WINDOWED: AtomicBool = AtomicBool::new(true);

fn set_windowed(on: bool) {
    WINDOWED.store(on, Ordering::Relaxed);
    horizon_client::window::set_windowed_fullscreen(on);
}

/// The choices of the Server Version row: Auto, then every release the engine joins, newest first.
fn choices() -> impl Iterator<Item = Option<ServerVersion>> {
    std::iter::once(None).chain(ServerVersion::ALL.into_iter().map(Some))
}

fn version_label(version: Option<ServerVersion>) -> String {
    match version {
        None => horizon_client::lang::get("youlauncher.settings.server_version.auto"),
        Some(v) => v.name().to_owned(),
    }
}

/// The next (or, `back`, the previous) Server Version.
fn step_version(back: bool) {
    let all: Vec<_> = choices().collect();
    let now = all.iter().position(|v| *v == horizon_client::net::server_version()).unwrap_or(0);
    let next = if back { (now + all.len() - 1) % all.len() } else { (now + 1) % all.len() };
    horizon_client::net::set_server_version(all[next]);
}

pub(in crate::game) static STORE: Lines = Lines;
pub(in crate::game) struct Lines;

impl Store for Lines {
    fn file(&self) -> &'static str {
        "horizon-extras.txt"
    }
    fn owns(&self, key: &str) -> bool {
        key == KEY_WINDOWED || key == KEY_SERVER_VERSION
    }
    fn load(&self, key: &str, value: &str) {
        match key {
            KEY_WINDOWED => set_windowed(value != "false"),
            _ => horizon_client::net::set_server_version(ServerVersion::from_name(value)),
        }
    }
    fn save(&self, line: &mut dyn FnMut(&str, &str)) {
        line(KEY_WINDOWED, if WINDOWED.load(Ordering::Relaxed) { "true" } else { "false" });
        let version = horizon_client::net::server_version();
        line(KEY_SERVER_VERSION, version.map_or("auto", |v| v.name()));
    }
    fn is_default(&self) -> bool {
        WINDOWED.load(Ordering::Relaxed) && horizon_client::net::server_version().is_none()
    }
}

pub(in crate::game) static PAGE: YOUlauncher = YOUlauncher;
pub(in crate::game) struct YOUlauncher;

/// The rows' places, for `act` and `tooltip`.
const WINDOWED_ROW: usize = 1;
const SERVER_VERSION_ROW: usize = 4;

impl Page for YOUlauncher {
    fn id(&self) -> &'static str {
        "youlauncher.settings"
    }
    fn title(&self) -> &'static str {
        "youlauncher.settings"
    }
    fn place(&self) -> Place {
        Place::HorizonSettings
    }
    fn rows(&self, rows: &mut Vec<Row>) {
        rows.push(Row::Heading("youlauncher.settings.display"));
        rows.push(Row::Toggle {
            label: "youlauncher.settings.windowed_fullscreen",
            on: WINDOWED.load(Ordering::Relaxed),
        });
        rows.push(Row::Note(horizon_client::lang::get("youlauncher.settings.windowed_fullscreen.note")));
        rows.push(Row::Heading("youlauncher.settings.servers"));
        rows.push(Row::Cycle {
            label: "youlauncher.settings.server_version",
            value: Label::Value(version_label(horizon_client::net::server_version())),
        });
        rows.push(Row::Note(horizon_client::lang::get("youlauncher.settings.server_version.note")));
    }
    fn act(&self, row: usize, act: Act) {
        match (row, act) {
            (WINDOWED_ROW, Act::Press | Act::PressBack) => set_windowed(!WINDOWED.load(Ordering::Relaxed)),
            (SERVER_VERSION_ROW, Act::Press) => step_version(false),
            (SERVER_VERSION_ROW, Act::PressBack) => step_version(true),
            _ => {}
        }
    }
    fn tooltip(&self, row: usize) -> Option<Label> {
        match row {
            WINDOWED_ROW => Some(Label::Key("youlauncher.settings.windowed_fullscreen.tooltip")),
            SERVER_VERSION_ROW => Some(Label::Key("youlauncher.settings.server_version.tooltip")),
            _ => None,
        }
    }
}

/// Registers the page and its lines, before the hooks are sealed.
pub(in crate::game) fn register() -> Result<(), horizon_hooks::TooLate> {
    horizon_hooks::settings::register(&STORE)?;
    horizon_hooks::pages::register(&PAGE)?;
    Ok(())
}
