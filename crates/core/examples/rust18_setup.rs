//! Creates a "Rust 1.8.9" instance (once: the Rust 26.3 engine of an installed build, on 1.8.9
//! servers) and starts it exactly as the Rejoindre button does, with an offline profile, on the
//! server given as argument (default 127.0.0.1:25565). After `secs` seconds (default 60) it prints
//! the game's log and leaves the game running.
//!
//!     cargo run -p youlauncher-core --example rust18_setup -- 127.0.0.1 25565 60

use std::time::Duration;

use youlauncher_core::instance::{self, Instance};
use youlauncher_core::Core;

fn main() -> anyhow::Result<()> {
    let host = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1".into());
    let port: u16 = std::env::args().nth(2).map(|p| p.parse()).transpose()?.unwrap_or(25565);
    let secs: u64 = std::env::args().nth(3).map(|p| p.parse()).transpose()?.unwrap_or(60);
    let core = Core::new()?;
    let all = instance::list(&core.dirs);
    let inst = match all.iter().find(|i| i.horizon_build().is_some() && i.servers.as_deref() == Some("1.8.9")) {
        Some(i) => i.clone(),
        None => {
            let base = all
                .iter()
                .find(|i| i.horizon_build().is_some())
                .ok_or_else(|| anyhow::anyhow!("aucune instance Rust 26.3 : installe le moteur d'abord"))?;
            let build = base.horizon_build().unwrap_or_default().to_owned();
            instance::create(&core.dirs, Instance::new_horizon_1_8("Rust 1.8.9", &base.minecraft, &build))?
        }
    };
    println!("Instance : {} ({}), moteur {:?}", inst.name, inst.id, inst.horizon_build());
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        let job = core.jobs.start(format!("Lancement de {}", inst.name), None);
        let session = youlauncher_core::accounts::local_session("Joueur");
        let opts = youlauncher_core::launch::Options { server: Some((host, port)) };
        let game = youlauncher_core::launch::launch(&core, &job, &inst, session, opts).await?;
        tokio::time::sleep(Duration::from_secs(secs)).await;
        let running = game.is_running();
        for l in game.log_lines().iter().filter(|l| !l.contains("DEBUG") && !l.contains("TRACE")).take(60) {
            println!("  log: {l}");
        }
        core.jobs.finish(&job, &Ok::<(), anyhow::Error>(()));
        println!("{}", if running { "LANCEMENT OK" } else { "LANCEMENT ÉCHEC" });
        Ok(())
    })
}
