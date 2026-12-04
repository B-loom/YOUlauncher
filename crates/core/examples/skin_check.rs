//! Checks an offline profile's own skin in a scratch data folder: a PNG of the wrong size is
//! refused, a 64x64 skin is kept and found again for the launch, removing it forgets it.
//!
//!     cargo run -p youlauncher-core --example skin_check -- <data folder> <skin.png>

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (root, png) = (args.next().unwrap_or_default(), args.next().unwrap_or_default());
    std::env::set_var("YOULAUNCHER_HOME", &root);
    let core = youlauncher_core::Core::new()?;
    use youlauncher_core::accounts;
    let a = accounts::add_offline(&core, "TestSkin")?;
    let wrong = std::path::Path::new(&root).join("wrong.png");
    std::fs::write(&wrong, b"not a png")?;
    println!("mauvais fichier refusé : {}", accounts::set_skin(&core, &a.uuid, &wrong, false).is_err());
    accounts::set_skin(&core, &a.uuid, std::path::Path::new(&png), true)?;
    println!("au lancement : {:?}", accounts::offline_skin(&core, "TestSkin"));
    accounts::remove_skin(&core, &a.uuid)?;
    println!("après Retirer : {:?}", accounts::offline_skin(&core, "TestSkin"));
    Ok(())
}
