//! The official Minecraft Launcher's game folder (`.minecraft`): the versions the player
//! downloaded there, and Fabric, Quilt, Forge or NeoForge added on one of them (1.0.2).
//! YOUlauncher never downloads a Minecraft version itself: that goes through the official
//! launcher, which checks the player owns the game. A loader is only added on a version already
//! there, and the official launcher then shows and starts it like its own.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::download::{self, FileSpec, Verify};
use crate::jobs::Job;
use crate::loaders::{self, LoaderKind};
use crate::version::VersionJson;
use crate::{http, java, util, Core};

/// `%APPDATA%\.minecraft` on Windows, `~/.minecraft` elsewhere.
pub fn default_dir() -> Option<PathBuf> {
    Some(if cfg!(windows) { dirs::data_dir()?.join(".minecraft") } else { dirs::home_dir()?.join(".minecraft") })
}

/// The folder chosen in the settings, else the usual one.
pub fn dir(core: &Core) -> Option<PathBuf> {
    core.settings().minecraft_dir.filter(|d| !d.trim().is_empty()).map(PathBuf::from).or_else(default_dir)
}

/// Whether `dir` is a game folder of the official launcher: it has its profiles or versions.
pub fn is_game_dir(dir: &Path) -> bool {
    dir.join("launcher_profiles.json").is_file() || dir.join("versions").is_dir()
}

/// What a version in `versions/` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Mojang's own: what a loader is added on.
    Vanilla,
    Loader(Modded),
    /// Another profile inheriting from a version (OptiFine, a modpack's...).
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modded {
    Fabric,
    Quilt,
    Forge,
    NeoForge,
}

impl Modded {
    pub const ALL: [Modded; 4] = [Modded::Fabric, Modded::Quilt, Modded::Forge, Modded::NeoForge];

    pub fn label(self) -> &'static str {
        match self {
            Modded::Fabric => "Fabric",
            Modded::Quilt => "Quilt",
            Modded::Forge => "Forge",
            Modded::NeoForge => "NeoForge",
        }
    }

    fn of(id: &str) -> Option<Modded> {
        let id = id.to_lowercase();
        if id.starts_with("fabric-loader-") {
            Some(Modded::Fabric)
        } else if id.starts_with("quilt-loader-") {
            Some(Modded::Quilt)
        } else if id.contains("neoforge") {
            Some(Modded::NeoForge)
        } else if id.contains("forge") {
            Some(Modded::Forge)
        } else {
            None
        }
    }
}

/// A version of the official launcher's folder.
#[derive(Debug, Clone)]
pub struct Version {
    pub id: String,
    pub kind: Kind,
    /// The Minecraft version it is or builds on.
    pub minecraft: String,
    /// release, snapshot, old_beta... as the version says.
    pub release_type: String,
    /// The game itself is downloaded (its jar), not only its description.
    pub complete: bool,
    /// Last change of its folder, newest first in [`installed`].
    pub modified: i64,
}

/// The versions in `dir/versions`, newest first. A folder without its `<id>.json` is skipped.
pub fn installed(dir: &Path) -> Vec<Version> {
    let mut all: Vec<Version> = std::fs::read_dir(dir.join("versions"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().to_string_lossy().into_owned();
            let folder = entry.path();
            let text = std::fs::read_to_string(folder.join(format!("{id}.json"))).ok()?;
            let json: serde_json::Value = serde_json::from_str(&text).ok()?;
            let parent = json["inheritsFrom"].as_str().map(str::to_owned);
            let kind = match (&parent, Modded::of(&id)) {
                (None, _) => Kind::Vanilla,
                (Some(_), Some(m)) => Kind::Loader(m),
                (Some(_), None) => Kind::Other,
            };
            let minecraft = parent.clone().unwrap_or_else(|| id.clone());
            let complete = match &parent {
                None => folder.join(format!("{id}.jar")).is_file(),
                Some(p) => dir.join("versions").join(p).join(format!("{p}.jar")).is_file(),
            };
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs() as i64);
            Some(Version {
                id,
                kind,
                minecraft,
                release_type: json["type"].as_str().unwrap_or("release").to_string(),
                complete,
                modified,
            })
        })
        .collect();
    all.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.id.cmp(&b.id)));
    all
}

