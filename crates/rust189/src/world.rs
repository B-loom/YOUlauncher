//! A 1.8.9 world on disk (`level.dat` + Anvil regions) and the chunks loaded in memory.
//! Worlds saved here open in Minecraft Java Edition 1.8.9 and the other way round.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::blocks::{State, AIR};
use crate::gen;
use crate::nbt::{self, compound, Tag};
use crate::region::{self, RegionFile};

pub const HEIGHT: usize = 256;
/// `version` of `level.dat` for Anvil worlds (1.2 to 1.8.9).
const ANVIL: i64 = 19133;

pub fn idx(x: usize, y: usize, z: usize) -> usize {
    (y << 8) | (z << 4) | x
}

pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: Vec<State>,
    pub biomes: Vec<u8>,
    /// The chunk's original `Level` compound (entities, tile entities…), kept on save.
    pub raw: Option<Tag>,
    /// Changed since loaded: written on the next save.
    pub dirty: bool,
}

impl Chunk {
    pub fn empty(x: i32, z: i32) -> Chunk {
        Chunk { x, z, blocks: vec![AIR; 16 * 16 * HEIGHT], biomes: vec![1; 256], raw: None, dirty: false }
    }

    fn from_nbt(root: &Tag, x: i32, z: i32) -> Result<Chunk> {
        let level = root.get("Level").context("Chunk sans Level")?;
        let mut c = Chunk::empty(x, z);
        if let Some(b) = level.get("Biomes").and_then(Tag::bytes) {
            if b.len() == 256 {
                c.biomes = b.to_vec();
            }
        }
        for s in level.get("Sections").and_then(Tag::list).unwrap_or(&[]) {
            let Some(sy) = s.get("Y").and_then(Tag::int) else { continue };
            if !(0..16).contains(&sy) {
                continue;
            }
            let Some(ids) = s.get("Blocks").and_then(Tag::bytes) else { continue };
            if ids.len() != 4096 {
                continue;
            }
            let data = s.get("Data").and_then(Tag::bytes).filter(|d| d.len() == 2048);
            let add = s.get("Add").and_then(Tag::bytes).filter(|d| d.len() == 2048);
            let nib = |a: &[u8], i: usize| ((a[i >> 1] >> ((i & 1) * 4)) & 15) as u16;
            let base = sy as usize * 4096;
            for i in 0..4096 {
                let mut id = ids[i] as u16;
                if let Some(a) = add {
                    id |= nib(a, i) << 8;
                }
                let meta = data.map(|d| nib(d, i)).unwrap_or(0);
                c.blocks[base + i] = (id.min(4095) << 4) | meta;
            }
        }
        c.raw = Some(level.clone());
        Ok(c)
    }

