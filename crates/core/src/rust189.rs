//! YOUlauncher 1.8.9: Minecraft 1.8.9 rewritten in Rust (`crates/rust189`, prototype in
//! creative mode). The launcher only fetches the official 1.8.9 client jar (its textures, read
//! by the engine) and starts the native `youlauncher-189` program: no JVM is involved.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{bail, Context, Result};

use crate::download::{self, FileSpec, Verify};
use crate::instance::Instance;
use crate::jobs::Job;
use crate::accounts::Session;
use crate::launch::{self, RunningGame, Spawn};
use crate::version::VersionJson;
use crate::{manifest, Core};

pub const VERSION: &str = "1.8.9";

/// The engine program: `YOULAUNCHER_189_EXE`, or next to the launcher.
pub fn exe() -> PathBuf {
    if let Some(p) = std::env::var_os("YOULAUNCHER_189_EXE") {
        return PathBuf::from(p);
    }
    let name = if cfg!(windows) { "youlauncher-189.exe" } else { "youlauncher-189" };
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).unwrap_or_else(|| PathBuf::from(name))
}

pub fn available() -> bool {
    exe().is_file()
}

/// Downloads the official 1.8.9 version JSON and client jar (hash-checked). Returns the jar.
pub async fn prepare(core: &Core, job: &Job, verify: Verify) -> Result<PathBuf> {
    let dirs = &core.dirs;
    let json = dirs.version_json(VERSION);
    if !json.is_file() || verify == Verify::Full {
        job.set_stage("Métadonnées de Minecraft 1.8.9…");
        let (m, _) = manifest::load(core).await?;
        let entry = m.find(VERSION).context("Minecraft 1.8.9 absent du manifeste officiel")?;
        download::fetch_all(&core.http, job, vec![FileSpec::new(entry.url.clone(), json.clone(), Some(entry.sha1.clone()), None)], 1, verify).await?;
    }
    let v = VersionJson::read(&json)?;
    let client = v.downloads.as_ref().and_then(|d| d.client.as_ref()).context("La version 1.8.9 ne fournit pas de client")?;
    let jar = dirs.version_jar(VERSION);
    job.set_stage("Textures du jeu 1.8.9…");
    download::fetch_all(&core.http, job, vec![FileSpec::new(client.url.clone(), jar.clone(), client.sha1.clone(), client.size)], 1, verify).await?;
    Ok(jar)
}

pub async fn launch(core: &Arc<Core>, job: &Job, inst: &Instance, session: Session, opts: launch::Options) -> Result<Arc<RunningGame>> {
    if opts.server.is_some() {
        bail!("Le moteur Rust 1.8.9 ne gère pas encore le multijoueur : il joue en solo (mode créatif).");
    }
    let program = exe();
    if !program.is_file() {
        bail!("Moteur Rust 1.8.9 introuvable ({}). Recompile YOUlauncher ou réinstalle la version portable.", program.display());
    }
    let jar = prepare(core, job, Verify::Size).await?;
    job.check()?;
    job.set_stage("Démarrage du moteur Rust 1.8.9…");
    let core2 = core.clone();
    let inst2 = inst.clone();
    tokio::task::spawn_blocking(move || -> Result<Arc<RunningGame>> {
        let settings = core2.settings();
        let game_dir = inst2.game_dir(&core2.dirs);
        let saves = game_dir.join("saves");
        std::fs::create_dir_all(&saves)?;
        let mut args: Vec<String> = vec![
            "--jar".into(),
            jar.display().to_string(),
            "--saves".into(),
            saves.display().to_string(),
            "--name".into(),
            session.name.clone(),
        ];
        if inst2.fullscreen.unwrap_or(settings.fullscreen) {
            args.push("--fullscreen".into());
        } else {
            args.extend([
                "--width".into(),
                inst2.width.unwrap_or(settings.width).to_string(),
                "--height".into(),
                inst2.height.unwrap_or(settings.height).to_string(),
            ]);
        }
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
                stdin: None,
                header: vec![
                    "[YOUlauncher] Moteur : YOUlauncher 1.8.9 — Minecraft 1.8.9 réécrit en Rust (prototype), sans JVM".into(),
                    format!("[YOUlauncher] Joueur : {} (solo, mode créatif)", session.name),
                ],
                on_exit: None,
            },
        )
    })
    .await
    .context("Lancement interrompu")?
}
