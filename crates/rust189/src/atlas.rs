//! Block texture atlas built from the player's own Minecraft 1.8.9 client jar
//! (`assets/minecraft/textures/blocks/*.png`). Nothing from Mojang is shipped with YOUlauncher.

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result};

pub const TILE: u32 = 16;
pub const PER_ROW: u32 = 32;
pub const SIZE: u32 = TILE * PER_ROW;

pub struct Atlas {
    pub rgba: Vec<u8>,
    tiles: HashMap<String, u32>,
    pub missing: Vec<String>,
}

impl Atlas {
    pub fn tile(&self, name: &str) -> u32 {
        self.tiles.get(name).copied().unwrap_or(0)
    }

    /// (u0, v0, u1, v1) of a tile.
    pub fn uv(tile: u32) -> [f32; 4] {
        let (tx, ty) = (tile % PER_ROW, tile / PER_ROW);
        let s = 1.0 / PER_ROW as f32;
        // Half a texel inset avoids bleeding between neighbouring tiles.
        let e = 0.5 / SIZE as f32 * 0.25;
        [tx as f32 * s + e, ty as f32 * s + e, (tx + 1) as f32 * s - e, (ty + 1) as f32 * s - e]
    }

    #[cfg(test)]
    pub fn empty() -> Atlas {
        Atlas { rgba: Vec::new(), tiles: HashMap::new(), missing: Vec::new() }
    }

    pub fn load(jar: &Path, names: &[&str]) -> Result<Atlas> {
        let file = std::fs::File::open(jar).with_context(|| format!("Jeu 1.8.9 introuvable : {}", jar.display()))?;
        let mut zip = zip::ZipArchive::new(file).context("Le fichier du jeu 1.8.9 est illisible")?;
        let mut atlas = Atlas { rgba: vec![0; (SIZE * SIZE * 4) as usize], tiles: HashMap::new(), missing: Vec::new() };
        // Tile 0: magenta/black checker for unsupported blocks. Tile 1: plain white (lines, UI).
        atlas.put(0, &checker());
        atlas.put(1, &vec![255; (TILE * TILE * 4) as usize]);
        atlas.tiles.insert("#unknown".into(), 0);
        atlas.tiles.insert("#white".into(), 1);
        let mut next = 2;
        for &name in names {
            if atlas.tiles.contains_key(name) {
                continue;
            }
            if next >= PER_ROW * PER_ROW {
                break;
            }
            let path = format!("assets/minecraft/textures/blocks/{name}.png");
            let img = match zip.by_name(&path) {
                Ok(mut f) => {
                    let mut buf = Vec::new();
                    f.by_ref().take(4 << 20).read_to_end(&mut buf)?;
                    image::load_from_memory(&buf).ok()
                }
                Err(_) => None,
            };
            let Some(img) = img else {
                atlas.missing.push(name.to_string());
                continue;
            };
            let img = img.to_rgba8();
            // Animated textures (water, lava…) are vertical strips: take the first frame.
            let w = img.width();
            let frame = image::imageops::crop_imm(&img, 0, 0, w, w.min(img.height())).to_image();
            let frame = if w != TILE { image::imageops::resize(&frame, TILE, TILE, image::imageops::FilterType::Nearest) } else { frame };
            atlas.put(next, frame.as_raw());
            atlas.tiles.insert(name.to_string(), next);
            next += 1;
        }
        Ok(atlas)
    }

    fn put(&mut self, tile: u32, px: &[u8]) {
        let (tx, ty) = ((tile % PER_ROW) * TILE, (tile / PER_ROW) * TILE);
        for y in 0..TILE {
            let src = (y * TILE * 4) as usize;
            let dst = (((ty + y) * SIZE + tx) * 4) as usize;
            self.rgba[dst..dst + (TILE * 4) as usize].copy_from_slice(&px[src..src + (TILE * 4) as usize]);
        }
    }
}

fn checker() -> Vec<u8> {
    let mut v = Vec::with_capacity((TILE * TILE * 4) as usize);
    for y in 0..TILE {
        for x in 0..TILE {
            let on = ((x / 8) + (y / 8)) % 2 == 0;
            v.extend_from_slice(if on { &[248, 0, 248, 255] } else { &[0, 0, 0, 255] });
        }
    }
    v
}
