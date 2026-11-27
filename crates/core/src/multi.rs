//! Real multiplayer in Rust: `engine-multi/`, Leafish (MIT / Apache-2.0, a fork of Stevenarella),
//! a Minecraft client written in Rust that speaks the real protocol of Minecraft 1.7.10 to 1.16.5.
//! It joins real servers (the server runs the game) with the player's Microsoft session. No JVM.
//! It has no single player: that needs a server, and none of those versions has one in Rust.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{bail, Context, Result};

use crate::accounts::Session;
use crate::instance::Instance;
use crate::jobs::Job;
use crate::launch::{self, RunningGame, Spawn};
use crate::{download, install, Core};

/// The Minecraft versions the client speaks (Leafish's protocol table), newest first.
pub const VERSIONS: [&str; 22] = [
    "1.19.2", "1.16.5", "1.16.4", "1.16.3", "1.16.2", "1.16.1", "1.16", "1.15.2", "1.15.1", "1.14.4",
    "1.14.3", "1.14.2", "1.14.1", "1.14", "1.13.2", "1.12.2", "1.11.2", "1.11", "1.10.2", "1.9.2", "1.8.9", "1.7.10",
];

/// The client program: `YOULAUNCHER_MULTI_EXE`, or next to the launcher.
pub fn exe() -> PathBuf {
    if let Some(p) = std::env::var_os("YOULAUNCHER_MULTI_EXE") {
        return PathBuf::from(p);
    }
    let name = if cfg!(windows) { "youlauncher-multi.exe" } else { "youlauncher-multi" };
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).unwrap_or_else(|| PathBuf::from(name))
}

pub fn available() -> bool {
    exe().is_file()
}

/// The JSON line the client reads on stdin (`--launcher-session`). An offline profile has no
/// token: the client then joins offline-mode servers only.
fn session_line(session: &Session) -> String {
    let token = if session.user_type == "msa" { session.access_token.as_str() } else { "" };
    let mut line = serde_json::json!({ "name": session.name, "uuid": session.uuid, "access_token": token }).to_string();
    line.push('\n');
    line
}

/// The version whose textures, models and sounds the client draws with, whatever the server's
/// version (Leafish's `RESOURCES_VERSION`).
pub const RESOURCES: &str = "1.19.2";

/// The client jar and assets the client reads, from Mojang and hash-checked, like any version.
/// Returns the jar and the asset index id.
pub async fn prepare(core: &Core, job: &Job, verify: download::Verify) -> Result<(PathBuf, String)> {
    let v = install::install_vanilla(core, job, RESOURCES, verify).await?;
    Ok((core.dirs.version_jar(RESOURCES), v.asset_id()))
}

pub async fn launch(core: &Arc<Core>, job: &Job, inst: &Instance, session: Session, opts: launch::Options) -> Result<Arc<RunningGame>> {
    let program = exe();
    if !program.is_file() {
        bail!("Client Rust multijoueur introuvable ({}). Recompile-le (packaging\\build-multi.ps1) ou réinstalle la version portable.", program.display());
    }
    let (jar, index) = prepare(core, job, download::Verify::Size).await?;
    job.check()?;
    job.set_stage("Démarrage du client Rust…");
    let core2 = core.clone();
    let inst2 = inst.clone();
    tokio::task::spawn_blocking(move || -> Result<Arc<RunningGame>> {
        let game_dir = inst2.game_dir(&core2.dirs);
        std::fs::create_dir_all(&game_dir)?;
        let mut args: Vec<String> = vec![
            "--launcher-session".into(),
            "--game-dir".into(),
            game_dir.display().to_string(),
            "--client-jar".into(),
            jar.display().to_string(),
            "--assets-dir".into(),
            core2.dirs.assets().display().to_string(),
            "--asset-index".into(),
            index,
        ];
        if let Some((host, port)) = &opts.server {
            args.extend(["--server".into(), format!("{host}:{port}")]);
        }
        let online = session.user_type == "msa";
        let mut cmd = std::process::Command::new(&program);
        cmd.args(&args).current_dir(&game_dir);
        launch::spawn(
            &core2,
            &inst2,
            cmd,
            Spawn {
                program: program.clone(),
                shown_args: args.join(" "),
                secret: session.access_token.clone(),
                stdin: Some(session_line(&session)),
                header: vec![
                    format!("[YOUlauncher] Moteur : client Rust (Leafish) — Minecraft {}, sans JVM{}", inst2.minecraft, if inst2.minecraft == "1.19.2" { " (Solo : monde Rust youlauncher-world)" } else { "" }),
                    if online {
                        format!("[YOUlauncher] Joueur : {} (compte Microsoft : serveurs en ligne et hors ligne)", session.name)
                    } else {
                        format!("[YOUlauncher] Joueur : {} (profil hors ligne : serveurs en mode hors ligne seulement)", session.name)
                    },
                ],
                on_exit: None,
            },
        )
    })
    .await
    .context("Lancement interrompu")?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_profiles_send_no_token() {
        let s = crate::accounts::local_session("Steve");
        let v: serde_json::Value = serde_json::from_str(session_line(&s).trim()).unwrap();
        assert_eq!(v["name"], "Steve");
        assert_eq!(v["access_token"], "");
    }
}
