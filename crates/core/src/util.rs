//! Small file-system helpers shared by every module: atomic JSON files, path validation for
//! anything coming from a download or an archive, hashing and folder copies.

use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::de::DeserializeOwned;
use serde::Serialize;
use sha1::{Digest, Sha1};

/// Reads a JSON file, `None` when it does not exist.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match fs::read(path) {
        Ok(bytes) => {
            // Windows tools (PowerShell's Set-Content) often write a UTF-8 byte order mark.
            let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
            Ok(Some(serde_json::from_slice(bytes).with_context(|| format!("Fichier illisible : {}", path.display()))?))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("Lecture impossible : {}", path.display())),
    }
}

/// Writes JSON through a temporary file and a rename, so a crash never leaves half a file.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    write_atomic(path, &bytes)
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("Création impossible : {}", dir.display()))?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("")
    ));
    {
        let mut f = fs::File::create(&tmp).with_context(|| format!("Écriture impossible : {}", tmp.display()))?;
        f.write_all(bytes)?;
        f.sync_all().ok();
    }
    fs::rename(&tmp, path).with_context(|| format!("Écriture impossible : {}", path.display()))
}

/// Joins a relative path that comes from untrusted data (a manifest, a modpack, an archive)
/// onto `base`, refusing absolute paths, drive prefixes and `..`.
pub fn safe_join(base: &Path, relative: &str) -> Result<PathBuf> {
    let rel = Path::new(relative);
    // ':' covers drive letters and NTFS alternate streams on every platform.
    if relative.is_empty() || relative.contains('\0') || relative.contains(':') {
        bail!("Chemin vide ou invalide refusé");
    }
    let mut out = base.to_path_buf();
    for part in rel.components() {
        match part {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => bail!("Chemin dangereux refusé : {relative}"),
        }
    }
    if out == base {
        bail!("Chemin vide refusé");
    }
    Ok(out)
}

pub fn sha1_file(path: &Path) -> Result<String> {
    hash_file::<Sha1>(path)
}

pub fn hash_file<D: Digest>(path: &Path) -> Result<String> {
    let mut f = fs::File::open(path).with_context(|| format!("Lecture impossible : {}", path.display()))?;
    let mut hasher = D::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Total size in bytes of a file or folder.
pub fn size_of(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else { return 0 };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    fs::read_dir(path)
        .map(|rd| rd.flatten().map(|e| size_of(&e.path())).sum())
        .unwrap_or(0)
}

/// The lines of a child process's output, whatever their encoding: a line that is not UTF-8
/// (Java 8 writes the system code page, e.g. Windows-1252 on a French Windows) is decoded
/// lossily instead of ending the stream, so the pipe keeps being drained.
pub fn lossy_lines<R: std::io::Read>(stream: R) -> impl Iterator<Item = String> {
    let mut reader = std::io::BufReader::new(stream);
    std::iter::from_fn(move || {
        let mut buf = Vec::new();
        match std::io::BufRead::read_until(&mut reader, b'\n', &mut buf) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                while matches!(buf.last(), Some(b'\n' | b'\r')) {
                    buf.pop();
                }
                Some(String::from_utf8_lossy(&buf).into_owned())
            }
        }
    })
}

/// Copies a folder recursively. Links are skipped so a copy never escapes its source.
pub fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).with_context(|| format!("Création impossible : {}", to.display()))?;
    for entry in fs::read_dir(from).with_context(|| format!("Lecture impossible : {}", from.display()))? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)
                .with_context(|| format!("Copie impossible : {}", entry.path().display()))?;
        }
    }
    Ok(())
}

/// Moves a file or folder to the system recycle bin, so a deletion can be undone.
pub fn to_trash(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    trash::delete(path).with_context(|| format!("Impossible de mettre à la corbeille : {}", path.display()))
}

/// A folder name derived from free text: letters, digits, `-` and `_`.
pub fn slug(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '-' })
        .collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let s = s.trim_matches(|c| c == '-' || c == '.').to_string();
    if s.is_empty() {
        "instance".into()
    } else {
        s.chars().take(48).collect()
    }
}

/// A path under `dir` named `base`, `base-2`, `base-3`… that does not exist yet.
pub fn unique_dir(dir: &Path, base: &str) -> PathBuf {
    let first = dir.join(base);
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| dir.join(format!("{base}-{n}")))
        .find(|p| !p.exists())
        .expect("infinite iterator")
}