/// Adds or replaces one installation of the official launcher (`launcher_profiles.json`), the
/// file first kept once as `launcher_profiles.json.youlauncher-backup`. Only `key`'s entry
/// changes; its creation date stays.
pub fn set_profile(dir: &Path, key: &str, mut entry: serde_json::Value) -> Result<()> {
    let path = dir.join("launcher_profiles.json");
    let text = std::fs::read_to_string(&path)
        .context("Le launcher officiel n'est pas installé dans ce dossier (launcher_profiles.json absent) : installe-le et lance-le une fois.")?;
    let mut profiles: serde_json::Value = serde_json::from_str(&text).context("launcher_profiles.json illisible")?;
    let backup = dir.join("launcher_profiles.json.youlauncher-backup");
    if !backup.exists() {
        std::fs::write(&backup, &text)?;
    }
    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    if !profiles["profiles"].is_object() {
        profiles["profiles"] = serde_json::json!({});
    }
    let list = profiles["profiles"].as_object_mut().context("launcher_profiles.json sans « profiles »")?;
    let created = list.get(key).and_then(|p| p["created"].as_str()).map(str::to_owned).unwrap_or_else(|| now.clone());
    entry["created"] = created.into();
    entry["lastUsed"] = now.into();
    list.insert(key.into(), entry);
    std::fs::write(&path, serde_json::to_string_pretty(&profiles)?)?;
    Ok(())
}

/// A loader version on offer for a Minecraft version.
#[derive(Debug, Clone)]
pub struct Offer {
    /// The loader's own version (Forge "47.3.0", NeoForge "21.1.77", Fabric "0.16.9").
    pub version: String,
    /// Its project calls it stable (Fabric, Quilt) or recommended (Forge).
    pub stable: bool,
}

/// The versions of `loader` for Minecraft `minecraft`, newest first.
pub async fn offers(core: &Core, loader: Modded, minecraft: &str) -> Result<Vec<Offer>> {
    match loader {
        Modded::Fabric | Modded::Quilt => {
            let kind = if loader == Modded::Fabric { LoaderKind::Fabric } else { LoaderKind::Quilt };
            Ok(loaders::versions(core, kind, minecraft)
                .await?
                .into_iter()
                .map(|v| Offer { version: v.version, stable: v.stable })
                .collect())
        }
        Modded::Forge => {
            let xml = http::get_text(&core.http, FORGE_METADATA).await.context("Versions de Forge indisponibles")?;
            let promos: serde_json::Value = http::get_json(&core.http, FORGE_PROMOS).await.unwrap_or_default();
            let recommended = promos["promos"][format!("{minecraft}-recommended")].as_str().map(str::to_owned);
            let prefix = format!("{minecraft}-");
            let mut list: Vec<Offer> = maven_versions(&xml)
                .into_iter()
                .filter_map(|v| v.strip_prefix(&prefix).map(str::to_owned))
                // "1.12.2-14.23.5.2860" but not "1.7.10-10.13.4.1614-1.7.10".
                .filter(|v| !v.contains('-'))
                .map(|v| Offer { stable: recommended.as_deref() == Some(v.as_str()), version: v })
                .collect();
            list.reverse();
            Ok(list)
        }
        Modded::NeoForge => {
            let xml = http::get_text(&core.http, NEOFORGE_METADATA).await.context("Versions de NeoForge indisponibles")?;
            let prefix = neoforge_prefix(minecraft);
            let mut list: Vec<Offer> = maven_versions(&xml)
                .into_iter()
                .filter(|v| prefix.as_ref().is_some_and(|p| v.starts_with(p.as_str())))
                .map(|v| Offer { stable: !v.contains("beta") && !v.contains("alpha"), version: v })
                .collect();
            list.reverse();
            Ok(list)
        }
    }
}

const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const FORGE_METADATA: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";
const FORGE_PROMOS: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const NEOFORGE_METADATA: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";

/// NeoForge numbers its versions after Minecraft's: 1.21.1 is "21.1.x", 1.21 is "21.0.x", and
/// from 26.1 on its own number ("26.1.x"). Its 1.20.1 builds were Forge's, not here.
fn neoforge_prefix(minecraft: &str) -> Option<String> {
    let parts: Vec<&str> = minecraft.split('.').collect();
    match parts.as_slice() {
        ["1", major, minor] => Some(format!("{major}.{minor}.")),
        ["1", major] => Some(format!("{major}.0.")),
        [year, drop] if year.parse::<u32>().is_ok_and(|y| y >= 25) => Some(format!("{year}.{drop}.")),
        [year, drop, _] if year.parse::<u32>().is_ok_and(|y| y >= 25) => Some(format!("{year}.{drop}.")),
        _ => None,
    }
}

/// The `<version>` values of a Maven `maven-metadata.xml`, in its order (oldest first).
fn maven_versions(xml: &str) -> Vec<String> {
    xml.split("<version>")
        .skip(1)
        .filter_map(|part| part.split("</version>").next())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+')))
        .collect()
}

