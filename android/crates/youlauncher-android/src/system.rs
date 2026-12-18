//! What the phone gives the launcher: the app's folders, its Wi-Fi address, its language, codes
//! to show the PC, an identity of its own, and the system's browser.

use std::net::{Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use android_activity::AndroidApp;

/// Where the app's files live.
pub struct Paths {
    /// The app's external folder (`Android/data/<package>/files`): what the PC sends goes there.
    pub root: PathBuf,
    /// What `horizon-prepare` made on the PC from the player's own Minecraft 26.3.
    pub resources: PathBuf,
    /// Logs, crash reports (`HORIZON_HOME`).
    pub home: PathBuf,
    /// The app's private folder: what only this phone may hold (its identity).
    pub private: PathBuf,
}

impl Paths {
    /// The resources are complete when `horizon-prepare` wrote its manifest last.
    pub fn resources_ready(&self) -> bool {
        self.resources.join("horizon-resources.json").is_file()
    }

    /// Saves, `options.txt`, packs, screenshots (vanilla's `.minecraft`): in `Android/data`, or
    /// in the visible `YOUlauncher` folder once the player gave "All files access" (files.rs).
    pub fn game_dir(&self) -> PathBuf {
        crate::files::game_dir()
    }
}

static PATHS: OnceLock<Paths> = OnceLock::new();

/// The app's folders, from Android (set once, at start).
pub fn init(app: &AndroidApp) -> &'static Paths {
    PATHS.get_or_init(|| {
        let private = app.internal_data_path().unwrap_or_else(|| PathBuf::from("/data/local/tmp/youlauncher"));
        let root = app.external_data_path().unwrap_or_else(|| private.clone());
        crate::files::init(&root);
        Paths {
            resources: root.join("resources"),
            home: root.join("home"),
            private,
            root,
        }
    })
}

pub fn paths() -> &'static Paths {
    PATHS.get().expect("system::init runs first")
}

/// A file in the app's external folder (launcher.json, session.json, skin.png...).
pub fn data_file(name: &str) -> PathBuf {
    paths().root.join(name)
}

/// A file of the app's private folder (`internal_data_path`), readable by the app alone (mode
/// 0600): the Microsoft session lives here, never on the shared storage, where the engine refuses
/// a session file that others can read ("other users can read it") and the game played offline.
pub fn private_file(name: &str) -> PathBuf {
    let private = &paths().private;
    let _ = std::fs::create_dir_all(private);
    private.join(name)
}

/// Writes `bytes` to `path` with mode 0600 (owner only), as the engine wants a session file.
pub fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    file.write_all(bytes)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

/// The phone's address on the Wi-Fi, for the PC: the one its route out would use (no packet is
/// sent), else the first private IPv4 address of its interfaces. Unspecified without a network.
pub fn wifi_address() -> Ipv4Addr {
    let routed = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| socket.connect((Ipv4Addr::new(10, 254, 254, 254), 9)).map(|()| socket))
        .and_then(|socket| socket.local_addr());
    if let Ok(std::net::SocketAddr::V4(address)) = routed {
        if !address.ip().is_unspecified() && !address.ip().is_loopback() {
            return *address.ip();
        }
    }
    interface_address().unwrap_or(Ipv4Addr::UNSPECIFIED)
}

/// The first private IPv4 address of the phone's interfaces (getifaddrs).
fn interface_address() -> Option<Ipv4Addr> {
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs fills `list`, freed below; each entry is read while the list lives.
    unsafe {
        if libc::getifaddrs(&mut list) != 0 {
            return None;
        }
        let mut found = None;
        let mut at = list;
        while !at.is_null() {
            let entry = &*at;
            if !entry.ifa_addr.is_null() && i32::from((*entry.ifa_addr).sa_family) == libc::AF_INET {
                let address = &*(entry.ifa_addr as *const libc::sockaddr_in);
                let ip = Ipv4Addr::from(u32::from_be(address.sin_addr.s_addr));
                if ip.is_private() {
                    found = Some(ip);
                    break;
                }
            }
            at = entry.ifa_next;
        }
        libc::freeifaddrs(list);
        found
    }
}

/// Random bytes from the system.
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = file.read_exact(&mut bytes);
    }
    bytes
}

