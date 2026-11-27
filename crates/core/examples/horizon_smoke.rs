//! End-to-end check of the Horizon engine: imports a build folder, prepares its resources from
//! the Minecraft 26.3 that YOUlauncher installed, starts the native game with an offline profile
//! (Horizon's developer single player), waits, then stops it.
//!
//!     YOULAUNCHER_HOME=target/smoke-home cargo run -p youlauncher-core --example horizon_smoke -- <build folder>
//!
//! Developer check: it prepares as a Microsoft owner would (from YOUlauncher's own 26.3), since
//! this machine's official launcher has no 26.3 to prepare from.

use std::time::{Duration, Instant};

use youlauncher_core::instance::{self, Instance};
use youlauncher_core::{accounts, horizon, launch, Core};

fn main() -> anyhow::Result<()> {
    let folder = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: horizon_smoke <dossier du build>"))?;
    let core = Core::new()?;
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        let build = match horizon::list(&core).into_iter().next() {
            Some(b) => b,
            None => horizon::import_folder(&core, std::path::Path::new(&folder), None)?,
        };
        println!("Build : {} (Minecraft {}, Java {} pour la préparation)", build.label(), build.minecraft, build.java_major);
        let job = core.jobs.start("horizon smoke", None);
        let progress = {
            let job = job.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    println!("  {} — {:.0} %", job.stage(), job.fraction() * 100.0);
                }
            })
        };
        let started = Instant::now();
        let prepared = horizon::prepare(&core, &job, &build, true).await;
        progress.abort();
        let res = prepared?;
        println!("Ressources prêtes en {:.0} s : {}", started.elapsed().as_secs_f32(), res.display());

        let inst = match instance::list(&core.dirs).into_iter().find(|i| i.horizon_build() == Some(build.id.as_str())) {
            Some(i) => i,
            None => instance::create(&core.dirs, Instance::new_horizon("smoke Horizon", &build.minecraft, &build.id))?,
        };
        let account = accounts::add_offline(&core, "YOUsmoke")?;
        let session = accounts::session(&core, &account).await?;
        let game = launch::launch(&core, &job, &inst, session, launch::Options::default()).await?;
        println!("horizon-client démarré, attente de 45 s…");
        let deadline = Instant::now() + Duration::from_secs(45);
        while Instant::now() < deadline && game.is_running() {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        let running = game.is_running();
        for l in game.log_lines().iter().rev().take(20).collect::<Vec<_>>().into_iter().rev() {
            println!("  | {l}");
        }
        let _ = game.kill();
        core.jobs.finish(&job, &Ok::<(), anyhow::Error>(()));
        if running {
            println!("HORIZON SMOKE OK : le jeu natif Rust tournait encore après 45 s.");
            Ok(())
        } else {
            anyhow::bail!("HORIZON SMOKE ÉCHEC : {}", game.exit_message().unwrap_or_default())
        }
    })
}