    fn to_nbt(&self, now_ticks: i64) -> Tag {
        let mut sections = Vec::new();
        let mut heightmap = vec![0i32; 256];
        for z in 0..16 {
            for x in 0..16 {
                for y in (0..HEIGHT).rev() {
                    if self.blocks[idx(x, y, z)] != AIR {
                        heightmap[z * 16 + x] = y as i32 + 1;
                        break;
                    }
                }
            }
        }
        for sy in 0..16usize {
            let part = &self.blocks[sy * 4096..(sy + 1) * 4096];
            if part.iter().all(|&b| b == AIR) {
                continue;
            }
            let mut ids = vec![0u8; 4096];
            let mut data = vec![0u8; 2048];
            let mut add = vec![0u8; 2048];
            let mut has_add = false;
            let mut sky = vec![0u8; 2048];
            for (i, &s) in part.iter().enumerate() {
                let (id, meta) = (s >> 4, (s & 15) as u8);
                ids[i] = (id & 255) as u8;
                data[i >> 1] |= meta << ((i & 1) * 4);
                if id > 255 {
                    has_add = true;
                    add[i >> 1] |= ((id >> 8) as u8 & 15) << ((i & 1) * 4);
                }
                // Rough sky light: full above the highest block of the column. Java Edition
                // recomputes the light of chunks saved with LightPopulated = 0.
                let (x, y, z) = (i & 15, sy * 16 + (i >> 8), (i >> 4) & 15);
                if y as i32 >= heightmap[z * 16 + x] {
                    sky[i >> 1] |= 15 << ((i & 1) * 4);
                }
            }
            let mut sec = vec![
                ("Y", Tag::Byte(sy as i8)),
                ("Blocks", Tag::ByteArray(ids)),
                ("Data", Tag::ByteArray(data)),
                ("BlockLight", Tag::ByteArray(vec![0; 2048])),
                ("SkyLight", Tag::ByteArray(sky)),
            ];
            if has_add {
                sec.push(("Add", Tag::ByteArray(add)));
            }
            sections.push(compound(sec));
        }
        let mut level = self.raw.clone().unwrap_or_else(|| {
            compound(vec![
                ("xPos", Tag::Int(self.x)),
                ("zPos", Tag::Int(self.z)),
                ("InhabitedTime", Tag::Long(0)),
                ("Entities", Tag::List(10, vec![])),
                ("TileEntities", Tag::List(10, vec![])),
            ])
        });
        level.set("xPos", Tag::Int(self.x));
        level.set("zPos", Tag::Int(self.z));
        level.set("LastUpdate", Tag::Long(now_ticks));
        level.set("TerrainPopulated", Tag::Byte(1));
        level.set("LightPopulated", Tag::Byte(0));
        level.set("V", Tag::Byte(1));
        level.set("Biomes", Tag::ByteArray(self.biomes.clone()));
        level.set("HeightMap", Tag::IntArray(heightmap));
        level.set("Sections", Tag::List(10, sections));
        compound(vec![("Level", level)])
    }
}

/// Summary shown in the world list.
pub struct WorldEntry {
    pub folder: String,
    pub name: String,
    pub last_played: i64,
    /// `None` when the world can be opened; otherwise why not.
    pub problem: Option<String>,
}

pub fn list(saves: &Path) -> Vec<WorldEntry> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(saves) else { return out };
    for e in rd.flatten() {
        let dir = e.path();
        if !dir.join("level.dat").is_file() {
            continue;
        }
        let folder = e.file_name().to_string_lossy().into_owned();
        match std::fs::read(dir.join("level.dat")).map_err(anyhow::Error::from).and_then(|d| nbt::parse_gzip(&d)) {
            Ok(root) => {
                let data = root.get("Data");
                let name = data.and_then(|d| d.get("LevelName")).and_then(Tag::str).unwrap_or(&folder).to_string();
                let last_played = data.and_then(|d| d.get("LastPlayed")).and_then(Tag::int).unwrap_or(0);
                out.push(WorldEntry { folder, name, last_played, problem: compat(&root).err().map(|e| e.to_string()) });
            }
            Err(e) => out.push(WorldEntry { folder: folder.clone(), name: folder, last_played: 0, problem: Some(format!("level.dat illisible : {e}")) }),
        }
    }
    out.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    out
}

fn compat(root: &Tag) -> Result<()> {
    let data = root.get("Data").context("level.dat sans Data")?;
    if data.get("DataVersion").is_some() {
        bail!("Monde d'une version plus récente (1.9 ou plus) : non compatible 1.8.9");
    }
    if data.get("version").and_then(Tag::int) != Some(ANVIL) {
        bail!("Format de monde trop ancien (avant Anvil)");
    }
    Ok(())
}

pub struct PlayerSave {
    pub pos: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
}

