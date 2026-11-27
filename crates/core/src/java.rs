//! Java for Minecraft: Java Edition. The launcher is Rust, the game runs on the JVM, so each
//! version needs its Java major (8, 16, 17, 21, 25…). Installed runtimes are detected; when none
//! fits, Mojang's own runtime for that component is downloaded from launchermeta.mojang.com
//! (the source the official launcher uses), every file checked against its SHA-1.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::download::{self, FileSpec, Verify};
use crate::jobs::Job;
use crate::{http, util, Core};

pub const RUNTIMES_URL: &str =
    "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

/// Mojang's component for a Java major, for versions whose JSON names none.
pub fn component_for(major: u32) -> &'static str {
    match major {
        0..=8 => "jre-legacy",
        9..=16 => "java-runtime-alpha",
        17..=20 => "java-runtime-gamma",
        21..=24 => "java-runtime-delta",
        _ => "java-runtime-epsilon",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// Found on this computer.
    System,
    /// Downloaded by YOUlauncher from Mojang.
    Mojang(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JavaInstall {
    /// The `javaw.exe` (or `java`) to start.
    pub path: PathBuf,
    pub major: u32,
    pub version: String,
    pub source: Source,
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "javaw.exe"
    } else {
        "java"
    }
}

/// `JAVA_VERSION` from a Java home's `release` file: ("21.0.5", 21), ("1.8.0_402", 8).
pub fn release_version(home: &Path) -> Option<(String, u32)> {
    let text = std::fs::read_to_string(home.join("release")).ok()?;
    let line = text.lines().find(|l| l.starts_with("JAVA_VERSION="))?;
    let version = line.trim_start_matches("JAVA_VERSION=").trim_matches('"').to_string();
    let major = parse_major(&version)?;
    Some((version, major))
}

pub fn parse_major(version: &str) -> Option<u32> {
    let mut parts = version.split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

fn install_at(home: &Path, source: Source) -> Option<JavaInstall> {
    let exe = home.join("bin").join(exe_name());
    if !exe.is_file() {
        return None;
    }
    let (version, major) = match (release_version(home), &source) {
        (Some(v), _) => v,
        // A Mojang runtime without a `release` file: its marker holds the version name.
        (None, Source::Mojang(component)) => {
            let name = std::fs::read_to_string(home.join(".complete")).unwrap_or_default();
            (name.trim().to_string(), major_of_component(component)?)
        }
        (None, Source::System) => return None,
    };
    Some(JavaInstall { path: exe, major, version, source })
}

fn major_of_component(component: &str) -> Option<u32> {
    Some(match component {
        "jre-legacy" => 8,
        "java-runtime-alpha" => 16,
        "java-runtime-beta" | "java-runtime-gamma" | "java-runtime-gamma-snapshot" => 17,
        "java-runtime-delta" => 21,
        "java-runtime-epsilon" => 25,
        _ => return None,
    })
}

/// Java homes under `base`, looking two levels down (vendor folders contain version folders).
fn homes_under(base: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if base.join("bin").join(exe_name()).is_file() {
        out.push(base.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(base) {
        for e in rd.flatten() {
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                homes_under(&e.path(), depth - 1, out);
            }
        }
    }
}

/// Every Java on this computer, newest first, plus the runtimes YOUlauncher downloaded.
pub fn detect(core: &Core) -> Vec<JavaInstall> {
    let mut homes = Vec::new();
    if let Some(h) = std::env::var_os("JAVA_HOME") {
        homes.push(PathBuf::from(h));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            if dir.join(exe_name()).is_file() {
                if let Some(home) = dir.parent() {
                    homes.push(home.to_path_buf());
                }
            }
        }
    }
    let mut bases: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for pf in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
            if let Some(dir) = std::env::var_os(pf) {
                let dir = PathBuf::from(dir);
                for vendor in [
                    "Java",
                    "Eclipse Adoptium",
                    "Eclipse Foundation",
                    "Microsoft",
                    "Zulu",
                    "BellSoft",
                    "Amazon Corretto",
                    "Semeru",
                    "OpenJDK",
                ] {
                    bases.push(dir.join(vendor));
                }
                bases.push(dir.join("Minecraft Launcher").join("runtime"));
            }
        }
        if let Some(local) = dirs::data_local_dir() {
            bases.push(local.join("Packages").join("Microsoft.4297127D64EC6_8wekyb3d8bbwe").join("LocalCache").join("Local").join("runtime"));
        }
    } else {
        bases.push(PathBuf::from("/usr/lib/jvm"));
        bases.push(PathBuf::from("/usr/java"));
    }
    if let Some(home) = dirs::home_dir() {
        bases.push(home.join(".jdks"));
    }
    for b in &bases {
        homes_under(b, 3, &mut homes);
    }
    let mut seen = HashSet::new();
    let mut found: Vec<JavaInstall> = homes
        .into_iter()
        .filter_map(|h| {
            let canon = std::fs::canonicalize(&h).unwrap_or(h.clone());
            seen.insert(canon).then_some(h)
        })
        .filter_map(|h| install_at(&h, Source::System))
        .collect();
    found.extend(downloaded(core));
    found.sort_by(|a, b| b.major.cmp(&a.major).then_with(|| a.path.cmp(&b.path)));
    found
}

