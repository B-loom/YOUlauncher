//! Creates a "Minecraft Rust 1.8.9" instance (once) in a YOUlauncher data folder and starts it
//! exactly as the JOUER button does (no account: solo), for 15 seconds, then stops it.
//!
//!     YOULAUNCHER_189_EXE=target/release/youlauncher-189.exe cargo run -p youlauncher-core --example rust189_setup

use std::time::Duration;

use youlauncher_core::instance::{self, Instance};
use youlauncher_core::Core;

fn main() -> anyhow::Result<()> {
    let core = Core::new()?;
    println!("Données : {}", core.dirs.root.display());
    let inst = match instance::list(&core.dirs).into_iter().find(|i| i.is_rust189()) {
        Some(i) => i,
        None => instance::create(&core.dirs, Instance::new_rust189("Minecraft Rust 1.8.9"))?,
    };
    println!("Instance : {} ({})", inst.name, inst.id);
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        let job = core.jobs.start(format!("Lancement de {}", inst.name), None);
        let session = youlauncher_core::accounts::local_session("Joueur");
        let game = youlauncher_core::launch::launch(&core, &job, &inst, session, Default::default()).await?;
        tokio::time::sleep(Duration::from_secs(15)).await;
        let running = game.is_running();
        for l in game.log_lines().iter().take(6) {
            println!("  log: {l}");
        }
        let _ = game.kill();
        core.jobs.finish(&job, &Ok::<(), anyhow::Error>(()));
        println!("{}", if running { "LANCEMENT OK" } else { "LANCEMENT ÉCHEC" });
        Ok(())
    })
}
