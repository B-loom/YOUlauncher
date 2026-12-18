//! The app's course: its folders and log, then the launcher and the game in turn on this thread
//! (`android_main`'s), until the player quits.

use std::path::Path;

use android_activity::AndroidApp;


/// Android drops a native app's stdout and stderr: both go to `home/youlauncher.log` instead,
/// with the engine's own messages. The last run's log is kept as `youlauncher.prev.log`.
fn log_to_file(home: &Path) {
    let path = home.join("youlauncher.log");
    let _ = std::fs::rename(&path, home.join("youlauncher.prev.log"));
    let Ok(file) = std::fs::File::create(&path) else { return };
    use std::os::fd::AsRawFd;
    // SAFETY: dup2 on descriptors this process owns; the file stays open for the process's life.
    unsafe {
        libc::dup2(file.as_raw_fd(), 1);
        libc::dup2(file.as_raw_fd(), 2);
    }
    std::mem::forget(file);
}

pub fn main(app: AndroidApp) {
    // First of all: the launcher's texts read the phone's language through it (i18n.rs).
    let _ = horizon_client::android::APP.set(app.clone());
    let paths = crate::system::init(&app);
    for dir in [&paths.game_dir(), &paths.home] {
        let _ = std::fs::create_dir_all(dir);
    }
    log_to_file(&paths.home);
    log!("YOUlauncher for Android {} ({})", env!("CARGO_PKG_VERSION"), crate::launcher::release_name());
    log!("folder {}", paths.root.display());
    std::panic::set_hook(Box::new(|info| {
        log!("panic: {info}\n{}", std::backtrace::Backtrace::force_capture());
    }));
    drop(app);
    if let Err(why) = horizon_guest_stack::check_current() {
        // Android's threads cannot be measured; RUST_MIN_STACK (lib.rs) sized this one.
        log!("main thread stack: {why}");
    }

    crate::game::prepare(paths);
    // The game's "Quit Game" comes back here: the launcher again, until it quits.
    loop {
        match crate::launcher::run(paths, &crate::game::player_name()) {
            crate::launcher::Outcome::Play(session, options) => {
                crate::game::run(paths, session, options);
                crate::transfer::end_game_exchange();
                crate::launcher::game_ended();
                log!("game: ended, back to the launcher");
            }
            crate::launcher::Outcome::Quit => {
                log!("launcher: quit");
                break;
            }
        }
    }
    crate::system::finish();
    log!("bye");
    // The process ends with the app: Android keeps it otherwise, and the next start ran a second
    // android_main in it, on the first one's state (the app stuck on its splash, build 6).
    std::thread::sleep(std::time::Duration::from_millis(300));
    std::process::exit(0);
}