pub struct World {
    pub dir: PathBuf,
    pub name: String,
    pub seed: i64,
    level: Tag,
    pub chunks: HashMap<(i32, i32), Chunk>,
    regions: HashMap<(i32, i32), RegionFile>,
    dirty_regions: std::collections::HashSet<(i32, i32)>,
    pub started: std::time::Instant,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Folder name from a world name, avoiding characters Windows refuses and existing folders.
fn folder_for(saves: &Path, name: &str) -> PathBuf {
    let mut base: String = name.chars().map(|c| if c.is_alphanumeric() || " -_()".contains(c) { c } else { '_' }).collect();
    base = base.trim().trim_end_matches('.').to_string();
    if base.is_empty() || ["CON", "PRN", "AUX", "NUL", "COM1", "LPT1"].contains(&base.to_uppercase().as_str()) {
        base = "Monde".into();
    }
    let mut p = saves.join(&base);
    let mut n = 1;
    while p.exists() {
        p = saves.join(format!("{base} ({n})"));
        n += 1;
    }
    p
}

impl World {
    pub fn create(saves: &Path, name: &str, seed: i64) -> Result<World> {
        let dir = folder_for(saves, name);
        std::fs::create_dir_all(dir.join("region"))?;
        let (sx, sy, sz) = gen::spawn(seed);
        let player = compound(vec![
            ("Pos", Tag::List(6, vec![Tag::Double(sx as f64 + 0.5), Tag::Double(sy as f64), Tag::Double(sz as f64 + 0.5)])),
            ("Motion", Tag::List(6, vec![Tag::Double(0.0), Tag::Double(0.0), Tag::Double(0.0)])),
            ("Rotation", Tag::List(5, vec![Tag::Float(0.0), Tag::Float(0.0)])),
            ("OnGround", Tag::Byte(1)),
            ("Dimension", Tag::Int(0)),
            ("playerGameType", Tag::Int(1)),
            ("Health", Tag::Float(20.0)),
            ("foodLevel", Tag::Int(20)),
            (
                "abilities",
                compound(vec![
                    ("flying", Tag::Byte(0)),
                    ("mayfly", Tag::Byte(1)),
                    ("instabuild", Tag::Byte(1)),
                    ("invulnerable", Tag::Byte(1)),
                    ("mayBuild", Tag::Byte(1)),
                    ("flySpeed", Tag::Float(0.05)),
                    ("walkSpeed", Tag::Float(0.1)),
                ]),
            ),
        ]);
        let data = compound(vec![
            ("version", Tag::Int(ANVIL as i32)),
            ("initialized", Tag::Byte(1)),
            ("LevelName", Tag::String(name.to_string())),
            ("generatorName", Tag::String("default".into())),
            ("generatorVersion", Tag::Int(1)),
            ("generatorOptions", Tag::String(String::new())),
            ("RandomSeed", Tag::Long(seed)),
            ("MapFeatures", Tag::Byte(1)),
            ("LastPlayed", Tag::Long(now_ms())),
            ("SizeOnDisk", Tag::Long(0)),
            ("allowCommands", Tag::Byte(1)),
            ("hardcore", Tag::Byte(0)),
            ("GameType", Tag::Int(1)),
            ("Difficulty", Tag::Byte(2)),
            ("Time", Tag::Long(0)),
            ("DayTime", Tag::Long(6000)),
            ("SpawnX", Tag::Int(sx)),
            ("SpawnY", Tag::Int(sy)),
            ("SpawnZ", Tag::Int(sz)),
            ("raining", Tag::Byte(0)),
            ("thundering", Tag::Byte(0)),
            ("Player", player),
        ]);
        let level = compound(vec![("Data", data)]);
        std::fs::write(dir.join("level.dat"), nbt::write_gzip(&level)?)?;
        World::open(&dir)
    }

    pub fn open(dir: &Path) -> Result<World> {
        let bytes = std::fs::read(dir.join("level.dat")).with_context(|| format!("Monde introuvable : {}", dir.display()))?;
        let level = nbt::parse_gzip(&bytes).context("level.dat illisible")?;
        compat(&level)?;
        let data = level.get("Data").context("level.dat sans Data")?;
        let seed = data.get("RandomSeed").and_then(Tag::int).unwrap_or(0);
        let name = data.get("LevelName").and_then(Tag::str).unwrap_or("Monde").to_string();
        // Keep a copy of the original level.dat, as Java Edition does.
        let _ = std::fs::write(dir.join("level.dat_old"), &bytes);
        Ok(World {
            dir: dir.to_path_buf(),
            name,
            seed,
            level,
            chunks: HashMap::new(),
            regions: HashMap::new(),
            dirty_regions: Default::default(),
            started: std::time::Instant::now(),
        })
    }

