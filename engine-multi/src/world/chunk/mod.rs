use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::BuildHasherDefault;

use leafish_protocol::types::hash::FNVHash;
use leafish_shared::position::Position;

use crate::world::biome;

pub use self::chunk_section::*;
use bevy_ecs::prelude::Entity;

mod chunk_section;

/// The lowest section a column holds (YOUlauncher): -4, as 1.18+ worlds start at y = -64. Older
/// versions' worlds (y 0 to 255) fill sections 0 to 15 of the same columns.
pub const MIN_SECTION: i32 = -4;
/// Sections per column: y -64 to 319.
pub const SECTIONS: usize = 24;
/// The lowest block y a column holds.
pub const MIN_Y: i32 = MIN_SECTION * 16;
/// One past the highest block y a column holds.
pub const MAX_Y: i32 = MIN_Y + SECTIONS as i32 * 16;

/// The array index of world section `sy`, if a column has it.
#[inline]
pub fn section_index(sy: i32) -> Option<usize> {
    let i = sy - MIN_SECTION;
    (0..SECTIONS as i32).contains(&i).then_some(i as usize)
}

#[derive(PartialEq, Eq, Hash, Clone, Copy, PartialOrd, Ord)]
pub struct CPos(pub i32, pub i32);

#[derive(Clone)]
pub struct Chunk {
    pub(crate) position: CPos,

    /// By [`section_index`].
    pub(crate) sections: [Option<ChunkSection>; SECTIONS],
    pub(crate) sections_rendered_on: [u32; SECTIONS],
    pub(crate) biomes: [u8; 16 * 16],

    /// The highest non-air block's y per column ([`MIN_Y`] - 1 for none).
    pub(crate) heightmap: [i16; 16 * 16],
    pub(crate) heightmap_dirty: bool,

    pub(crate) block_entities: HashMap<Position, Entity, BuildHasherDefault<FNVHash>>,
}

impl Chunk {
    pub(crate) fn new(pos: CPos) -> Chunk {
        Chunk {
            position: pos,
            sections: Default::default(),
            sections_rendered_on: [0; SECTIONS],
            biomes: [0; 16 * 16],
            heightmap: [(MIN_Y - 1) as i16; 16 * 16],
            heightmap_dirty: true,
            block_entities: HashMap::with_hasher(BuildHasherDefault::default()),
        }
    }

    /// Whether a new section at `s_idx` starts lit by the sky: nothing above it yet.
    fn sky_above(&self, s_idx: usize) -> bool {
        self.sections.iter().skip(s_idx).all(|v| v.is_none())
    }

    fn new_section(&mut self, s_idx: usize) {
        let fill_sky = self.sky_above(s_idx);
        self.sections[s_idx] = Some(ChunkSection::new(s_idx as u8, fill_sky));
    }

    pub(crate) fn calculate_heightmap(&mut self) {
        for x in 0..16 {
            for z in 0..16 {
                let idx = ((z << 4) | x) as usize;
                self.heightmap[idx] = (MIN_Y - 1) as i16;
                for sy in (MIN_Y..MAX_Y).rev() {
                    if let block::Air { .. } = self.get_block(x, sy, z) {
                        continue;
                    }
                    self.heightmap[idx] = sy as i16;
                    break;
                }
            }
        }
        self.heightmap_dirty = true;
    }

    pub(crate) fn set_block(&mut self, x: i32, y: i32, z: i32, b: block::Block) -> bool {
        let Some(s_idx) = section_index(y >> 4) else {
            return false;
        };
        if self.sections[s_idx].is_none() {
            if let block::Air {} = b {
                return false;
            }
            self.new_section(s_idx);
        }
        {
            let section = self.sections[s_idx].as_mut().unwrap();
            if !section.set_block(x, y & 0xF, z, b) {
                return false;
            }
        }
        let idx = ((z << 4) | x) as usize;
        match i32::from(self.heightmap[idx]).cmp(&y) {
            Ordering::Less => {
                self.heightmap[idx] = y as i16;
                self.heightmap_dirty = true;
            }
            Ordering::Equal => {
                // Find a new lowest
                self.heightmap[idx] = (MIN_Y - 1) as i16;
                for sy in (MIN_Y..y).rev() {
                    if let block::Air { .. } = self.get_block(x, sy, z) {
                        continue;
                    }
                    self.heightmap[idx] = sy as i16;
                    break;
                }
                self.heightmap_dirty = true;
            }
            Ordering::Greater => (),
        }
        true
    }

    pub(crate) fn get_block(&self, x: i32, y: i32, z: i32) -> block::Block {
        let Some(s_idx) = section_index(y >> 4) else {
            return block::Air {};
        };
        match self.sections[s_idx].as_ref() {
            Some(sec) => sec.get_block(x, y & 0xF, z),
            None => block::Air {},
        }
    }

    pub(crate) fn get_block_light(&self, x: i32, y: i32, z: i32) -> u8 {
        let Some(s_idx) = section_index(y >> 4) else {
            return 0;
        };
        match self.sections[s_idx].as_ref() {
            Some(sec) => sec.get_block_light(x, y & 0xF, z),
            None => 0,
        }
    }

    pub(crate) fn set_block_light(&mut self, x: i32, y: i32, z: i32, light: u8) {
        let Some(s_idx) = section_index(y >> 4) else {
            return;
        };
        if self.sections[s_idx].is_none() {
            if light == 0 {
                return;
            }
            self.new_section(s_idx);
        }
        if let Some(sec) = self.sections[s_idx].as_mut() {
            sec.set_block_light(x, y & 0xF, z, light)
        }
    }

    pub(crate) fn get_sky_light(&self, x: i32, y: i32, z: i32) -> u8 {
        let Some(s_idx) = section_index(y >> 4) else {
            return 15;
        };
        match self.sections[s_idx].as_ref() {
            Some(sec) => sec.get_sky_light(x, y & 0xF, z),
            None => 15,
        }
    }

    pub(crate) fn set_sky_light(&mut self, x: i32, y: i32, z: i32, light: u8) {
        let Some(s_idx) = section_index(y >> 4) else {
            return;
        };
        if self.sections[s_idx].is_none() {
            if light == 15 {
                return;
            }
            self.new_section(s_idx);
        }
        if let Some(sec) = self.sections[s_idx].as_mut() {
            sec.set_sky_light(x, y & 0xF, z, light)
        }
    }

    // TODO: make use of "get_biome"
    #[allow(dead_code)]
    fn get_biome(&self, x: i32, z: i32) -> biome::Biome {
        biome::Biome::by_id(self.biomes[((z << 4) | x) as usize] as usize)
    }

    pub fn capture_snapshot(&self) -> ChunkSnapshot {
        let mut snapshot_sections: [Option<ChunkSectionSnapshot>; SECTIONS] = Default::default();
        for section in self.sections.iter().enumerate() {
            if section.1.is_some() {
                snapshot_sections[section.0] =
                    Some(section.1.as_ref().unwrap().capture_snapshot(self.biomes));
            }
        }
        ChunkSnapshot {
            position: self.position,
            sections: snapshot_sections,
            biomes: self.biomes,
            heightmap: self.heightmap,
        }
    }
}

pub struct ChunkSnapshot {
    pub position: CPos,
    pub sections: [Option<ChunkSectionSnapshot>; SECTIONS],
    pub biomes: [u8; 16 * 16],
    pub heightmap: [i16; 16 * 16],
}
