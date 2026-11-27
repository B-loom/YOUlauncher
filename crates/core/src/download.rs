//! The download engine. Every file is streamed to `<name>.part`, hashed while it arrives, and
//! renamed to its final path only when its size and SHA-1 match what the source published. A file
//! at its final path is therefore whole, which is what makes skipping and resuming safe.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use futures_util::{StreamExt, TryStreamExt};
use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;

use crate::jobs::{Cancelled, Job};
use crate::{http, util};

#[derive(Debug, Clone)]
pub struct FileSpec {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

impl FileSpec {
    pub fn new(url: impl Into<String>, path: PathBuf, sha1: Option<String>, size: Option<u64>) -> FileSpec {
        FileSpec { url: url.into(), path, sha1: sha1.map(|s| s.to_ascii_lowercase()), size }
    }
}

/// How existing files are checked before being skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verify {
    /// Size only: files at their final path were hash-checked when written.
    Size,
    /// Recompute every SHA-1 (repair).
    Full,
}

/// Downloads every missing or damaged file, `parallel` at a time.
pub async fn fetch_all(http: &reqwest::Client, job: &Job, mut files: Vec<FileSpec>, parallel: usize, verify: Verify) -> Result<()> {
    let mut seen = HashSet::new();
    files.retain(|f| seen.insert(f.path.clone()));
    job.check()?;
    let todo: Vec<FileSpec> = tokio::task::spawn_blocking(move || {
        files.into_iter().filter(|f| !is_valid(f, verify)).collect()
    })
    .await
    .context("Vérification des fichiers interrompue")?;
    if todo.is_empty() {
        return Ok(());
    }
    let bytes: u64 = todo.iter().filter_map(|f| f.size).sum();
    job.add_total(todo.len() as u64, bytes);
    futures_util::stream::iter(todo.into_iter().map(|f| fetch_one(http, job, f)))
        .buffer_unordered(parallel.clamp(1, 32))
        .try_collect::<Vec<()>>()
        .await?;
    Ok(())
}

/// Whether a file at its final path can be kept.
pub fn is_valid(f: &FileSpec, verify: Verify) -> bool {
    let Ok(meta) = std::fs::metadata(&f.path) else { return false };
    if !meta.is_file() {
        return false;
    }
    if let Some(size) = f.size {
        if meta.len() != size {
            return false;
        }
    }
    match (&f.sha1, verify) {
        (Some(expected), Verify::Full) => util::sha1_file(&f.path).map(|h| &h == expected).unwrap_or(false),
        _ => true,
    }
}

async fn fetch_one(http: &reqwest::Client, job: &Job, f: FileSpec) -> Result<()> {
    let mut last = None;
    for attempt in 0..3u64 {
        job.check()?;
        let mut written = 0;
        match try_fetch(http, job, &f, &mut written).await {
            Ok(()) => {
                job.files_done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                return Ok(());
            }
            Err(e) => {
                job.remove_bytes(written);
                if e.downcast_ref::<Cancelled>().is_some() {
                    return Err(e);
                }
                last = Some(e);
                tokio::time::sleep(Duration::from_millis(600 * (attempt + 1))).await;
            }
        }
    }
    let name = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Err(last.expect("at least one attempt").context(format!("Téléchargement impossible : {name}")))
}

async fn try_fetch(http: &reqwest::Client, job: &Job, f: &FileSpec, written: &mut u64) -> Result<()> {
    if f.url.is_empty() {
        bail!("aucune adresse de téléchargement et fichier absent ({})", f.path.display());
    }
    let resp = http.get(&f.url).send().await.with_context(|| format!("connexion à {}", http::host(&f.url)))?;
    if !resp.status().is_success() {
        bail!("{} a répondu {}", http::host(&f.url), resp.status());
    }
    if f.size.is_none() {
        if let Some(len) = resp.content_length() {
            job.bytes_total.fetch_add(len, std::sync::atomic::Ordering::Relaxed);
        }
    }
    let parent = f.path.parent().context("chemin sans dossier")?;
    tokio::fs::create_dir_all(parent).await.with_context(|| format!("création de {}", parent.display()))?;
    let part = PathBuf::from(format!("{}.part", f.path.display()));
    let result = async {
        let mut out = tokio::fs::File::create(&part).await.with_context(|| format!("écriture de {}", part.display()))?;
        let mut hasher = Sha1::new();
        let mut stream = resp.bytes_stream();
        loop {
            let next = tokio::time::timeout(Duration::from_secs(30), stream.next())
                .await
                .map_err(|_| anyhow!("aucune donnée reçue depuis 30 s"))?;
            let Some(chunk) = next else { break };
            let chunk = chunk.context("connexion interrompue")?;
            job.check()?;
            hasher.update(&chunk);
            out.write_all(&chunk).await?;
            *written += chunk.len() as u64;
            job.add_bytes(chunk.len() as u64);
        }
        out.flush().await?;
        drop(out);
        if let Some(size) = f.size {
            if *written != size {
                bail!("taille reçue {} au lieu de {}", written, size);
            }
        }
        if let Some(expected) = &f.sha1 {
            let got = hex::encode(hasher.finalize());
            if &got != expected {
                bail!("empreinte SHA-1 incorrecte (fichier corrompu ou modifié)");
            }
        }
        tokio::fs::rename(&part, &f.path).await.with_context(|| format!("écriture de {}", f.path.display()))?;
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
    }
    result
}
