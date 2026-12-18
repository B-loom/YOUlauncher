//! The game's folder where the player can see it. Android 11 and later hide every app's
//! `Android/data` from the phone's file apps (Android 15 even from Samsung's "My Files"), so the
//! game's "Open World Folder" and "Open Pack Folder" showed nothing. With "All files access"
//! (MANAGE_EXTERNAL_STORAGE, which the player grants in Android's settings), the saves, packs,
//! screenshots and options live in a `YOUlauncher` folder at the root of the phone's storage
//! instead, and are moved there once. Without it, they stay in `Android/data` as before.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// The game's folder now: `Android/data/<package>/files/game`, or the visible one once moved.
static GAME_DIR: RwLock<Option<PathBuf>> = RwLock::new(None);

/// The visible folder's name, at the root of the phone's storage.
const VISIBLE: &str = "YOUlauncher";

/// The game's folder now (saves, packs, screenshots, `options.txt`).
pub fn game_dir() -> PathBuf {
    GAME_DIR
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .unwrap_or_else(|| crate::system::paths().root.join("game"))
}

fn set_game_dir(dir: PathBuf) {
    *GAME_DIR.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(dir);
}

/// The folder in `Android/data`, the game's before any move.
pub fn hidden_dir(root: &Path) -> PathBuf {
    root.join("game")
}

/// `<storage>/YOUlauncher`: the storage is what comes before `Android/data` in the app's folder.
pub fn visible_dir(root: &Path) -> PathBuf {
    let text = root.to_string_lossy();
    let storage = match text.find("/Android/data/") {
        Some(at) => PathBuf::from(&text[..at]),
        None => PathBuf::from("/storage/emulated/0"),
    };
    storage.join(VISIBLE)
}

/// Whether `dir` holds anything.
fn has_files(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some())
}

/// Android's version (`Build.VERSION.SDK_INT`), 0 when it can't be read.
fn sdk() -> i32 {
    static SDK: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *SDK.get_or_init(|| {
        let mut sdk = 0;
        let _ = crate::system::with_jni(|env, _| {
            sdk = env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()?;
            Ok(())
        });
        sdk
    })
}

/// Android hides `Android/data` (11 and later) and the player hasn't given "All files access".
pub fn needs_access() -> bool {
    sdk() >= 30 && !has_access()
}

/// `path` is in the game's files, still in `Android/data` though "All files access" is given:
/// they move to the visible folder only at the launcher (the game runs from them until then).
pub fn moves_at_launcher(path: &Path) -> bool {
    let hidden = hidden_dir(&crate::system::paths().root);
    sdk() >= 30 && game_dir() == hidden && path.starts_with(&hidden) && has_access()
}

/// "All files access" is given (`Environment.isExternalStorageManager`).
fn has_access() -> bool {
    let mut granted = false;
    let _ = crate::system::with_jni(|env, _| {
        granted = env.call_static_method("android/os/Environment", "isExternalStorageManager", "()Z", &[])?.z()?;
        Ok(())
    });
    granted
}

/// Opens Android's page that gives this app "All files access".
pub fn ask_access() -> Result<(), String> {
    crate::system::with_jni(|env, activity| {
        let text = env.new_string("package:io.github.b_loom.youlauncher")?;
        let uri = env
            .call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[(&text).into()])?
            .l()?;
        let action = env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
        let intent =
            env.new_object("android/content/Intent", "(Ljava/lang/String;Landroid/net/Uri;)V", &[(&action).into(), (&uri).into()])?;
        // FLAG_ACTIVITY_NEW_TASK.
        env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[0x1000_0000.into()])?;
        env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[(&intent).into()])?;
        Ok(())
    })
}

/// The game's folder at the app's start: the visible one when access is given and nothing is
/// left to move from `Android/data` (else the hidden one, until [`move_to_visible`]).
pub fn init(root: &Path) {
    let hidden = hidden_dir(root);
    let visible = visible_dir(root);
    let dir = if sdk() >= 30 && has_access() && !(has_files(&hidden) && !has_files(&visible)) {
        visible
    } else {
        hidden
    };
    crate::log!("files: the game's folder is {}", dir.display());
    set_game_dir(dir);
}

/// Whether the game's files wait in `Android/data` for a move to the visible folder: access is
/// given, they are still hidden, and the visible folder is empty (a full one is never merged).
pub fn move_waits(root: &Path) -> bool {
    let hidden = hidden_dir(root);
    sdk() >= 30 && game_dir() == hidden && has_files(&hidden) && !has_files(&visible_dir(root)) && has_access()
}

/// Moves the game's files from `Android/data` to the visible folder, then makes it the game's.
/// A rename when the storage allows it; else a copy, checked file by file (sizes), and only then
/// the hidden copy goes. Any failure leaves the hidden folder whole and in use.
pub fn move_to_visible(root: &Path) -> Result<PathBuf, String> {
    let hidden = hidden_dir(root);
    let visible = visible_dir(root);
    if has_files(&visible) {
        return Err(format!("le dossier {VISIBLE} n'est pas vide"));
    }
    let _ = std::fs::remove_dir(&visible);
    if std::fs::rename(&hidden, &visible).is_ok() {
        crate::log!("files: moved {} to {} (rename)", hidden.display(), visible.display());
        set_game_dir(visible.clone());
        return Ok(visible);
    }
    let copied = copy_tree(&hidden, &visible).and_then(|()| same_tree(&hidden, &visible));
    if let Err(e) = copied {
        crate::log!("files: copy to {} failed: {e}", visible.display());
        let _ = std::fs::remove_dir_all(&visible);
        return Err(e.to_string());
    }
    set_game_dir(visible.clone());
    if let Err(e) = std::fs::remove_dir_all(&hidden) {
        crate::log!("files: the old folder stays ({e})");
    }
    crate::log!("files: moved {} to {} (copy)", hidden.display(), visible.display());
    Ok(visible)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Every file of `from` is in `to`, with its size.
fn same_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            same_tree(&entry.path(), &target)?;
        } else if std::fs::metadata(&target)?.len() != entry.metadata()?.len() {
            return Err(std::io::Error::other(format!("{} copied incompletely", target.display())));
        }
    }
    Ok(())
}