/// Extracts a zip archive into `dest`, refusing entries that would land outside it.
pub fn extract_zip(archive: &Path, dest: &Path, strip_prefix: Option<&str>) -> Result<usize> {
    let file = fs::File::open(archive).with_context(|| format!("Archive introuvable : {}", archive.display()))?;
    let mut zip = zip::ZipArchive::new(file).context("Archive ZIP invalide")?;
    let mut count = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let Some(name) = entry.enclosed_name() else {
            bail!("Archive refusée : chemin dangereux {:?}", entry.name());
        };
        let name = name.to_string_lossy().replace('\\', "/");
        let rel = match strip_prefix {
            Some(prefix) => match name.strip_prefix(prefix) {
                Some(rest) => rest.trim_start_matches('/').to_string(),
                None => continue,
            },
            None => name,
        };
        if rel.is_empty() {
            continue;
        }
        let target = safe_join(dest, &rel)?;
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = fs::File::create(&target).with_context(|| format!("Écriture impossible : {}", target.display()))?;
        std::io::copy(&mut entry, &mut out)?;
        count += 1;
    }
    Ok(count)
}

/// Zips the content of `dir` into `archive` (paths relative to `dir`, under `prefix`).
pub fn zip_dir(dir: &Path, archive: &Path, prefix: &str) -> Result<()> {
    if let Some(parent) = archive.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = archive.with_extension("zip.tmp");
    let file = fs::File::create(&tmp).with_context(|| format!("Écriture impossible : {}", tmp.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    add_dir_to_zip(&mut zip, dir, prefix)?;
    zip.finish()?;
    fs::rename(&tmp, archive)?;
    Ok(())
}

pub fn add_dir_to_zip<W: Write + std::io::Seek>(zip: &mut zip::ZipWriter<W>, dir: &Path, prefix: &str) -> Result<()> {
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in fs::read_dir(&current)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            let rel = path.strip_prefix(dir)?.to_string_lossy().replace('\\', "/");
            let name = if prefix.is_empty() { rel } else { format!("{prefix}/{rel}") };
            if kind.is_dir() {
                zip.add_directory(format!("{name}/"), options)?;
                stack.push(path);
            } else if kind.is_file() {
                // session.lock is held open by a running game; it is never needed in a copy.
                if entry.file_name() == "session.lock" {
                    continue;
                }
                zip.start_file(name, options)?;
                let mut f = fs::File::open(&path)?;
                std::io::copy(&mut f, zip)?;
            }
        }
    }
    Ok(())
}

pub fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}

/// "12,3 Mo" style sizes.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["o", "Ko", "Mo", "Go", "To"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} o")
    } else {
        format!("{:.1} {}", v, UNITS[unit]).replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_join_refuses_escapes() {
        let base = Path::new("base");
        assert!(safe_join(base, "../x").is_err());
        assert!(safe_join(base, "a/../../x").is_err());
        assert!(safe_join(base, "/etc/passwd").is_err());
        assert!(safe_join(base, "C:\\Windows").is_err());
        assert!(safe_join(base, "").is_err());
        assert_eq!(safe_join(base, "mods/a.jar").unwrap(), base.join("mods").join("a.jar"));
    }

    #[test]
    fn slug_is_folder_safe() {
        assert_eq!(slug("Mon Pack: 1.20 / Fabric"), "Mon-Pack-1.20-Fabric");
        assert_eq!(slug("///"), "instance");
    }

    #[test]
    fn human_sizes() {
        assert_eq!(human_size(512), "512 o");
        assert_eq!(human_size(1536), "1,5 Ko");
    }
}

#[cfg(test)]
mod lossy_lines_tests {
    #[test]
    fn a_line_in_another_encoding_does_not_end_the_stream() {
        // "spécifié" in Windows-1252, as Java 8 prints it on a French Windows.
        let output: &[u8] = b"first\r\nsp\xe9cifi\xe9\nDone (1,1s)!\n";
        let lines: Vec<String> = super::lossy_lines(output).collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "first");
        assert!(lines[1].starts_with("sp") && lines[1].ends_with('\u{fffd}'));
        assert_eq!(lines[2], "Done (1,1s)!");
    }
}