/// A code of 4 digits, which the phone shows and the PC types.
pub fn random_code() -> String {
    format!("{:04}", u32::from_le_bytes(random_bytes::<4>()) % 10_000)
}

/// This phone's own identity: random, made once, kept in the app's private folder (which no
/// other app nor the PC reads). The proof that Minecraft is on the player's PC is tied to it.
pub fn identity() -> String {
    static IDENTITY: OnceLock<String> = OnceLock::new();
    IDENTITY
        .get_or_init(|| {
            let path = paths().private.join("identity");
            if let Ok(text) = std::fs::read_to_string(&path) {
                if text.trim().len() == 32 {
                    return text.trim().to_owned();
                }
            }
            let made: String = random_bytes::<16>().iter().map(|b| format!("{b:02x}")).collect();
            let _ = std::fs::create_dir_all(&paths().private);
            if let Err(e) = std::fs::write(&path, &made) {
                crate::log!("identity: {}: {e}", path.display());
            }
            made
        })
        .clone()
}

/// The phone's language as the game names it ("fr_fr", "en_us"...), from Android's settings.
pub fn language() -> Option<String> {
    let app = horizon_client::android::APP.get()?;
    let config = app.config();
    let language = config.language()?.to_ascii_lowercase();
    let country = config.country().map(|c| c.to_ascii_lowercase()).unwrap_or_else(|| language.clone());
    Some(format!("{language}_{country}"))
}

/// Opens `url` in the system's browser (an `ACTION_VIEW` Intent).
pub fn open_url(url: &str) -> Result<(), String> {
    with_activity(|env, activity| {
        let text = env.new_string(url)?;
        let uri = env
            .call_static_method("android/net/Uri", "parse", "(Ljava/lang/String;)Landroid/net/Uri;", &[(&text).into()])?
            .l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;Landroid/net/Uri;)V", &[(&action).into(), (&uri).into()])?;
        // FLAG_ACTIVITY_NEW_TASK: the browser in its own task, the game's stays as it is.
        env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[0x1000_0000.into()])?;
        env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[(&intent).into()])?;
        Ok(())
    })
}

/// Closes the app (the activity's `finish`), when the player quits from the launcher.
pub fn finish() {
    if let Err(e) = with_activity(|env, activity| env.call_method(activity, "finish", "()V", &[]).map(|_| ())) {
        crate::log!("finish: {e}");
    }
}

/// [`with_activity`] for the other modules (files.rs).
pub fn with_jni(
    f: impl FnOnce(&mut jni::JNIEnv, &jni::objects::JObject) -> jni::errors::Result<()>,
) -> Result<(), String> {
    with_activity(f)
}

/// Runs `f` with JNI and the app's activity, on this thread; a Java exception becomes the error.
fn with_activity(
    f: impl FnOnce(&mut jni::JNIEnv, &jni::objects::JObject) -> jni::errors::Result<()>,
) -> Result<(), String> {
    let app = horizon_client::android::APP.get().ok_or("no app")?;
    // SAFETY: android-activity's JavaVM and activity global reference live as long as the app.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    // SAFETY: a global reference android-activity keeps; JObject does not delete it when dropped.
    let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = f(&mut env, &activity);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
        return Err("refusé par Android".to_owned());
    }
    result.map_err(|e| e.to_string())
}

/// The size of a folder's files, in bytes.
pub fn folder_size(path: &Path) -> u64 {
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => folder_size(&e.path()),
            _ => e.metadata().map(|m| m.len()).unwrap_or(0),
        })
        .sum()
}

