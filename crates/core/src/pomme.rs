//! PommeMC (<https://github.com/PommeMC/Client>): a Minecraft: Java Edition client written in
//! Rust by Purdze and its contributors (GPL-3.0-or-later; its `pomme-singleplayer` crate links
//! SteelMC and is AGPL-3.0-or-later). YOUlauncher is not affiliated with it; it only starts it.
//!
//! It runs as any version from 1.20 to 26.3 (`--version`: that version's game data and
//! resources, its servers joined natively, newer protocols translated). YOUlauncher installs the
//! instance's official version (hash-checked) in its shared asset store, then starts
//! `pomme-client.exe` with:
//! - `--assets-dir`: the shared store (PommeMC finds the objects there and adds its
//!   `indexes/26.3.json`);
//! - `--version`: the instance's version;
//! - `--versions-dir`: `instances/pomme/.data/versions`, where PommeMC extracts its own copy of
//!   each version's jar (kept apart from the other clients);
//! - `--game-dir`: the instance's folder (options, servers, worlds, logs, packs);
//! - `--no-update`: YOUlauncher builds PommeMC itself, so its self-update stays off.
//!
//! Microsoft sign-in: a release build of PommeMC always plays as the account signed in from
//! its own menu (tokens in the Windows credential store) and ignores accounts passed on the
//! command line, so YOUlauncher passes none.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{bail, Context, Result};

use crate::accounts::Session;
use crate::download::Verify;
use crate::instance::{Category, Instance};
use crate::jobs::Job;
use crate::launch::{self, RunningGame, Spawn};
use crate::version::VersionJson;
use crate::{install, Core};

/// The version a new PommeMC instance starts on: PommeMC's native one.
pub const VERSION: &str = "26.3";

/// Every version PommeMC can be launched as, newest first (its
/// `pomme_protocol::version::VERSIONS`).
pub const VERSIONS: [&str; 24] = [
    "26.3", "26.2", "26.1.2", "26.1.1", "26.1", "1.21.11", "1.21.10", "1.21.9", "1.21.8", "1.21.7", "1.21.6",
    "1.21.5", "1.21.4", "1.21.3", "1.21.2", "1.21.1", "1.21", "1.20.6", "1.20.5", "1.20.4", "1.20.3", "1.20.2",
    "1.20.1", "1.20",
];

/// The PommeMC folder (`pomme-client.exe`, `LICENSE`, `version.txt`): `YOULAUNCHER_POMME_DIR`, or
/// `pomme\` next to the launcher, where `packaging\build-pomme.ps1` puts it.
pub fn dir() -> PathBuf {
    if let Some(p) = std::env::var_os("YOULAUNCHER_POMME_DIR") {
        return PathBuf::from(p);
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("pomme")))
        .unwrap_or_else(|| PathBuf::from("pomme"))
}

pub fn exe() -> PathBuf {
    dir().join(if cfg!(windows) { "pomme-client.exe" } else { "pomme-client" })
}

pub fn available() -> bool {
    exe().is_file()
}

/// The installed build, as `packaging\build-pomme.ps1` recorded it (branch, commit and date).
pub fn installed_version() -> Option<String> {
    let text = std::fs::read_to_string(dir().join("version.txt")).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// The official `version` in the shared store (hash-checked): PommeMC then has every object.
pub async fn prepare(core: &Core, job: &Job, version: &str, verify: Verify) -> Result<VersionJson> {
    if !VERSIONS.contains(&version) {
        bail!("PommeMC ne sait pas jouer en Minecraft {version} (il va de 1.20 à 26.3).");
    }
    install::install_vanilla(core, job, version, verify).await
}

/// PommeMC's own extraction of the 26.3 jar, shared by its instances only.
fn versions_dir(core: &Core) -> PathBuf {
    Category::Pomme.dir(&core.dirs).join(".data").join("versions")
}

pub async fn launch(core: &Arc<Core>, job: &Job, inst: &Instance, session: Session, opts: launch::Options) -> Result<Arc<RunningGame>> {
    let program = exe();
    if !program.is_file() {
        bail!(
            "PommeMC n'est pas compilé ({} introuvable). Compile-le avec packaging\\build-pomme.ps1 (voir README_POMMEMC.md).",
            program.display()
        );
    }
    prepare(core, job, &inst.minecraft, Verify::Size).await?;
    job.check()?;
    job.set_stage("Démarrage de PommeMC…");
    let core2 = core.clone();
    let inst2 = inst.clone();
    tokio::task::spawn_blocking(move || -> Result<Arc<RunningGame>> {
        let settings = core2.settings();
        let game_dir = inst2.game_dir(&core2.dirs);
        let versions = versions_dir(&core2);
        std::fs::create_dir_all(&game_dir)?;
        std::fs::create_dir_all(&versions)?;
        let mut args: Vec<String> = vec![
            "--version".into(),
            inst2.minecraft.clone(),
            "--assets-dir".into(),
            core2.dirs.assets().display().to_string(),
            "--versions-dir".into(),
            versions.display().to_string(),
            "--game-dir".into(),
            game_dir.display().to_string(),
            "--no-update".into(),
            "--width".into(),
            inst2.width.unwrap_or(settings.width).to_string(),
            "--height".into(),
            inst2.height.unwrap_or(settings.height).to_string(),
        ];
        if let Some((host, port)) = &opts.server {
            args.extend(["--quick-access-multiplayer".into(), format!("{host}:{port}")]);
        }
        let mut cmd = std::process::Command::new(&program);
        cmd.args(&args)
            .current_dir(&game_dir)
            // Plain lines for the launcher's log view (tracing honours NO_COLOR).
            .env("NO_COLOR", "1");
        let version = installed_version().unwrap_or_else(|| "version inconnue".into());
        let mut header = vec![
            format!("[YOUlauncher] Moteur : PommeMC ({version}) — client Minecraft {} en Rust (projet tiers, GPL-3.0), sans JVM", inst2.minecraft),
            "[YOUlauncher] Compte : PommeMC gère lui-même la connexion Microsoft (menu de PommeMC, jetons dans le Gestionnaire d'identification de Windows) ; le compte du launcher ne lui est pas transmis.".into(),
        ];
        if session.user_type == "msa" {
            header.push(format!("[YOUlauncher] Connecte « {} » dans PommeMC s'il ne l'est pas encore.", session.name));
        }
        if let Some((host, port)) = &opts.server {
            header.push(format!("[YOUlauncher] Connexion directe à {host}:{port}"));
        }
        launch::spawn(
            &core2,
            &inst2,
            cmd,
            Spawn { program: program.clone(), shown_args: args.join(" "), secret: String::new(), stdin: None, header, on_exit: None },
        )
    })
    .await
    .context("Lancement interrompu")?
}
