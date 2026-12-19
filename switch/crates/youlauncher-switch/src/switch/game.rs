//! Starts the Horizon engine (Minecraft 26.3 in Rust) the way `horizon-mod-host::main_with` does
//! on a PC, without the mod system: no native mods (no dynamic libraries on the Switch) and no
//! wasm mods (wasmtime compiles machine code at run time, which a homebrew may not do).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use crate::log;

/// Where the game's files live on the SD card.
pub struct Paths {
    /// What `horizon-prepare` made on the PC from the player's own Minecraft 26.3.
    pub resources: PathBuf,
    /// Saves, `options.txt`, screenshots (vanilla's `.minecraft`).
    pub game_dir: PathBuf,
    /// Logs, crash reports (`HORIZON_HOME`).
    pub home: PathBuf,
}

/// The SD card folder as a POSIX path, which the game's path code takes for absolute
/// (`sdmc:/…` is a relative path to Rust). libnx resolves it on the current device, the SD card
/// once the current directory is set there ([`run`]).
const ROOT: &str = "/switch/YOUlauncher";

impl Paths {
    pub fn on_sd_card() -> Self {
        let root = Path::new(ROOT);
        Self { resources: root.join("resources"), game_dir: root.join("game"), home: root.join("home") }
    }

    /// The resources are complete when `horizon-prepare` wrote its manifest last.
    pub fn resources_ready(&self) -> bool {
        self.resources.join("horizon-resources.json").is_file()
    }
}

/// The arguments nxlink sent after the homebrew's own path: the PC's test
/// (`switch/test-console.ps1`), which skips the launcher.
pub fn nxlink_args() -> Vec<String> {
    let mut args: Vec<String> = std::env::args().collect();
    if args.first().is_some_and(|a| a.ends_with(".nro")) {
        args.remove(0);
    }
    // libnx takes nxlink's own last argument ("<address>_NXLINK_") off; just in case.
    args.retain(|a| !a.ends_with("_NXLINK_"));
    args
}

/// The arguments for the game: [`nxlink_args`], else the lines of
/// `sdmc:/switch/YOUlauncher/args.txt` (to test a launch option from hbmenu or an emulator), else
/// none.
pub fn launch_args() -> Vec<String> {
    let mut args = nxlink_args();
    if args.is_empty() {
        if let Ok(text) = std::fs::read_to_string(Path::new(super::DATA_DIR).join("args.txt")) {
            args = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
            log!("game: arguments from args.txt");
        }
    }
    args
}

/// What the game writes at its end for a test run: its `--smoke-report` file, and with
/// `--benchmark` the report it puts in `benchmarks/` ([`log_reports`]).
struct Reports {
    smoke: Option<PathBuf>,
    benchmarks: Option<PathBuf>,
    since: SystemTime,
}
static REPORTS: OnceLock<Reports> = OnceLock::new();