    pub fn player(&self) -> PlayerSave {
        let data = self.level.get("Data");
        let spawn = |k: &str, d: i64| data.and_then(|d| d.get(k)).and_then(Tag::int).unwrap_or(d) as f64;
        let mut p = PlayerSave { pos: [spawn("SpawnX", 0) + 0.5, spawn("SpawnY", 80), spawn("SpawnZ", 0) + 0.5], yaw: 0.0, pitch: 0.0, flying: false };
        if let Some(pl) = data.and_then(|d| d.get("Player")) {
            if let Some(pos) = pl.get("Pos").and_then(Tag::list) {
                if pos.len() == 3 {
                    p.pos = [pos[0].num().unwrap_or(0.0), pos[1].num().unwrap_or(80.0), pos[2].num().unwrap_or(0.0)];
                }
            }
            if let Some(rot) = pl.get("Rotation").and_then(Tag::list) {
                if rot.len() == 2 {
                    p.yaw = rot[0].num().unwrap_or(0.0) as f32;
                    p.pitch = rot[1].num().unwrap_or(0.0) as f32;
                }
            }
            p.flying = pl.get("abilities").and_then(|a| a.get("flying")).and_then(Tag::int) == Some(1);
        }
        p
    }

    fn region(&mut self, cx: i32, cz: i32) -> Result<&mut RegionFile> {
        let key = (cx >> 5, cz >> 5);
        if !self.regions.contains_key(&key) {
            let r = RegionFile::open(&region::path(&self.dir.join("region"), cx, cz))?;
            self.regions.insert(key, r);
        }
        Ok(self.regions.get_mut(&key).expect("region"))
    }

    /// Loads a chunk from disk, or generates it if it was never created.
    pub fn load_chunk(&mut self, cx: i32, cz: i32) -> Result<()> {
        if self.chunks.contains_key(&(cx, cz)) {
            return Ok(());
        }
        let seed = self.seed;
        let tag = self.region(cx, cz)?.read_chunk(cx, cz)?;
        let chunk = match tag {
            Some(t) => {
                let terrain = t.get("Level").and_then(|l| l.get("TerrainPopulated")).and_then(Tag::int).unwrap_or(1);
                let mut c = Chunk::from_nbt(&t, cx, cz)?;
                if terrain == 0 && c.blocks.iter().all(|&b| b == AIR) {
                    c = gen::generate(seed, cx, cz);
                }
                c
            }
            None => gen::generate(seed, cx, cz),
        };
        self.chunks.insert((cx, cz), chunk);
        Ok(())
    }

    /// Unloads a chunk; a modified chunk is first written to its region (in memory).
    pub fn unload_chunk(&mut self, cx: i32, cz: i32) -> Result<()> {
        if let Some(c) = self.chunks.remove(&(cx, cz)) {
            if c.dirty {
                let tag = c.to_nbt(self.ticks());
                let now = (now_ms() / 1000) as u32;
                self.region(cx, cz)?.write_chunk(cx, cz, &tag, now)?;
                self.dirty_regions.insert((cx >> 5, cz >> 5));
            }
        }
        Ok(())
    }

