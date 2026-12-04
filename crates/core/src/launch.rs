//! Starting Minecraft: Java Edition. This is a JVM process: YOUlauncher builds the class path
//! and the arguments the version JSON describes, starts Java in the instance's own folder and
//! keeps its output for the log view.

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::{bail, Context, Result};

use crate::accounts::Session;
use crate::download::Verify;
use crate::instance::{self, Instance};
use crate::jobs::Job;
use crate::version::{self, Features, VersionJson};
use crate::{assets, install, util, Core};

const LOG_LINES: usize = 3000;

pub struct RunningGame {
    pub instance_id: String,
    pub instance_name: String,
    pub started: Instant,
    child: Mutex<Child>,
    log: Mutex<VecDeque<String>>,
    exit: Mutex<Option<String>>,
    /// Exited with an error code (a crash, as opposed to the player closing the game).
    failed: AtomicBool,
}

impl RunningGame {
    pub fn is_running(&self) -> bool {
        let mut child = self.child.lock().expect("child lock");
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut exit = self.exit.lock().expect("exit lock");
                if exit.is_none() {
                    self.failed.store(!status.success(), Ordering::Relaxed);
                    *exit = Some(match status.code() {
                        Some(0) => "Jeu fermé normalement".into(),
                        Some(c) => format!("Le jeu s'est arrêté avec le code {c}"),
                        None => "Le jeu a été arrêté".into(),
                    });
                }
                false
            }
            Ok(None) => true,
            Err(_) => false,
        }
    }
    pub fn exit_message(&self) -> Option<String> {
        self.exit.lock().expect("exit lock").clone()
    }
    /// Whether the game has exited with an error code.
    pub fn failed(&self) -> bool {
        !self.is_running() && self.failed.load(Ordering::Relaxed)
    }
    /// The last `n` lines of the game's output.
    pub fn log_tail(&self, n: usize) -> Vec<String> {
        let log = self.log.lock().expect("log lock");
        log.iter().skip(log.len().saturating_sub(n)).cloned().collect()
    }
    pub fn kill(&self) -> Result<()> {
        self.child.lock().expect("child lock").kill().context("Impossible d'arrêter le jeu")
    }
    pub fn log_lines(&self) -> Vec<String> {
        self.log.lock().expect("log lock").iter().cloned().collect()
    }
    fn push(&self, line: String) {
        let mut log = self.log.lock().expect("log lock");
        if log.len() >= LOG_LINES {
            log.pop_front();
        }
        log.push_back(line);
    }
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Join this server right away.
    pub server: Option<(String, u16)>,
}

/// Installs what is missing, then starts the instance with its engine.
pub async fn launch(core: &Arc<Core>, job: &Job, inst: &Instance, session: Session, opts: Options) -> Result<Arc<RunningGame>> {
    if inst.horizon_build().is_some() {
        let game = crate::horizon::launch(core, job, inst, session, opts).await?;
        core.games.lock().expect("games lock").push(game.clone());
        return Ok(game);
    }
    if inst.is_rust189() {
        let game = crate::rust189::launch(core, job, inst, session, opts).await?;
        core.games.lock().expect("games lock").push(game.clone());
        return Ok(game);
    }
    if inst.is_multi() {
        let game = crate::multi::launch(core, job, inst, session, opts).await?;
        core.games.lock().expect("games lock").push(game.clone());
        return Ok(game);
    }
    if inst.is_rustcraft() {
        let game = crate::rustcraft::launch(core, job, inst, session, opts).await?;
        core.games.lock().expect("games lock").push(game.clone());
        return Ok(game);
    }
    if inst.is_pomme() {
        let game = crate::pomme::launch(core, job, inst, session, opts).await?;
        core.games.lock().expect("games lock").push(game.clone());
        return Ok(game);
    }
    bail!("{}", JAVA_EDITION_REMOVED);
}

/// Why Minecraft: Java Edition no longer starts from YOUlauncher.
pub const JAVA_EDITION_REMOVED: &str = "YOUlauncher ne lance plus Minecraft: Java Edition. Joue aux versions officielles avec le launcher officiel de Mojang et ton compte Microsoft.";

