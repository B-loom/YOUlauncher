//! Lists the worlds "Importer d'ailleurs" offers for an instance of a data folder (read only).
//!
//!     cargo run -p youlauncher-core --example worlds_elsewhere -- <data folder> [portable]

use youlauncher_core::paths::Dirs;
use youlauncher_core::{instance, worlds};

fn main() -> anyhow::Result<()> {
    let root = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: worlds_elsewhere <dossier data> [portable]"))?;
    let portable = std::env::args().any(|a| a == "portable");
    let dirs = Dirs { root: root.into(), portable };
    let inst = instance::list(&dirs).into_iter().next().ok_or_else(|| anyhow::anyhow!("aucune instance"))?;
    println!("Instance : {}", inst.name);
    for f in worlds::elsewhere(&dirs, &inst) {
        println!("{} | {} | {}", f.source, f.world.name, f.world.version.as_deref().unwrap_or("?"));
    }
    Ok(())
}
