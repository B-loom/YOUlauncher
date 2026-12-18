//! Links the NDK's emulated TLS (`__emutls_get_address`, compiler-rt's emutls.c) into the library.
//!
//! The app is built for ../../aarch64-linux-android.json, Rust's own Android target with
//! has-thread-local on: every `thread_local!` is then LLVM's emulated TLS, which keeps all of them
//! behind one pthread key (Rust's own target takes a key for each, and the launcher plus the game
//! ran past Android's 128 when a world started). rustc links with -nodefaultlibs, so clang's
//! builtins, where emutls lives, are not added by themselves: the library would fail to load.
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=ANDROID_NDK_HOME");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }
    let ndk = PathBuf::from(std::env::var_os("ANDROID_NDK_HOME").expect("ANDROID_NDK_HOME (activer.ps1)"));
    let clang = ndk.join("toolchains/llvm/prebuilt/windows-x86_64/lib/clang");
    let builtins = std::fs::read_dir(&clang)
        .unwrap_or_else(|e| panic!("{}: {e}", clang.display()))
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("lib/linux/libclang_rt.builtins-aarch64-android.a"))
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("no libclang_rt.builtins-aarch64-android.a under {}", clang.display()));
    println!("cargo:rustc-link-arg-cdylib=-Wl,--undefined=__emutls_get_address");
    println!("cargo:rustc-link-arg-cdylib={}", builtins.display());
}