/// Runtimes in `runtimes/<component>`.
pub fn downloaded(core: &Core) -> Vec<JavaInstall> {
    let Ok(rd) = std::fs::read_dir(core.dirs.runtimes()) else { return Vec::new() };
    rd.flatten()
        .filter(|e| e.path().join(".complete").is_file())
        .filter_map(|e| {
            let component = e.file_name().to_string_lossy().into_owned();
            install_at(&e.path(), Source::Mojang(component))
        })
        .collect()
}

/// The Java to run a version with: the instance's own choice, else a runtime of the exact
/// major (YOUlauncher's first, then the system's), else Mojang's runtime is downloaded.
pub async fn ensure(core: &Core, job: &Job, override_path: Option<&str>, major: u32, component: &str) -> Result<PathBuf> {
    if let Some(p) = override_path.map(str::trim).filter(|p| !p.is_empty()) {
        let path = PathBuf::from(p);
        if !path.is_file() {
            bail!("Le Java choisi pour cette instance est introuvable : {}", path.display());
        }
        return Ok(path);
    }
    let home = core.dirs.runtimes().join(component);
    if let Some(java) = install_at(&home, Source::Mojang(component.into())).filter(|_| home.join(".complete").is_file()) {
        return Ok(java.path);
    }
    let core_ref = core;
    let system = tokio::task::block_in_place(|| detect(core_ref));
    if let Some(j) = system.iter().find(|j| j.major == major) {
        return Ok(j.path.clone());
    }
    job.set_stage(format!("Téléchargement de Java {major} (Mojang)…"));
    install_runtime(core, job, component).await
}

#[derive(Deserialize)]
struct RuntimeEntry {
    manifest: RuntimeManifestRef,
    version: RuntimeVersion,
}
#[derive(Deserialize)]
struct RuntimeManifestRef {
    url: String,
    sha1: String,
}
#[derive(Deserialize)]
struct RuntimeVersion {
    name: String,
}
#[derive(Deserialize)]
struct RuntimeManifest {
    files: BTreeMap<String, RuntimeFile>,
}
#[derive(Deserialize)]
struct RuntimeFile {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    downloads: Option<RuntimeDownloads>,
}
#[derive(Deserialize)]
struct RuntimeDownloads {
    raw: RuntimeRaw,
}
#[derive(Deserialize)]
struct RuntimeRaw {
    url: String,
    sha1: String,
    size: u64,
}

fn platform_key() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86") => "windows-x86",
        ("windows", "aarch64") => "windows-arm64",
        ("windows", _) => "windows-x64",
        ("macos", "aarch64") => "mac-os-arm64",
        ("macos", _) => "mac-os",
        ("linux", "x86") => "linux-i386",
        _ => "linux",
    }
}

/// Downloads Mojang's runtime `component` into `runtimes/<component>`.
pub async fn install_runtime(core: &Core, job: &Job, component: &str) -> Result<PathBuf> {
    let all: serde_json::Value = http::get_json(&core.http, RUNTIMES_URL).await.context("Liste des Java de Mojang indisponible")?;
    let entries = all
        .get(platform_key())
        .and_then(|p| p.get(component))
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let entries: Vec<RuntimeEntry> = serde_json::from_value(entries).unwrap_or_default();
    let Some(entry) = entries.into_iter().next() else {
        bail!("Mojang ne fournit pas le Java « {component} » pour ce système");
    };
    let text = http::get_text(&core.http, &entry.manifest.url).await?;
    let got = hex::encode(<sha1::Sha1 as sha1::Digest>::digest(text.as_bytes()));
    if got != entry.manifest.sha1 {
        bail!("Manifeste Java corrompu (empreinte incorrecte)");
    }
    let manifest: RuntimeManifest = serde_json::from_str(&text).context("Manifeste Java invalide")?;
    let home = core.dirs.runtimes().join(component);
    std::fs::remove_file(home.join(".complete")).ok();
    let mut files = Vec::new();
    for (rel, f) in &manifest.files {
        let path = util::safe_join(&home, rel)?;
        match (f.kind.as_str(), &f.downloads) {
            ("directory", _) => std::fs::create_dir_all(&path)?,
            ("file", Some(d)) => files.push(FileSpec::new(d.raw.url.clone(), path, Some(d.raw.sha1.clone()), Some(d.raw.size))),
            // Links only occur in the macOS bundles.
            _ => {}
        }
    }
    let parallel = core.settings().parallel_downloads;
    download::fetch_all(&core.http, job, files, parallel, Verify::Size).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in ["java", "javaw"] {
            let p = home.join("bin").join(name);
            if p.is_file() {
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).ok();
            }
        }
    }
    util::write_atomic(&home.join(".complete"), entry.version.name.as_bytes())?;
    install_at(&home, Source::Mojang(component.into()))
        .map(|j| j.path)
        .with_context(|| format!("Java {component} téléchargé mais introuvable dans {}", home.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn majors() {
        assert_eq!(parse_major("1.8.0_402"), Some(8));
        assert_eq!(parse_major("21.0.5"), Some(21));
        assert_eq!(parse_major("17"), Some(17));
        assert_eq!(component_for(21), "java-runtime-delta");
        assert_eq!(component_for(8), "jre-legacy");
    }
}
