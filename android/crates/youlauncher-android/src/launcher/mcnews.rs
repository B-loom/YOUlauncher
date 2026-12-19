//! Minecraft news on the launcher's home (as the PC's, crates/core news.rs): the Java Edition patch
//! notes Mojang publishes for its own launcher on launchercontent.mojang.com, with their pictures
//! made small, fetched once in the background. Offline, the home keeps this build's news.
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui::{Color32, ColorImage};

use crate::log;

const PATCH_NOTES: &str = "https://launchercontent.mojang.com/v2/javaPatchNotes.json";
const CONTENT: &str = "https://launchercontent.mojang.com";
/// The cards the home shows.
const COUNT: usize = 6;
/// A picture's width once made small: a card is about 300 points wide.
const PICTURE_WIDTH: usize = 400;
/// A picture bigger than this is left out.
const MAX_PICTURE: u64 = 6 << 20;
/// Fetches before giving up, 15 s apart.
const TRIES: u32 = 12;

/// One patch note: its title, "release" or "snapshot", its day (dd/mm/yyyy) and picture.
pub struct Entry {
    pub title: String,
    pub kind: String,
    pub day: String,
    pub picture: Option<ColorImage>,
}

/// The fetch under way, then its entries, taken once by the launcher (`take`).
#[derive(Clone, Default)]
pub struct Feed(Arc<Mutex<Option<Vec<Entry>>>>);

impl Feed {
    /// Starts the fetch on its own thread. `ctx` is asked to draw again once the news is there:
    /// the launcher draws only when touched, and the home kept this build's news until then.
    pub fn start(user_agent: &'static str, ctx: egui::Context) -> Self {
        let feed = Self::default();
        let slot = feed.0.clone();
        // Tried again for a few minutes: at start the network is often not up yet (Wi-Fi waking,
        // the phone's data saver), and one failure left the home without the news.
        let spawned = std::thread::Builder::new().name("mc-news".into()).spawn(move || {
            for attempt in 1..=TRIES {
                match fetch(user_agent) {
                    Ok(entries) if !entries.is_empty() => {
                        *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(entries);
                        ctx.request_repaint();
                        return;
                    }
                    Ok(_) => log!("Minecraft news: none (try {attempt})"),
                    Err(e) => log!("Minecraft news: {e} (try {attempt})"),
                }
                std::thread::sleep(Duration::from_secs(15));
            }
        });
        if let Err(e) = spawned {
            log!("Minecraft news: no thread: {e}");
        }
        feed
    }

    /// The entries, once fetched (then never again).
    pub fn take(&self) -> Option<Vec<Entry>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

fn fetch(user_agent: &str) -> Result<Vec<Entry>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent(user_agent)
        .build();
    let feed = agent.get(PATCH_NOTES).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let feed: serde_json::Value = serde_json::from_str(&feed).map_err(|e| e.to_string())?;
    let mut entries: Vec<&serde_json::Value> = feed["entries"].as_array().ok_or("no entries")?.iter().collect();
    entries.sort_by(|a, b| b["date"].as_str().unwrap_or("").cmp(a["date"].as_str().unwrap_or("")));
    Ok(entries
        .into_iter()
        .take(COUNT)
        .map(|e| {
            let date = e["date"].as_str().unwrap_or("");
            let day = match (date.get(0..4), date.get(5..7), date.get(8..10)) {
                (Some(y), Some(m), Some(d)) => format!("{d}/{m}/{y}"),
                _ => date.to_owned(),
            };
            let picture = e["image"]["url"].as_str().and_then(|url| {
                let url = if url.starts_with("http") { url.to_owned() } else { format!("{CONTENT}{url}") };
                let mut bytes = Vec::new();
                agent.get(&url).call().ok()?.into_reader().take(MAX_PICTURE).read_to_end(&mut bytes).ok()?;
                decode(&bytes)
            });
            Entry {
                title: e["title"].as_str().unwrap_or("").to_owned(),
                kind: e["type"].as_str().unwrap_or("").to_owned(),
                day,
                picture,
            }
        })
        .collect())
}

/// A JPEG (or PNG) made `PICTURE_WIDTH` wide.
fn decode(bytes: &[u8]) -> Option<ColorImage> {
    if bytes.starts_with(b"\x89PNG") {
        return super::library::decode_png(bytes, PICTURE_WIDTH);
    }
    let mut decoder = zune_jpeg::JpegDecoder::new(bytes);
    let pixels = decoder.decode().ok()?;
    let (w, h) = decoder.dimensions()?;
    let channels = pixels.len().checked_div(w * h)?;
    if w == 0 || h == 0 || channels == 0 {
        return None;
    }
    let (tw, th) = if w > PICTURE_WIDTH { (PICTURE_WIDTH, (h * PICTURE_WIDTH / w).max(1)) } else { (w, h) };
    let mut out = Vec::with_capacity(tw * th);
    for y in 0..th {
        for x in 0..tw {
            // The 2x2 around the point: less shimmer than the nearest pixel alone.
            let (sx, sy) = (x * w / tw, y * h / th);
            let mut sum = [0u32; 3];
            let mut n = 0;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (px, py) = ((sx + dx).min(w - 1), (sy + dy).min(h - 1));
                let i = (py * w + px) * channels;
                for c in 0..3 {
                    sum[c] += u32::from(pixels[i + c.min(channels - 1)]);
                }
                n += 1;
            }
            out.push(Color32::from_rgb((sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8));
        }
    }
    Some(ColorImage { size: [tw, th], pixels: out })
}