    fn ticks(&self) -> i64 {
        self.started.elapsed().as_millis() as i64 / 50
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> State {
        if !(0..HEIGHT as i32).contains(&y) {
            return AIR;
        }
        match self.chunks.get(&(x >> 4, z >> 4)) {
            Some(c) => c.blocks[idx((x & 15) as usize, y as usize, (z & 15) as usize)],
            None => AIR,
        }
    }

    pub fn is_loaded(&self, x: i32, z: i32) -> bool {
        self.chunks.contains_key(&(x >> 4, z >> 4))
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, s: State) -> bool {
        if !(0..HEIGHT as i32).contains(&y) {
            return false;
        }
        match self.chunks.get_mut(&(x >> 4, z >> 4)) {
            Some(c) => {
                c.blocks[idx((x & 15) as usize, y as usize, (z & 15) as usize)] = s;
                c.dirty = true;
                true
            }
            None => false,
        }
    }

    /// Writes every modified chunk and the player to disk.
    pub fn save(&mut self, player: &PlayerSave) -> Result<()> {
        let ticks = self.ticks();
        let now = (now_ms() / 1000) as u32;
        let dirty: Vec<(i32, i32)> = self.chunks.iter().filter(|(_, c)| c.dirty).map(|(k, _)| *k).collect();
        for (cx, cz) in dirty {
            let tag = self.chunks[&(cx, cz)].to_nbt(ticks);
            self.region(cx, cz)?.write_chunk(cx, cz, &tag, now)?;
            self.dirty_regions.insert((cx >> 5, cz >> 5));
            if let Some(c) = self.chunks.get_mut(&(cx, cz)) {
                c.dirty = false;
            }
        }
        let region_dir = self.dir.join("region");
        for key in std::mem::take(&mut self.dirty_regions) {
            if let Some(r) = self.regions.get(&key) {
                r.save(&region_dir.join(format!("r.{}.{}.mca", key.0, key.1)))?;
            }
        }
        // Player and LastPlayed in level.dat.
        if let Some(data) = self.level.get_mut("Data") {
            data.set("LastPlayed", Tag::Long(now_ms()));
            let mut pl = data.get("Player").cloned().unwrap_or_else(|| compound(vec![]));
            pl.set("Pos", Tag::List(6, player.pos.iter().map(|&v| Tag::Double(v)).collect()));
            pl.set("Rotation", Tag::List(5, vec![Tag::Float(player.yaw), Tag::Float(player.pitch)]));
            pl.set("Dimension", Tag::Int(0));
            let mut ab = pl.get("abilities").cloned().unwrap_or_else(|| compound(vec![("mayfly", Tag::Byte(1)), ("instabuild", Tag::Byte(1)), ("flySpeed", Tag::Float(0.05)), ("walkSpeed", Tag::Float(0.1))]));
            ab.set("flying", Tag::Byte(player.flying as i8));
            pl.set("abilities", ab);
            data.set("Player", pl);
        }
        let tmp = self.dir.join("level.dat.tmp");
        std::fs::write(&tmp, nbt::write_gzip(&self.level)?)?;
        std::fs::rename(&tmp, self.dir.join("level.dat"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::st;

    #[test]
    fn create_edit_save_reopen() {
        let saves = std::env::temp_dir().join(format!("yl189-world-{}", std::process::id()));
        let mut w = World::create(&saves, "Test", 42).unwrap();
        w.load_chunk(0, 0).unwrap();
        w.load_chunk(-1, 0).unwrap();
        assert!(w.set(3, 200, 4, st(57, 0)));
        assert!(w.set(-5, 201, 2, st(35, 14)));
        let p = PlayerSave { pos: [1.5, 90.0, -2.5], yaw: 45.0, pitch: 10.0, flying: true };
        w.save(&p).unwrap();
        let dir = w.dir.clone();
        let mut back = World::open(&dir).unwrap();
        back.load_chunk(0, 0).unwrap();
        back.load_chunk(-1, 0).unwrap();
        assert_eq!(back.get(3, 200, 4), st(57, 0));
        assert_eq!(back.get(-5, 201, 2), st(35, 14));
        let pl = back.player();
        assert_eq!(pl.pos, [1.5, 90.0, -2.5]);
        assert!(pl.flying);
        assert_eq!(list(&saves).len(), 1);
        assert!(list(&saves)[0].problem.is_none());
        let _ = std::fs::remove_dir_all(saves);
    }
}