/// Shows `path` (a folder of the app's own, under Android/data) in the phone's file app: Samsung's
/// "My Files" when it is there (it may open Android/data), else Android's own Files app at that
/// folder.
pub fn open_folder(path: &Path) -> Result<(), String> {
    let _ = std::fs::create_dir_all(path);
    // Under Android/data, which no file app may open on Android 11 and later: Android's "All
    // files access" page instead; given, the files move to the visible folder at the launcher.
    // The game shows the answer as a notice (`open_path`, transfer.rs `open_game_packs_here`).
    if crate::files::needs_access() && path.starts_with(&paths().root) {
        crate::files::ask_access()?;
        return Err(crate::i18n::tr("Active « Accès à tous les fichiers » pour YOUlauncher, puis appuie sur « Quitter le jeu » : le launcher range tes mondes et packs dans le dossier YOUlauncher du téléphone.").to_owned());
    }
    if crate::files::moves_at_launcher(path) {
        return Err(crate::i18n::tr("Accès donné. Appuie sur « Quitter le jeu » : le launcher range tes mondes et packs dans le dossier YOUlauncher du téléphone, puis ce bouton l'ouvrira.").to_owned());
    }
    let full = path.to_string_lossy().into_owned();
    let samsung = with_activity(|env, activity| {
        let action = env.new_string("samsung.myfiles.intent.action.LAUNCH_MY_FILES")?;
        let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[(&action).into()])?;
        let package = env.new_string("com.sec.android.app.myfiles")?;
        env.call_method(&intent, "setPackage", "(Ljava/lang/String;)Landroid/content/Intent;", &[(&package).into()])?;
        let key = env.new_string("samsung.myfiles.intent.extra.START_PATH")?;
        let value = env.new_string(&full)?;
        env.call_method(
            &intent,
            "putExtra",
            "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            &[(&key).into(), (&value).into()],
        )?;
        env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[0x1000_0000.into()])?;
        env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[(&intent).into()])?;
        Ok(())
    });
    if samsung.is_ok() {
        return Ok(());
    }
    // The folder as the external storage's documents name it: "primary:Android/data/…".
    let relative = full
        .strip_prefix("/storage/emulated/0/")
        .or_else(|| full.strip_prefix("/sdcard/"))
        .unwrap_or(&full)
        .to_owned();
    with_activity(|env, activity| {
        let authority = env.new_string("com.android.externalstorage.documents")?;
        let id = env.new_string(format!("primary:{relative}"))?;
        let uri = env
            .call_static_method(
                "android/provider/DocumentsContract",
                "buildDocumentUri",
                "(Ljava/lang/String;Ljava/lang/String;)Landroid/net/Uri;",
                &[(&authority).into(), (&id).into()],
            )?
            .l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[(&action).into()])?;
        let kind = env.new_string("vnd.android.document/directory")?;
        env.call_method(
            &intent,
            "setDataAndType",
            "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
            &[(&uri).into(), (&kind).into()],
        )?;
        // FLAG_ACTIVITY_NEW_TASK | FLAG_GRANT_READ_URI_PERMISSION.
        env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[0x1000_0001.into()])?;
        env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[(&intent).into()])?;
        Ok(())
    })
    .map_err(|e| format!("pas d'appli de fichiers pour ce dossier ({e})"))
}

/// The game's `desktop::OPEN_PATH`: the world's folder, the packs' folder... in the phone's files.
/// What it can't open, it says in the game (a notice), not only in the log.
pub fn open_path(path: &Path) -> std::io::Result<()> {
    open_folder(path).map_err(|e| {
        horizon_client::android::notice(crate::i18n::tr("Dossier du téléphone"), &e);
        std::io::Error::other(e)
    })
}

/// The height of the phone's keyboard over the screen, in pixels (0 when it is hidden): the
/// window's IME insets (Android 11+), or the bottom system inset before.
pub fn keyboard_height() -> u32 {
    let mut height = 0;
    let _ = with_activity(|env, activity| {
        let sdk = env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()?;
        let window = env.call_method(activity, "getWindow", "()Landroid/view/Window;", &[])?.l()?;
        let decor = env.call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?.l()?;
        let insets = env.call_method(&decor, "getRootWindowInsets", "()Landroid/view/WindowInsets;", &[])?.l()?;
        if insets.is_null() {
            return Ok(());
        }
        height = if sdk >= 30 {
            let ime = env.call_static_method("android/view/WindowInsets$Type", "ime", "()I", &[])?.i()?;
            let inset = env.call_method(&insets, "getInsets", "(I)Landroid/graphics/Insets;", &[ime.into()])?.l()?;
            env.get_field(&inset, "bottom", "I")?.i()?
        } else {
            env.call_method(&insets, "getSystemWindowInsetBottom", "()I", &[])?.i()?
        };
        Ok(())
    });
    height.max(0) as u32
}
