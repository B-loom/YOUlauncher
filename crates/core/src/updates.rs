//! New versions of YOUlauncher: the newest release of the GitHub project, against this build's
//! version. A portable copy gets the release's portable zip, unpacked beside the running copy
//! (`YOUlauncher-portable-<version>`), whose first start takes the data over
//! (`paths::adopt_previous_portable`); an installed copy gets the release's installer, which
//! updates it in place.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::download::{self, FileSpec, Verify};
use crate::jobs::Job;
use crate::{http, util, Core};

/// The GitHub project whose releases are YOUlauncher's.
pub const REPOSITORY: &str = "B-loom/YOUlauncher";

#[derive(Debug, Clone, Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// A newer release than this build.
#[derive(Debug, Clone)]
pub struct Update {
    pub version: String,
    /// The release's page on GitHub.
    pub page: String,
    /// Its notes, as written on GitHub (Markdown).
    pub notes: String,
    /// What this copy downloads: the portable zip, or the installer.
    pub file: Option<(String, String, u64)>,
    /// To install before playing: the release was made with `packaging/release.ps1 -Obligatoire
    /// windows` (`required_for`).
    pub required: bool,
}

/// The mark `packaging/release.ps1 -Obligatoire` leaves in a release's notes, hidden on GitHub:
/// `<!-- youlauncher-required: windows switch android -->`, the platforms that must update.
const REQUIRED_MARK: &str = "<!-- youlauncher-required:";

/// Whether a release's notes make it required on `platform` ("windows", "switch" or "android").
/// The Switch's and Android's update.rs read the same mark.
pub fn required_for(body: &str, platform: &str) -> bool {
    body.lines()
        .filter_map(|line| line.trim().strip_prefix(REQUIRED_MARK))
        .filter_map(|rest| rest.split("-->").next())
        .any(|list| list.split_whitespace().any(|p| p.eq_ignore_ascii_case(platform)))
}

/// `1.2.3` (a leading `v` ignored) as numbers, for comparing.
fn parse(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .map_while(|part| part.parse().ok())
        .collect()
}

/// Whether `candidate` is newer than `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (a, b) = (parse(candidate), parse(current));
    let len = a.len().max(b.len());
    let at = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    (0..len).map(|i| at(&a, i).cmp(&at(&b, i))).find(|o| o.is_ne()) == Some(std::cmp::Ordering::Greater)
}

/// The newest release, when it is newer than this build. `None` when this build is the newest.
pub async fn check(core: &Core) -> Result<Option<Update>> {
    let url = format!("https://api.github.com/repos/{REPOSITORY}/releases/latest");
    let release: GhRelease = http::get_json(&core.http, &url).await.context("Vérification des mises à jour impossible")?;
    if release.draft || release.prerelease || !is_newer(&release.tag_name, crate::VERSION) {
        return Ok(None);
    }
    let version = release.tag_name.trim_start_matches(['v', 'V']).to_string();
    let wanted = |a: &GhAsset| {
        let name = a.name.to_ascii_lowercase();
        if core.dirs.portable {
            name.contains("portable") && name.ends_with(".zip")
        } else {
            name.contains("setup") && name.ends_with(".exe")
        }
    };
    let file = release.assets.iter().find(|a| wanted(a)).map(|a| (a.name.clone(), a.browser_download_url.clone(), a.size));
    let required = required_for(&release.body, "windows");
    Ok(Some(Update { version, page: release.html_url, notes: plain_text(in_language(&release.body)), file, required }))
}

/// The notes are English first, then French after a `## 🇫🇷` heading (`packaging/release.ps1`):
/// only the half in the launcher's language. Notes without that heading are kept whole.
fn in_language(body: &str) -> &str {
    let Some(at) = body.find("## 🇫🇷") else { return body };
    if crate::i18n::english() {
        body[..at].trim_end().trim_end_matches("---").trim_end()
    } else {
        &body[at..]
    }
}

/// GitHub's Markdown as plain text for the window: no `**`, backticks or heading marks.
fn plain_text(markdown: &str) -> String {
    markdown
        .replace("\r\n", "\n")
        .lines()
        .map(|line| {
            let line = line.trim_start_matches('#').trim_start();
            line.replace("**", "").replace('`', "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Downloads the update. Portable: unpacked beside this copy, returns the new `YOUlauncher.exe`.
/// Installed: returns the downloaded installer.
pub async fn download(core: &Core, job: &Job, update: &Update) -> Result<PathBuf> {
    let (name, url, size) = update.file.clone().context("Cette version n'a pas de fichier pour ta copie de YOUlauncher : télécharge-la sur sa page.")?;
    let file = core.dirs.cache().join("updates").join(&name);
    job.set_stage(format!("Téléchargement de YOUlauncher {}…", update.version));
    download::fetch_all(&core.http, job, vec![FileSpec::new(url, file.clone(), None, Some(size))], 1, Verify::Size).await?;
    if !core.dirs.portable {
        return Ok(file);
    }
    // Beside this copy: <its folder's parent>\YOUlauncher-portable-<version>.
    let here = core.dirs.root.parent().context("Dossier de YOUlauncher introuvable")?;
    let parent = here.parent().context("Dossier parent introuvable")?;
    let dest = parent.join(format!("YOUlauncher-portable-{}", update.version));
    if dest.join("YOUlauncher.exe").is_file() {
        return Ok(dest.join("YOUlauncher.exe"));
    }
    job.set_stage(format!("Décompression de YOUlauncher {}…", update.version));
    let zip = file.clone();
    let target = dest.clone();
    tokio::task::spawn_blocking(move || util::extract_zip(&zip, &target, None)).await??;
    let exe = dest.join("YOUlauncher.exe");
    if !exe.is_file() {
        bail!("L'archive de la mise à jour ne contient pas YOUlauncher.exe");
    }
    std::fs::remove_file(&file).ok();
    Ok(exe)
}

/// Starts the downloaded update (the new portable copy, or the installer). The caller then closes
/// this copy.
pub fn start(program: &std::path::Path) -> Result<()> {
    std::process::Command::new(program)
        .current_dir(program.parent().unwrap_or(std::path::Path::new(".")))
        .spawn()
        .with_context(|| format!("Impossible de lancer {}", program.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{in_language, is_newer, required_for};

    #[test]
    fn required_mark() {
        let body = "Notes\n\n<!-- youlauncher-required: windows android -->\n";
        assert!(required_for(body, "windows"));
        assert!(required_for(body, "android"));
        assert!(!required_for(body, "switch"));
        assert!(!required_for("Notes without the mark", "windows"));
    }

    #[test]
    fn notes_keep_one_language() {
        let body = "## 🇬🇧 English\n\nAdded\n\n---\n\n## 🇫🇷 Français\n\nAjouté\n";
        crate::i18n::apply("en");
        assert_eq!(in_language(body), "## 🇬🇧 English\n\nAdded");
        crate::i18n::apply("fr");
        assert_eq!(in_language(body), "## 🇫🇷 Français\n\nAjouté\n");
        assert_eq!(in_language("only one"), "only one");
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(is_newer("2.0", "1.99.99"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.0", "1.0.0"));
    }
}
