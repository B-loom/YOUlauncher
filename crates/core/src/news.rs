//! Minecraft news for the home page: Java Edition patch notes, the feed Mojang publishes for
//! its own launcher on launchercontent.mojang.com.

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::{http, Core};

const PATCH_NOTES: &str = "https://launchercontent.mojang.com/v2/javaPatchNotes.json";
const CONTENT: &str = "https://launchercontent.mojang.com";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub title: String,
    pub version: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub short_text: String,
    #[serde(default)]
    pub image: Option<Image>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Image {
    pub url: String,
}

impl Entry {
    pub fn image_url(&self) -> Option<String> {
        self.image.as_ref().map(|i| if i.url.starts_with("http") { i.url.clone() } else { format!("{CONTENT}{}", i.url) })
    }
    pub fn day(&self) -> &str {
        self.date.get(..10).unwrap_or(&self.date)
    }
}

#[derive(Deserialize)]
struct Feed {
    entries: Vec<Entry>,
}

/// The latest patch notes, newest first.
pub async fn latest(core: &Core, count: usize) -> Result<Vec<Entry>> {
    let feed: Feed = http::get_json(&core.http, PATCH_NOTES).await.context("Actualités Minecraft indisponibles")?;
    let mut entries = feed.entries;
    entries.sort_by(|a, b| b.date.cmp(&a.date));
    entries.truncate(count);
    Ok(entries)
}