#[allow(dead_code)]
async fn launch_java(core: &Arc<Core>, job: &Job, inst: &Instance, session: Session, opts: Options) -> Result<Arc<RunningGame>> {
    let prepared = install::prepare(core, job, inst, Verify::Size).await?;
    job.check()?;
    job.set_stage("Démarrage du jeu…");
    let core2 = core.clone();
    let inst2 = inst.clone();
    let game = tokio::task::spawn_blocking(move || start(&core2, &inst2, &prepared.version, &prepared.java, &session, &opts))
        .await
        .context("Lancement interrompu")??;
    core.games.lock().expect("games lock").push(game.clone());
    Ok(game)
}

fn start(core: &Arc<Core>, inst: &Instance, v: &VersionJson, java: &Path, session: &Session, opts: &Options) -> Result<Arc<RunningGame>> {
    let dirs = &core.dirs;
    let settings = core.settings();
    let game_dir = inst.game_dir(dirs);
    std::fs::create_dir_all(&game_dir)?;
    let libs = v.resolve_libraries(dirs)?;

    let natives = dirs.natives(&v.id);
    extract_natives(&libs.natives, &natives)?;

    let asset_id = v.asset_id();
    let mut assets_root = dirs.assets();
    let mut game_assets = dirs.assets().join("virtual").join("legacy");
    if let Ok(index) = assets::read_index(dirs, &util::slug(&asset_id)) {
        if let Some(dir) = assets::prepare_legacy(dirs, &asset_id, &index, &game_dir)? {
            if index.is_virtual {
                assets_root = dir.clone();
            }
            game_assets = dir;
        }
    }

    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut classpath: Vec<PathBuf> = Vec::new();
    for p in libs.classpath_paths().into_iter().chain([dirs.version_jar(&inst.minecraft)]) {
        if !classpath.contains(&p) {
            classpath.push(p);
        }
    }
    let classpath = classpath.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(sep);

    let fullscreen = inst.fullscreen.unwrap_or(settings.fullscreen);
    let width = inst.width.unwrap_or(settings.width);
    let height = inst.height.unwrap_or(settings.height);

    let modern = v.arguments.as_ref().map(|a| !a.game.is_empty()).unwrap_or(false);
    let quick_play = modern
        && v.arguments.as_ref().is_some_and(|a| {
            version::expand_args(&a.game, &all_features()).iter().any(|s| s.contains("${quickPlayMultiplayer}"))
        });
    let mut features = Features::new();
    features.insert("has_custom_resolution".into(), !fullscreen);
    if opts.server.is_some() && quick_play {
        features.insert("is_quick_play_multiplayer".into(), true);
    }

    let vars: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", session.name.clone()),
        ("version_name", v.id.clone()),
        ("game_directory", game_dir.display().to_string()),
        ("assets_root", assets_root.display().to_string()),
        ("game_assets", game_assets.display().to_string()),
        ("assets_index_name", asset_id.clone()),
        ("auth_uuid", session.uuid.clone()),
        ("auth_access_token", session.access_token.clone()),
        ("auth_session", format!("token:{}:{}", session.access_token, session.uuid)),
        ("clientid", session.client_id.clone()),
        ("auth_xuid", "0".into()),
        ("user_type", session.user_type.into()),
        ("user_properties", "{}".into()),
        ("version_type", v.kind.clone().unwrap_or_else(|| "release".into())),
        ("natives_directory", natives.display().to_string()),
        ("launcher_name", "YOUlauncher".into()),
        ("launcher_version", crate::VERSION.into()),
        ("classpath", classpath),
        ("classpath_separator", sep.into()),
        ("library_directory", dirs.libraries().display().to_string()),
        ("resolution_width", width.to_string()),
        ("resolution_height", height.to_string()),
        ("quickPlayMultiplayer", opts.server.as_ref().map(|(h, p)| format!("{h}:{p}")).unwrap_or_default()),
        ("quickPlayPath", game_dir.join("quickPlay").join("log.json").display().to_string()),
    ]);
    // Left to right, once: a substituted value is never scanned again. Unknown keys stay as
    // written, like the official launcher.
    let subst = |s: &str| -> String {
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(start) = rest.find("${") {
            out.push_str(&rest[..start]);
            match rest[start..].find('}') {
                Some(end) => {
                    let key = &rest[start + 2..start + end];
                    match vars.get(key) {
                        Some(v) => out.push_str(v),
                        None => out.push_str(&rest[start..start + end + 1]),
                    }
                    rest = &rest[start + end + 1..];
                }
                None => {
                    out.push_str(&rest[start..]);
                    rest = "";
                }
            }
        }
        out.push_str(rest);
        out
    };

    let min = inst.min_ram_mb.unwrap_or(settings.min_ram_mb);
    let max = inst.max_ram_mb.unwrap_or(settings.max_ram_mb).max(min);
    let mut args: Vec<String> = vec![format!("-Xms{min}M"), format!("-Xmx{max}M")];
    args.extend(split_args(inst.jvm_args.as_deref().unwrap_or(&settings.jvm_args)));
    if let Some(log) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        let file = dirs.assets().join("log_configs").join(&log.file.id);
        if file.is_file() {
            args.push(log.argument.replace("${path}", &file.display().to_string()));
        }
    }
    match v.arguments.as_ref().filter(|a| !a.jvm.is_empty()) {
        Some(a) => args.extend(version::expand_args(&a.jvm, &features).iter().map(|s| subst(s))),
        None => {
            if cfg!(windows) {
                args.push("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".into());
            }
            args.push(subst("-Djava.library.path=${natives_directory}"));
            args.push("-cp".into());
            args.push(subst("${classpath}"));
        }
    }
    args.push(v.main_class.clone().context("Version sans classe principale")?);
    if modern {
        let game = &v.arguments.as_ref().expect("modern").game;
        args.extend(version::expand_args(game, &features).iter().map(|s| subst(s)));
    } else if let Some(legacy) = &v.minecraft_arguments {
        args.extend(legacy.split_whitespace().map(subst));
        if !fullscreen {
            args.extend(["--width".into(), width.to_string(), "--height".into(), height.to_string()]);
        }
    }
    if fullscreen {
        args.push("--fullscreen".into());
    }
    if let Some((host, port)) = &opts.server {
        if !quick_play {
            args.extend(["--server".into(), host.clone(), "--port".into(), port.to_string()]);
        }
    }

    let mut cmd = Command::new(java);
    cmd.args(&args).current_dir(&game_dir);
    let shown = args.iter().map(|a| a.replace(&session.access_token, "•••")).collect::<Vec<_>>().join(" ");
    spawn(
        core,
        inst,
        cmd,
        Spawn {
            program: java.to_path_buf(),
            shown_args: shown,
            secret: session.access_token.clone(),
            stdin: None,
            header: vec![format!("[YOUlauncher] Java : {}", java.display()), format!("[YOUlauncher] Dossier : {}", game_dir.display())],
            on_exit: None,
        },
    )
}