/// At the process's end: the test reports into the log, so nxlink brings them to the PC.
pub fn log_reports() {
    let Some(reports) = REPORTS.get() else { return };
    if let Some(path) = &reports.smoke {
        match std::fs::read_to_string(path) {
            Ok(text) => log!("report {}:
{text}", path.display()),
            Err(e) => log!("report {}: {e}", path.display()),
        }
    }
    if let Some(dir) = &reports.benchmarks {
        let newest = std::fs::read_dir(dir).ok().and_then(|entries| {
            entries
                .flatten()
                .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
                .filter(|(at, path)| *at >= reports.since && path.extension().is_some_and(|x| x == "json"))
                .max()
        });
        match newest.map(|(_, path)| (std::fs::read_to_string(&path), path)) {
            Some((Ok(text), path)) => log!("benchmark report {}:
{text}", path.display()),
            Some((Err(e), path)) => log!("benchmark report {}: {e}", path.display()),
            None => log!("benchmark: no report in {}", dir.display()),
        }
    }
}

/// The player's name: `sdmc:/switch/YOUlauncher/name.txt`, or "Joueur".
pub fn player_name() -> String {
    std::fs::read_to_string(Path::new(super::DATA_DIR).join("name.txt"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| (3..=16).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or_else(|| "Joueur".to_owned())
}

/// A first `options.txt` and `horizon-graphics.txt` for the Switch: French, VSync without a cap,
/// and Horizon's "Full Performance" graphics preset (graphics_preset.rs: view distance 6,
/// simulation distance 5, no clouds or shadows) with the launcher's "Équilibré" quality
/// (quality.rs). The other presets (Performance, Balanced, Quality, Ultra) are in the game's
/// video options. The player's own files are never replaced once they exist; the launcher's
/// Réglages change only their quality lines.
fn first_options(game_dir: &Path) {
    const OPTIONS: &str = "lang:fr_fr\nmaxFps:260\nenableVsync:true\nguiScale:0\n\
        renderDistance:6\nsimulationDistance:5\nrenderClouds:\"false\"\nparticles:2\n\
        entityShadows:false\nbiomeBlendRadius:0\nmipmapLevels:0\nentityDistanceScaling:0.5\n\
        cutoutLeaves:false\nweatherRadius:3\ngraphicsPreset:\"custom\"\n";
    const GRAPHICS: &str = "preset:full_performance\nlodDistance:0\ncaveCulling:true\n\
        gpuCulling:auto\nentityCulling:async\nparticleCulling:async\nopaqueIce:true\n\
        blockEntityCacheShulkerBoxes:true\nblockEntityCacheSigns:true\n\
        blockEntityCacheDecoratedPots:true\nblockEntityCacheBells:true\n\
        blockEntityCacheChests:true\nblockEntityCacheBanners:true\n\
        blockEntityCacheCopperGolemStatues:true\nresolutionScale:75\ndynamicResolution:true\n\
        targetFps:60\nfxaa:true\ntaa:false\n";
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

/// The game's language follows the console's (System Settings): set in `options.txt` whenever the
/// console's language is not the one last set (kept in `system-language.txt`), so a language
/// chosen in the game's options stays until the console's changes.
fn follow_system_language(game_dir: &Path) {
    let Some(language) = nx_sys::system_language() else { return };
    let marker = Path::new(super::DATA_DIR).join("system-language.txt");
    if std::fs::read_to_string(&marker).is_ok_and(|last| last.trim() == language) {
        return;
    }
    let path = game_dir.join("options.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().filter(|l| !l.starts_with("lang:")).map(str::to_owned).collect();
    lines.insert(0, format!("lang:{language}"));
    match std::fs::write(&path, lines.join("\n") + "\n") {
        Ok(()) => {
            log!("language: the console's, {language}");
            let _ = std::fs::write(marker, language);
        },
        Err(e) => log!("{}: {e}", path.display()),
    }
}

/// The controller's button guide on the screen's left (A Sauter, R3 S'accroupir...) off, once
/// (build 45): Options > Graphismes > Interface turns it back on.
fn guide_off_once(game_dir: &Path) {
    let marker = Path::new(super::DATA_DIR).join("guide-off.done");
    if marker.exists() {
        return;
    }
    let path = game_dir.join("horizon-controller.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<&str> = text.lines().filter(|l| !l.starts_with("gameplayGuide:")).collect();
    lines.push("gameplayGuide:off");
    match std::fs::write(&path, lines.join("\n") + "\n") {
        Ok(()) => {
            let _ = std::fs::write(marker, "");
        },
        Err(e) => log!("{}: {e}", path.display()),
    }
}

/// The game's folders and first settings, before the launcher or the game reads them.
pub fn prepare(paths: &Paths) {
    for dir in [&paths.game_dir, &paths.home] {
        if let Err(e) = std::fs::create_dir_all(dir) {
            log!("{}: {e}", dir.display());
        }
    }
    first_options(&paths.game_dir);
    follow_system_language(&paths.game_dir);
    guide_off_once(&paths.game_dir);
}

/// Runs the game until it quits, with the player's Microsoft session when there is one
/// (online servers), else under their name (offline servers only), and `options` from the
/// launcher (a world or a server to open at once). Returns only when it has.
pub fn run(paths: &Paths, session: Option<super::session::Session>, options: Vec<String>) {
    if let Some(thread) = start(paths, session, options) {
        finish(thread);
    }
}

/// Waits for the game's main thread to end.
pub fn finish(thread: std::thread::JoinHandle<()>) {
    if thread.join().is_err() {
        log!("game: the main thread panicked");
    }
}

/// Starts the game on its own main thread, as `run` does, and returns it at once: the launcher
/// shows its loading screen meanwhile.
pub fn start(paths: &Paths, session: Option<super::session::Session>, options: Vec<String>) -> Option<std::thread::JoinHandle<()>> {
    let mut args = launch_args();
    args.extend(options);
    // The PC sends files before the game reads them (`switch/test-console.ps1 -Envoyer`).
    if let Some(i) = args.iter().position(|a| a == "--wait-for-pc") {
        args.remove(i);
        super::remote::wait_for_go(Duration::from_secs(120));
    }
    prepare(paths);
    // SAFETY: set before any other thread of the game exists.
    unsafe {
        std::env::set_var("HORIZON_HOME", &paths.home);
        // std cannot count the cores on Horizon OS: an application has three (0 to 2).
        std::env::set_var("HORIZON_WORKER_THREADS", "3");
        // Every named startup step with its time: where a slow or stuck start stops.
        std::env::set_var("HORIZON_STARTUP_TRACE", paths.home.join("startup-trace.txt"));
        // The frame of the launcher's quality (winit's Switch window).
        if let Some((width, height)) = super::launcher::saved_quality().frame() {
            std::env::set_var("YOULAUNCHER_SWITCH_FRAME", format!("{width}x{height}"));
        }
    }
    // On the SD card's device: `/switch/…` paths resolve there from now on.
    if let Err(e) = std::env::set_current_dir(Path::new(super::DATA_DIR).join("game")) {
        log!("game: cannot enter the game folder: {e}");
    }

    let mut command = Command::new(Path::new(super::DATA_DIR).join("YOUlauncher-Horizon.nro"));
    command.arg("--resources").arg(&paths.resources).arg("--game-dir").arg(&paths.game_dir);
    // The engine reads the session file, then deletes it (as from the PC's bridge).
    match session.as_ref().and_then(|s| Some((s.name.clone(), s.launch_file(&paths.home)?))) {
        Some((name, file)) => {
            log!("game: resources {}, game dir {}, Microsoft account {name}", paths.resources.display(), paths.game_dir.display());
            command.arg("--session-file").arg(file);
        },
        None => {
            let name = player_name();
            log!("game: resources {}, game dir {}, player {name} (offline)", paths.resources.display(), paths.game_dir.display());
            command.arg("--name").arg(&name);
        },
    }
    if super::remote::started() {
        // The PC's screenshots and game commands (remote.rs) go through the engine's control
        // endpoint, on 127.0.0.1 only. An endpoint left by an earlier run would answer nothing.
        let _ = std::fs::remove_file(super::remote::CONTROL);
        command.arg("--control-socket").arg(super::remote::CONTROL);
    }
    if !args.is_empty() {
        log!("game: launch options {args:?}");
        let smoke = args.iter().position(|a| a == "--smoke-report").and_then(|i| args.get(i + 1)).map(PathBuf::from);
        let benchmarks = args.iter().any(|a| a == "--benchmark").then(|| paths.game_dir.join("benchmarks"));
        let _ = REPORTS.set(Reports { smoke, benchmarks, since: SystemTime::now() });
        command.args(&args);
    }

    // Once per process: a second game (after "Quit Game" and the launcher) keeps them.
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        watch_memory(paths.home.clone());
        super::boost::start();
        super::pad::install();
        // "Open Pack Folder" in the game: the PC sends its packs there (transfer.rs).
        let _ = horizon_client::desktop::FOLDER_HANDLER.set(super::transfer::game_folder);
        let _ = horizon_client::desktop::FOLDER_STATUS.set(super::transfer::game_status);
        // "Open World Folder" (and the backups'): the same exchange, the world then goes to the
        // PC from YOUlauncher > Comptes > Nintendo Switch (transfer.rs `open_on_pc`).
        let _ = super::transfer::GAME_DIR.set(paths.game_dir.clone());
        let _ = horizon_client::desktop::OPEN_PATH.set(super::transfer::open_on_pc);
    });
    // A world loads for minutes without a button pressed: no auto-sleep meanwhile, nor while
    // the PC tests the game (test-console.ps1).
    let rc = unsafe { nx_sys::appletSetMediaPlaybackState(true) };
    if rc != 0 {
        log!("auto-sleep: appletSetMediaPlaybackState failed ({rc:#x})");
    }

    // The engine's threads take the guest-sized stack (horizon-guest-stack); its main one too.
    let game = horizon_guest_stack::builder()
        .name("main".into())
        .spawn(move || {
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
                horizon_client::entry::CodeRuntime {
                    initialize: |_| {},
                    refusal: |_| None,
                    startup_refused: |_| false,
                },
                startup,
            );
        });
    match game {
        Ok(thread) => Some(thread),
        Err(e) => {
            log!("game: cannot start its main thread: {e}");
            None
        },
    }
}

/// Logs the heap every 30 s: libnx gives the whole memory to newlib's heap at start, so the
/// system's "used memory" is always full; newlib's own count is what the game holds (OpenGL's
/// buffers included: switch-mesa takes them from the same heap), less the region of Rust's small
/// blocks (nx-sys tcache.c, taken from newlib whole) but for the part of it handed out. With it,
/// the frames shown per second over those 30 s (frames.rs), and the most the GPU's submissions
/// held (nx-sys gpu_guard.c).
///
/// Once frames have been shown, 20 s without one is a stall: the threads are sampled for 2 s
/// (nx-sys `sample`, the blocked ones included) into `home/stall-samples.bin`, once a stall, which
/// switch/tools/samples.py reads (`console.ps1 recuperer home/stall-samples.bin`).
///
/// Frames shown, but under 20 a second for two lines in a row (a minute: not a world loading): the
/// threads are sampled for 4 s into `home/slow-samples.bin`, once a run, for where a slow server
/// (evolucraft, 16 frames/s with its resource pack, build 53) spends its time.
fn watch_memory(home: PathBuf) {
    const MIB: usize = 1 << 20;
    const LOOK: Duration = Duration::from_secs(5);
    const LOOKS_PER_LINE: u32 = 6;
    const STALL: Duration = Duration::from_secs(20);
    let total = nx_sys::total_memory() as usize / MIB;
    let watcher = std::thread::Builder::new().name("memory watch".into()).spawn(move || {
        let mut peak = 0;
        let mut last = (std::time::Instant::now(), super::frames::shown());
        // The last time the count of frames moved, and whether this stall was sampled.
        let mut moved = last;
        let mut sampled = false;
        let (mut slow_lines, mut slow_sampled) = (0u32, false);
        let mut kicks = [0u32; 16];
        for look in 0u32.. {
            let mut now_kicks = [0u32; 16];
            unsafe { nx_sys::nx_gpu_kick_stats(now_kicks.as_mut_ptr()) };
            if now_kicks[..3] != kicks[..3] || now_kicks[5] != kicks[5] {
                log_kicks(&now_kicks);
                kicks = now_kicks;
            }
            let shown = super::frames::shown();
            if shown != moved.1 {
                moved = (std::time::Instant::now(), shown);
                sampled = false;
            } else if shown > 0 && !sampled && moved.0.elapsed() >= STALL {
                sampled = true;
                log!("stall: no frame for {} s; the threads sampled for 2 s", moved.0.elapsed().as_secs());
                let bytes: Vec<u8> = nx_sys::sample(2.0, 50).iter().flat_map(|w| w.to_le_bytes()).collect();
                let path = home.join("stall-samples.bin");
                match std::fs::write(&path, &bytes) {
                    Ok(()) => log!("stall: {} ({} bytes)", path.display(), bytes.len()),
                    Err(e) => log!("stall: {}: {e}", path.display()),
                }
            }
            if look % LOOKS_PER_LINE == 0 {
                let heap = unsafe { nx_sys::mallinfo() };
                let (mut region, mut carved) = (0, 0);
                unsafe { nx_sys::nx_heap_stats(&mut region, &mut carved) };
                let in_use = (heap.uordblks as usize).saturating_sub(region) + carved;
                peak = peak.max(in_use);
                let now = (std::time::Instant::now(), shown);
                let rate = (now.1 - last.1) as f64 / now.0.duration_since(last.0).as_secs_f64().max(1e-3);
                last = now;
                let mut gpu = [0u32; 5];
                unsafe { nx_sys::nx_gpu_push_stats(gpu.as_mut_ptr()) };
                slow_lines = if rate > 0.5 && rate < 20.0 { slow_lines + 1 } else { 0 };
                if slow_lines >= 2 && !slow_sampled {
                    slow_sampled = true;
                    log!("slow: {rate:.1} frames/s for a minute; the threads sampled for 4 s");
                    let bytes: Vec<u8> = nx_sys::sample(4.0, 50).iter().flat_map(|w| w.to_le_bytes()).collect();
                    let path = home.join("slow-samples.bin");
                    match std::fs::write(&path, &bytes) {
                        Ok(()) => log!("slow: {} ({} bytes)", path.display(), bytes.len()),
                        Err(e) => log!("slow: {}: {e}", path.display()),
                    }
                }
                let odd = if gpu[4] > 0 { format!(", {} counts unlike the library's (guard aside)", gpu[4]) } else { String::new() };
                log!(
                    "memory: {} MiB in use (peak {} MiB), heap {} MiB, process {} MiB; {rate:.1} frames/s; GPU submissions: at most {}/512 entries, {}/1024 buffers, {} sent early, {} rescued{odd}",
                    in_use / MIB,
                    peak / MIB,
                    heap.arena / MIB,
                    total,
                    gpu[0],
                    gpu[1],
                    gpu[2],
                    gpu[3]
                );
            }
            std::thread::sleep(LOOK);
        }
    });
    if let Err(e) = watcher {
        log!("memory: no watcher: {e}");
    }
}

/// A Result of the system as libnx writes it: module and description.
fn result(rc: u32) -> String {
    format!("0x{rc:x} (module {}, description {})", rc & 0x1ff, (rc >> 9) & 0x1fff)
}

/// What nx-sys gpu_guard.c saw of the GPU submissions that failed (`nx_gpu_kick_stats`).
fn log_kicks(k: &[u32; 16]) {
    log!(
        "gpu: {} submissions failed, {} sent on a later try, {} dropped; first answer {}, last {}; {} entries left out{}",
        k[0],
        k[1],
        k[2],
        result(k[3]),
        result(k[4]),
        k[5],
        if k[5] > 0 { format!(" (last answer {})", result(k[6])) } else { String::new() }
    );
    if k[0] > 0 {
        let notification = if k[15] & 1 != 0 {
            format!("info32 {} info16 {} status 0x{:x}", k[7], k[8], k[9])
        } else {
            "not read".to_owned()
        };
        let info = if k[15] & 2 != 0 {
            format!("type {} info 0x{:x} 0x{:x} 0x{:x} 0x{:x}", k[10], k[11], k[12], k[13], k[14])
        } else {
            "not read".to_owned()
        };
        log!("gpu: the channel's report at the first failure: notification {notification}; error info {info}");
    }
}
