//! Creates a "Rust 1.19.2" instance (once: the Rust client, Leafish, on Minecraft 1.19.2) and starts
//! it as the JOUER button does, with an offline profile and no server: the game opens on its title
//! screen (Solo, Multijoueur). After `secs` seconds (default 30) it prints the log and leaves the game
//! running.
//!
//!     YOULAUNCHER_MULTI_EXE=target/release/youlauncher-multi.exe cargo run -p youlauncher-core --example rust1192_setup -- 30

use std::time::Duration;

use youlauncher_core::instance::{self, Instance};
use youlauncher_core::Core;

fn main() -> anyhow::Result<()> {
    let secs: u64 = std::env::args().nth(1).map(|p| p.parse()).transpose()?.unwrap_or(30);
    let core = Core::new()?;
    let inst = match instance::list(&core.dirs).into_iter().find(|i| i.is_multi() && i.minecraft == "1.19.2") {
        Some(i) => i,
        None => instance::create(&core.dirs, Instance::new_multi("Rust 1.19.2", "1.19.2"))?,
    };
    println!("Instance : {} ({})", inst.name, inst.id);
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        let job = core.jobs.start(format!("Lancement de {}", inst.name), None);
        let session = youlauncher_core::accounts::local_session("Joueur");
        let opts = youlauncher_core::launch::Options { server: None };
        let game = youlauncher_core::launch::launch(&core, &job, &inst, session, opts).await?;
        tokio::time::sleep(Duration::from_secs(secs)).await;
        let running = game.is_running();
        for l in game.log_lines().iter().filter(|l| !l.contains("DEBUG") && !l.contains("TRACE")).take(30) {
            println!("  log: {l}");
        }
        core.jobs.finish(&job, &Ok::<(), anyhow::Error>(()));
        println!("{}", if running { "LANCEMENT OK" } else { "LANCEMENT ÉCHEC" });
        Ok(())
    })
}
