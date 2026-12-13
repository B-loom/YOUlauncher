//! `youlauncher-java-bridge.exe`: the "Java executable" of the official Minecraft Launcher's
//! "YOUlauncher Rust 26.3" installation (YOUlauncher's Comptes page adds it). The official
//! launcher signs the player in with their Microsoft account and starts "Java" with the game's
//! usual arguments, the session among them (`--username`, `--uuid`, `--accessToken`), as it does
//! for every game it launches. This program starts YOUlauncher's Rust 26.3 engine instead, on the
//! YOUlauncher instance that `youlauncher-bridge.json` (beside it) names, with that session: the
//! player's own account, online servers and their skin. The session goes to the engine through
//! `--session-file`, which the engine deletes once read; a copy goes to the system's credential
//! store only, for the Nintendo Switch (`youlauncher_core::switch`).
#![windows_subsystem = "windows"]

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const CONFIG: &str = "youlauncher-bridge.json";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A launcher that checks its Java first (`java -version`; the game's own `--version 26.3`
    // is not that).
    if args.iter().any(|a| a == "-version") {
        eprintln!("openjdk version \"25\" (YOUlauncher Rust 26.3, no Java needed)");
        return ExitCode::SUCCESS;
    }
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            // The official launcher shows the game's last output when it stops with an error.
            eprintln!("YOUlauncher: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The value after `name` in the game's arguments.
fn value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn run(args: &[String]) -> Result<u8, String> {
    let here = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = here.parent().ok_or("dossier du pont introuvable")?;
    let text = std::fs::read_to_string(dir.join(CONFIG))
        .map_err(|_| format!("{CONFIG} absent : ouvre YOUlauncher > Comptes > « Ajouter au launcher officiel »"))?;
    let config: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{CONFIG} : {e}"))?;
    let path = |key: &str| -> Result<PathBuf, String> {
        config[key].as_str().map(PathBuf::from).ok_or_else(|| format!("{CONFIG} : « {key} » manquant"))
    };
    let (game, resources, game_dir, home) = (path("game")?, path("resources")?, path("game_dir")?, path("home")?);

    let name = value(args, "--username").ok_or("le launcher officiel n'a pas donné de pseudo")?;
    let uuid = value(args, "--uuid").ok_or("le launcher officiel n'a pas donné d'UUID")?;
    let token = value(args, "--accessToken").filter(|t| t.len() > 16).ok_or(
        "le launcher officiel n'a pas donné de session Microsoft : connecte-toi dans le launcher officiel",
    )?;

    let session = serde_json::json!({ "name": name, "uuid": uuid.replace('-', ""), "access_token": token, "user_type": "msa" });
    // A copy in the system's credential store, for the Nintendo Switch (Comptes > Nintendo Switch).
    if let Err(e) = youlauncher_core::switch::keep(&session) {
        eprintln!("YOUlauncher: session pour la Switch non gardée : {e:#}");
    }
    let file = session_file();
    write_private(&file, session.to_string().as_bytes()).map_err(|e| format!("session : {e}"))?;

    std::fs::create_dir_all(&game_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let status = Command::new(&game)
        .arg("--resources")
        .arg(&resources)
        .arg("--game-dir")
        .arg(&game_dir)
        .arg("--home")
        .arg(&home)
        .arg("--session-file")
        .arg(&file)
        .current_dir(&game_dir)
        .env("HORIZON_HOME", &home)
        .status()
        .map_err(|e| format!("impossible de démarrer {} : {e}", game.display()));
    // The engine deletes it once read; not if it never started.
    let _ = std::fs::remove_file(&file);
    Ok(status?.code().map_or(1, |c| c.clamp(0, 255) as u8))
}

/// A file only this user reads, in their own temporary folder.
fn session_file() -> PathBuf {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!("youlauncher-session-{}-{stamp}.json", std::process::id()))
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)
}
