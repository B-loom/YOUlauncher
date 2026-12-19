//! Starts the Horizon engine (Minecraft 26.3 in Rust) the way `horizon-mod-host::main_with` does
//! on a PC, without the mod system (as on the Switch): on this thread, `android_main`'s, since
//! winit polls Android's events only there. Returns when the game quits.

use std::path::Path;
use std::process::Command;

use crate::system::Paths;

/// The player's offline name: `name.txt` in the app's folder, or "Joueur".
pub fn player_name() -> String {
    std::fs::read_to_string(crate::system::data_file("name.txt"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| (3..=16).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or_else(|| "Joueur".to_owned())
}

/// A first `options.txt` and `horizon-graphics.txt` for a phone: the GUI's automatic scale,
/// VSync, and the launcher's "Équilibré" quality (quality.rs). The player's own files are never
/// replaced once they exist; the launcher's Paramètres change only their quality lines.
fn first_options(game_dir: &Path) {
    const OPTIONS: &str = "maxFps:260\nenableVsync:true\nguiScale:0\n\
        renderDistance:8\nsimulationDistance:6\nparticles:1\n\
        entityShadows:false\nbiomeBlendRadius:1\nmipmapLevels:2\nentityDistanceScaling:0.75\n\
        graphicsPreset:\"custom\"\n";
    const GRAPHICS: &str = "preset:balanced\nlodDistance:0\ncaveCulling:true\n\
        gpuCulling:auto\nentityCulling:async\nparticleCulling:async\n\
        resolutionScale:75\ndynamicResolution:true\ntargetFps:60\nfxaa:true\ntaa:false\n";
    for (name, text) in [("options.txt", OPTIONS), ("horizon-graphics.txt", GRAPHICS)] {
        let path = game_dir.join(name);
        if path.exists() {
            continue;
        }
        if let Err(e) = std::fs::write(&path, text) {
            log!("{name}: {e}");
        }
    }
}

/// The game's language follows the phone's: set in `options.txt` whenever the phone's language is
/// not the one last set (kept in `system-language.txt`), so a language chosen in the game's
/// options stays until the phone's changes.
fn follow_system_language(game_dir: &Path) {
    let Some(language) = crate::system::language() else { return };
    let marker = crate::system::data_file("system-language.txt");
    if std::fs::read_to_string(&marker).is_ok_and(|last| last.trim() == language) {
        return;
    }
    let path = game_dir.join("options.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().filter(|l| !l.starts_with("lang:")).map(str::to_owned).collect();
    lines.insert(0, format!("lang:{language}"));
    match std::fs::write(&path, lines.join("\n") + "\n") {
        Ok(()) => {
            log!("language: the phone's, {language}");
            let _ = std::fs::write(marker, language);
        }
        Err(e) => log!("{}: {e}", path.display()),
    }
}

/// The game's folders and first settings, before the launcher or the game reads them.
pub fn prepare(paths: &Paths) {
    for dir in [&paths.game_dir(), &paths.home] {
        if let Err(e) = std::fs::create_dir_all(dir) {
            log!("{}: {e}", dir.display());
        }
    }
    first_options(&paths.game_dir());
    follow_system_language(&paths.game_dir());
}

/// Runs the game until it quits, with the player's Microsoft session when there is one (online
/// servers), else under their name (offline servers only), and `options` from the launcher (a
/// world or a server to open at once).
pub fn run(paths: &Paths, session: Option<crate::session::Session>, options: Vec<String>) {
    prepare(paths);
    // SAFETY: set before the game's threads exist (the launcher's are its own, they read none).
    unsafe {
        std::env::set_var("HORIZON_HOME", &paths.home);
        // Every named startup step with its time: where a slow or stuck start stops.
        std::env::set_var("HORIZON_STARTUP_TRACE", paths.home.join("startup-trace.txt"));
    }
    if let Err(e) = std::env::set_current_dir(paths.game_dir()) {
        log!("game: cannot enter the game folder: {e}");
    }

    let mut command = Command::new("youlauncher");
    command.arg("--resources").arg(&paths.resources).arg("--game-dir").arg(paths.game_dir());
    // The engine reads the session file, then deletes it (as from the PC's bridge).
    match session.as_ref().and_then(|s| Some((s.name.clone(), s.launch_file()?))) {
        Some((name, file)) => {
            log!("game: Microsoft account {name}");
            command.arg("--session-file").arg(file);
        }
        None => {
            let name = player_name();
            log!("game: player {name} (offline)");
            command.arg("--name").arg(&name);
        }
    }
    if !options.is_empty() {
        log!("game: launch options {options:?}");
        command.args(&options);
    }

    // Once per process: a second game (after "Quit Game" and the launcher) keeps it.
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // "Open Pack Folder" in the game: the PC sends its packs there (transfer.rs).
        let _ = horizon_client::desktop::FOLDER_HANDLER.set(crate::transfer::game_folder);
        let _ = horizon_client::desktop::FOLDER_STATUS.set(crate::transfer::game_status);
        // Its second button: the same folder in the phone's file app; and every other folder the
        // game opens (the world's, the backups') opens there too.
        let _ = horizon_client::desktop::FOLDER_LOCAL
            .set((crate::i18n::tr("Dossier sur le téléphone"), crate::transfer::open_game_packs_here));
        let _ = horizon_client::desktop::OPEN_PATH.set(crate::system::open_path);
        // The chat stays over the phone's keyboard (engine android.rs).
        let _ = horizon_client::android::KEYBOARD_HEIGHT.set(crate::system::keyboard_height);
    });

    // The PC's menu look (flat settings rows), as horizon_game::main gives it there.
    horizon_client::menu_look::give();
    let startup = horizon_client::entry::prepare_command(&command);
    if let Err(error) = mod_api::__private::initialize() {
        log!("game: mod instrumentation unavailable: {error}");
        return;
    }
    if let Err(error) = horizon_engine_slots::install_platform(horizon_engine_slots::Platform {
        install_packages: mod_api::__private::install_packages,
        install_registration_data: mod_api::__private::install_registration_data,
        install_parts: mod_api::__private::install_parts,
        profiler_is_enabled: mod_api::__private::profiler::is_enabled,
        profiler_start: mod_api::__private::profiler::start,
        profiler_stop: mod_api::__private::profiler::stop,
        profiler_summary: mod_api::__private::profiler::summary,
        profiler_firefox_profile: mod_api::__private::profiler::firefox_profile,
        profiler_rotate: mod_api::__private::profiler::rotate,
        profiler_trace_set: mod_api::__private::profiler::trace_set,
        profiler_trace_take: mod_api::__private::profiler::trace_take,
        profiler_set_turn: mod_api::__private::profiler::set_turn,
    }) {
        // A second game in the process: the same functions are already there.
        if !matches!(error, horizon_engine_slots::PlatformRefusal::AlreadyInstalled) {
            log!("game: {error}");
            return;
        }
    }
    mod_render::render::install();
    horizon_client::entry::start(
        horizon_mod_package::runtime::Runtime::default(),
        |_native, _launch| (horizon_mod_package::selection::StartupPackages::read(&[]), ()),
        horizon_client::entry::CodeRuntime { initialize: |_| {}, refusal: |_| None, startup_refused: |_| false },
        startup,
    );
}
