//! Sets Horizon up in a YOUlauncher data folder: imports a build folder (once), creates a
//! "Horizon 26.3" instance (once) and prepares the resources, so the next JOUER starts at once.
//! It goes through the same owner rule as the app (Minecraft installed in the official launcher).
//!
//!     cargo run -p youlauncher-core --example horizon_setup -- <build folder>

use std::time::Duration;

use youlauncher_core::instance::{self, Instance};
use youlauncher_core::{horizon, Core};

fn main() -> anyhow::Result<()> {
    let folder = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: horizon_setup <dossier du build>"))?;
    let core = Core::new()?;
    println!("Données : {}", core.dirs.root.display());
    let build = match horizon::list(&core).into_iter().next() {
        Some(b) => b,
        None => horizon::import_folder(&core, std::path::Path::new(&folder), None)?,
    };
    println!("Build : {} (Minecraft {})", build.label(), build.minecraft);
    let inst = match instance::list(&core.dirs).into_iter().find(|i| i.horizon_build() == Some(build.id.as_str())) {
        Some(i) => i,
        None => instance::create(&core.dirs, Instance::new_horizon(&format!("Horizon {}", build.minecraft), &build.minecraft, &build.id))?,
    };
    println!("Instance : {}", inst.name);
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        let job = core.jobs.start(format!("Préparation de {}", inst.name), None);
        let p = {
            let job = job.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(20)).await;
                    println!("  {} — {:.0} %", job.stage(), job.fraction() * 100.0);
                }
            })
        };
        let r = horizon::prepare(&core, &job, &build, false).await;
        p.abort();
        core.jobs.finish(&job, &r);
        let res = r?;
        println!("PRÊT : {}", res.display());
        // --play: start the instance as the app does without an account, 30 s, then stop.
        if std::env::args().any(|a| a == "--play") {
            let job = core.jobs.start(format!("Lancement de {}", inst.name), None);
            let session = youlauncher_core::accounts::local_session("Joueur");
            let game = youlauncher_core::launch::launch(&core, &job, &inst, session, Default::default()).await?;
            tokio::time::sleep(Duration::from_secs(30)).await;
            let running = game.is_running();
            let _ = game.kill();
            core.jobs.finish(&job, &Ok::<(), anyhow::Error>(()));
            println!("{}", if running { "LANCEMENT OK" } else { "LANCEMENT ÉCHEC" });
        }
        Ok(())
    })
}