/// Adds `loader` `version` on Minecraft `minecraft`, already in the official launcher's folder
/// `dir`, and an installation for it there. Returns the new version's id.
pub async fn add_loader(core: &Core, job: &Job, dir: &Path, loader: Modded, minecraft: &str, version: &str) -> Result<String> {
    let base = dir.join("versions").join(minecraft);
    if !base.join(format!("{minecraft}.json")).is_file() || !base.join(format!("{minecraft}.jar")).is_file() {
        bail!("Minecraft {minecraft} n'est pas téléchargé dans ce dossier : lance-le une fois depuis le launcher officiel.");
    }
    if !dir.join("launcher_profiles.json").is_file() {
        bail!("launcher_profiles.json absent : lance le launcher officiel une fois avant d'y ajouter {}.", loader.label());
    }
    match loader {
        Modded::Fabric | Modded::Quilt => {
            let kind = if loader == Modded::Fabric { LoaderKind::Fabric } else { LoaderKind::Quilt };
            job.set_stage(format!("Profil {} {version}…", loader.label()));
            let (id, profile) = loaders::profile(core, kind, minecraft, version).await?;
            let folder = dir.join("versions").join(&id);
            util::write_json(&folder.join(format!("{id}.json")), &profile)?;
            // The launcher lists a version by its jar too, as the loaders' own installers leave it.
            let jar = folder.join(format!("{id}.jar"));
            if !jar.exists() {
                std::fs::write(&jar, [])?;
            }
            set_profile(
                dir,
                &id,
                serde_json::json!({
                    "name": format!("{} {minecraft}", loader.label()),
                    "type": "custom",
                    "lastVersionId": id,
                    "icon": "Crafting_Table",
                }),
            )?;
            Ok(id)
        }
        Modded::Forge | Modded::NeoForge => {
            let (url, file) = match loader {
                Modded::Forge => {
                    let full = format!("{minecraft}-{version}");
                    (format!("{FORGE_MAVEN}/{full}/forge-{full}-installer.jar"), format!("forge-{full}-installer.jar"))
                }
                _ => (format!("{NEOFORGE_MAVEN}/{version}/neoforge-{version}-installer.jar"), format!("neoforge-{version}-installer.jar")),
            };
            job.set_stage(format!("Installateur {} {version}…", loader.label()));
            let sha1 = http::get_text(&core.http, &format!("{url}.sha1")).await.ok().map(|s| s.trim().to_string()).filter(|s| s.len() == 40);
            let installer = core.dirs.cache().join("installers").join(file);
            download::fetch_all(&core.http, job, vec![FileSpec::new(url, installer.clone(), sha1, None)], 1, Verify::Size).await?;
            // The installer runs on the Java the version itself asks for.
            let base_json = VersionJson::read(&base.join(format!("{minecraft}.json")))?;
            let java = java::ensure(core, job, None, base_json.java_major(), &base_json.java_component()).await?;
            job.set_stage(format!("{} {version} : installation (une à plusieurs minutes)…", loader.label()));
            let before: Vec<String> = installed(dir).into_iter().map(|v| v.id).collect();
            let run = run_installer(&java, &installer, dir).await;
            let added = installed(dir).into_iter().find(|v| !before.contains(&v.id) && v.kind == Kind::Loader(loader)).map(|v| v.id);
            match (run, added) {
                (_, Some(id)) => Ok(id),
                (Err(e), None) => Err(e),
                (Ok(()), None) => {
                    let id = installed(dir).into_iter().find(|v| v.kind == Kind::Loader(loader) && v.id.contains(version)).map(|v| v.id);
                    id.with_context(|| format!("{} {version} est installé mais sa version est introuvable dans {}", loader.label(), dir.display()))
                }
            }
        }
    }
}

/// `java -jar installer.jar --installClient <dir>`: Forge's and NeoForge's own installer, without
/// its window. An installer too old for that option (Forge before 1.13) opens its window instead,
/// for the player to press "Install client".
async fn run_installer(java: &Path, installer: &Path, dir: &Path) -> Result<()> {
    let mut command = tokio::process::Command::new(java);
    command.arg("-jar").arg(installer).arg("--installClient").arg(dir).current_dir(installer.parent().unwrap_or(dir));
    // No console window behind the launcher.
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let output = command.output().await.context("Impossible de lancer l'installateur")?;
    if output.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr);
    if text.contains("installClient") && (text.contains("not a recognized option") || text.contains("UnrecognizedOption")) {
        std::process::Command::new(java).arg("-jar").arg(installer).current_dir(dir).spawn().context("Impossible d'ouvrir l'installateur")?;
        bail!("Cet installateur ne s'installe pas tout seul : sa fenêtre est ouverte, choisis « Install client » puis le dossier {}.", dir.display());
    }
    let last: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let tail = last[last.len().saturating_sub(4)..].join(" / ");
    bail!("L'installateur a échoué ({}) : {tail}", output.status)
}