/// What [`spawn`] needs besides the command.
pub(crate) struct Spawn {
    pub program: PathBuf,
    /// The command line for the log file, secrets masked.
    pub shown_args: String,
    /// A value never written to the log (the access token).
    pub secret: String,
    /// Written to the game's standard input, then closed (Horizon's `--session-stdin`).
    pub stdin: Option<String>,
    pub header: Vec<String>,
    /// Run once the game has exited (stopping the local server of a solo world).
    pub on_exit: Option<Box<dyn FnOnce() + Send>>,
}

/// Starts a game process: output to the log view and `logs/youlauncher-latest.log`, play time
/// counted when it exits. Shared by Java Edition and Horizon.
pub(crate) fn spawn(core: &Arc<Core>, inst: &Instance, mut cmd: Command, s: Spawn) -> Result<Arc<RunningGame>> {
    let dirs = &core.dirs;
    let logs = inst.dir(dirs).join("logs");
    std::fs::create_dir_all(&logs)?;
    let mut log_file = std::fs::File::create(logs.join("youlauncher-latest.log")).ok();
    if let Some(f) = log_file.as_mut() {
        let _ = writeln!(f, "[YOUlauncher] {} {}", s.program.display(), s.shown_args);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(if s.stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut on_exit = s.on_exit;
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            if let Some(f) = on_exit.take() {
                f();
            }
            return Err(e).with_context(|| format!("Impossible de démarrer {}", s.program.display()));
        }
    };
    if let (Some(text), Some(mut stdin)) = (s.stdin, child.stdin.take()) {
        // Dropping stdin closes it, which tells the game the JSON is complete.
        stdin.write_all(text.as_bytes()).context("Impossible de transmettre la session au jeu")?;
    }
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let game = Arc::new(RunningGame {
        instance_id: inst.id.clone(),
        instance_name: inst.name.clone(),
        started: Instant::now(),
        child: Mutex::new(child),
        log: Mutex::new(VecDeque::new()),
        exit: Mutex::new(None),
        failed: AtomicBool::new(false),
    });
    for line in s.header {
        game.push(line);
    }
    let file = Arc::new(Mutex::new(log_file));
    for stream in [stdout.map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), stderr.map(|s| Box::new(s) as Box<_>)]
        .into_iter()
        .flatten()
    {
        let game = game.clone();
        let file = file.clone();
        let token = s.secret.clone();
        std::thread::spawn(move || {
            let mut level = String::new();
            for line in util::lossy_lines(stream) {
                let line = if token.len() > 8 { line.replace(&token, "•••") } else { line };
                if let Some(f) = file.lock().expect("log file lock").as_mut() {
                    let _ = writeln!(f, "{line}");
                }
                if let Some(shown) = readable(&line, &mut level) {
                    game.push(shown);
                }
            }
        });
    }

    let mut inst_after = inst.clone();
    inst_after.last_played = Some(util::now_unix());
    instance::save(dirs, &inst_after).ok();
    core.update_settings(|s| s.last_instance = Some(inst.id.clone())).ok();
    let watch = game.clone();
    let dirs = dirs.clone();
    std::thread::spawn(move || {
        while watch.is_running() {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        if let Some(f) = on_exit {
            f();
        }
        if let Ok(mut i) = instance::load(&dirs, &watch.instance_id) {
            i.play_time_secs += watch.started.elapsed().as_secs();
            instance::save(&dirs, &i).ok();
        }
        if let Some(msg) = watch.exit_message() {
            watch.push(format!("[YOUlauncher] {msg}"));
        }
    });
    Ok(game)
}
/// Mojang's logging configuration prints log4j XML events; the log view shows them as
/// "[LEVEL] message" lines (the file keeps the raw output).
fn readable(line: &str, level: &mut String) -> Option<String> {
    let t = line.trim_start();
    if let Some(rest) = t.strip_prefix("<log4j:Event") {
        *level = rest.split("level=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("").to_string();
        return None;
    }
    if t.starts_with("</log4j:Event>") || t.starts_with("]]></log4j:Throwable>") {
        return None;
    }
    if let Some(rest) = t.strip_prefix("<log4j:Message><![CDATA[") {
        let msg = rest.trim_end_matches("]]></log4j:Message>");
        return Some(format!("[{level}] {msg}"));
    }
    if let Some(rest) = t.strip_prefix("<log4j:Throwable><![CDATA[") {
        return Some(rest.to_string());
    }
    Some(line.to_string())
}

/// Every feature on: used to see which arguments a version can take.
fn all_features() -> Features {
    ["has_custom_resolution", "has_quick_plays_support", "is_quick_play_multiplayer", "is_quick_play_singleplayer", "is_quick_play_realms"]
        .into_iter()
        .map(|k| (k.to_string(), true))
        .collect()
}

/// Splits user JVM arguments on spaces, keeping "quoted values" together.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn extract_natives(natives: &[version::Native], dir: &Path) -> Result<()> {
    if natives.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    for n in natives {
        let file = std::fs::File::open(&n.file.path)
            .with_context(|| format!("Bibliothèque native absente : {}", n.file.path.display()))?;
        let mut zip = zip::ZipArchive::new(file).context("Bibliothèque native illisible")?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().to_string();
            if name.starts_with("META-INF/") || n.exclude.iter().any(|e| name.starts_with(e.as_str())) {
                continue;
            }
            let target = util::safe_join(dir, &name)?;
            // Already there (and possibly loaded by a running game): keep it.
            if target.metadata().map(|m| m.len() == entry.size()).unwrap_or(false) {
                continue;
            }
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut out = std::fs::File::create(&target)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log4j_events_become_lines() {
        let mut level = String::new();
        assert_eq!(readable(r#"<log4j:Event logger="a" timestamp="1" level="WARN" thread="main">"#, &mut level), None);
        assert_eq!(readable("  <log4j:Message><![CDATA[Hello]]></log4j:Message>", &mut level).as_deref(), Some("[WARN] Hello"));
        assert_eq!(readable("</log4j:Event>", &mut level), None);
        assert_eq!(readable("[12:00:00] plain", &mut level).as_deref(), Some("[12:00:00] plain"));
    }

    #[test]
    fn splits_quoted_args() {
        assert_eq!(split_args(r#"-XX:+UseG1GC  -Dname="a b""#), vec!["-XX:+UseG1GC", "-Dname=a b"]);
        assert!(split_args("   ").is_empty());
    }
}
