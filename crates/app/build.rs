//! The exe's icon (`assets/icons/youlauncher.ico`, icon resource 1): without it Explorer and the
//! desktop shortcut show a blank program (YOUlauncher 1.0.1).

fn main() {
    let ico = "../../assets/icons/youlauncher.ico";
    println!("cargo:rerun-if-changed={ico}");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon(ico);
        if let Err(e) = resource.compile() {
            // A build without a resource compiler still works, without the icon.
            println!("cargo:warning=YOUlauncher.exe is built without its icon: {e}");
        }
    }
}