/// Opens the official Minecraft Launcher, where versions are downloaded and played.
pub fn open_launcher() -> Result<()> {
    #[cfg(windows)]
    {
        let mut candidates: Vec<PathBuf> = Vec::new();
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(p) = std::env::var_os(var) {
                candidates.push(PathBuf::from(p).join("Minecraft Launcher").join("MinecraftLauncher.exe"));
            }
        }
        if let Some(p) = std::env::var_os("LOCALAPPDATA") {
            candidates.push(PathBuf::from(p).join("Programs").join("Minecraft Launcher").join("MinecraftLauncher.exe"));
        }
        if let Some(exe) = candidates.into_iter().find(|p| p.is_file()) {
            std::process::Command::new(exe).spawn().context("Impossible d'ouvrir le launcher officiel")?;
            return Ok(());
        }
        // The Microsoft Store's (and the Xbox app's) launcher.
        std::process::Command::new("explorer.exe")
            .arg("shell:AppsFolder\\Microsoft.4297127D64EC6_8wekyb3d8bbwe!Minecraft")
            .spawn()
            .context("Impossible d'ouvrir le launcher officiel")?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("minecraft-launcher").spawn().context("Le launcher officiel est introuvable")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_versions_follow_minecraft() {
        assert_eq!(neoforge_prefix("1.21.1").as_deref(), Some("21.1."));
        assert_eq!(neoforge_prefix("1.21").as_deref(), Some("21.0."));
        assert_eq!(neoforge_prefix("26.1").as_deref(), Some("26.1."));
        assert_eq!(neoforge_prefix("b1.7.3"), None);
    }

    #[test]
    fn maven_metadata_lists_versions_in_order() {
        let xml = "<metadata><versioning><versions><version>1.20.1-47.1.0</version>\n<version>1.20.1-47.3.0</version><version>bad<x</version></versions></versioning></metadata>";
        assert_eq!(maven_versions(xml), ["1.20.1-47.1.0", "1.20.1-47.3.0"]);
    }

    #[test]
    fn versions_of_a_game_folder() {
        let dir = std::env::temp_dir().join(format!("youlauncher-official-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let write = |id: &str, json: &str, jar: bool| {
            let folder = dir.join("versions").join(id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(format!("{id}.json")), json).unwrap();
            if jar {
                std::fs::write(folder.join(format!("{id}.jar")), "jar").unwrap();
            }
        };
        write("1.21.4", r#"{"id":"1.21.4","type":"release"}"#, true);
        write("fabric-loader-0.16.9-1.21.4", r#"{"inheritsFrom":"1.21.4"}"#, false);
        write("1.21.4-forge-54.0.0", r#"{"inheritsFrom":"1.21.4"}"#, false);
        write("1.20.1", r#"{"id":"1.20.1"}"#, false);
        std::fs::create_dir_all(dir.join("versions/empty")).unwrap();
        let all = installed(&dir);
        assert_eq!(all.len(), 4);
        let find = |id: &str| all.iter().find(|v| v.id == id).unwrap();
        assert_eq!(find("1.21.4").kind, Kind::Vanilla);
        assert!(find("1.21.4").complete);
        assert_eq!(find("fabric-loader-0.16.9-1.21.4").kind, Kind::Loader(Modded::Fabric));
        assert_eq!(find("fabric-loader-0.16.9-1.21.4").minecraft, "1.21.4");
        assert!(find("fabric-loader-0.16.9-1.21.4").complete);
        assert_eq!(find("1.21.4-forge-54.0.0").kind, Kind::Loader(Modded::Forge));
        assert!(!find("1.20.1").complete);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_profile_is_added_and_the_file_kept() {
        let dir = std::env::temp_dir().join(format!("youlauncher-profiles-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("launcher_profiles.json"), r#"{"profiles":{"a":{"name":"A"}},"version":3}"#).unwrap();
        set_profile(&dir, "fabric", serde_json::json!({"name": "Fabric", "lastVersionId": "x"})).unwrap();
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("launcher_profiles.json")).unwrap()).unwrap();
        assert_eq!(json["profiles"]["a"]["name"], "A");
        assert_eq!(json["profiles"]["fabric"]["lastVersionId"], "x");
        assert_eq!(json["version"], 3);
        assert!(dir.join("launcher_profiles.json.youlauncher-backup").is_file());
        std::fs::remove_dir_all(&dir).ok();
    }
}
