//! 1.8 chunk columns (`id << 4 | data` per block, light after all the sections' blocks) as 26.3's:
//! paletted sections, light sections, heightmaps and the block entities the blocks are drawn with.
use super::{ConnState, World, out};
use crate::{
    Error, Result,
    buf::{Reader, set_bit},
    chunk::{BlockEntityInfo, ChunkData, LightData, Paletted, Section, Strategy},
    ids::play::clientbound as cb,
    packets::play,
};
use horizon_core::nbt::{Compound, Tag};

/// The dimension's 26.3 shape: the lowest block y and the number of sections.
pub(super) fn shape(dimension: i32) -> (i32, usize) {
    if dimension == 0 { (-64, 24) } else { (0, 16) }
}

const BLOCKS: usize = 16 * 16 * 16;
const LIGHT: usize = 2048;

/// One 1.8 column (Chunk Data, or one of a Map Chunk Bulk's): the packets that load or update it.
pub(super) fn column(
    world: &World,
    s: &mut ConnState,
    x: i32,
    z: i32,
    mask: u16,
    ground_up: bool,
    sky: bool,
    data: &[u8],
    packets: &mut Vec<(i32, Vec<u8>)>,
) -> Result<usize> {
    if ground_up {
        s.special.remove(&(x, z));
    }
    if ground_up && mask == 0 {
        packets.push(out(
            cb::FORGET_LEVEL_CHUNK,
            &play::ForgetLevelChunk { pos: [x, z] },
        ));
        return Ok(0);
    }
    let count = mask.count_ones() as usize;
    let needed = count * (BLOCKS * 2 + LIGHT + if sky { LIGHT } else { 0 })
        + if ground_up { 256 } else { 0 };
    if data.len() < needed {
        return Err(Error::new("1.8 chunk data shorter than its sections"));
    }
    let blocks_at = |k: usize| &data[k * BLOCKS * 2..(k + 1) * BLOCKS * 2];
    let block_light_at = |k: usize| {
        let base = count * BLOCKS * 2;
        &data[base + k * LIGHT..base + (k + 1) * LIGHT]
    };
    let sky_light_at = |k: usize| {
        let base = count * (BLOCKS * 2 + LIGHT);
        &data[base + k * LIGHT..base + (k + 1) * LIGHT]
    };
    let legacy = |b: &[u8], i: usize| (u16::from(b[i * 2]) | u16::from(b[i * 2 + 1]) << 8) as usize;
    let (min_y, sections) = shape(s.dimension);
    let offset = (-min_y / 16) as usize;
    let rank = |section: usize| (mask & ((1u16 << section) - 1)).count_ones() as usize;

    if !ground_up {
        // A partial column: its sections' every block and light, as section updates.
        for section in 0..16 {
            if mask & (1 << section) == 0 {
                continue;
            }
            let k = rank(section);
            let b = blocks_at(k);
            let changes = (0..BLOCKS)
                .map(|i| {
                    let state = world.block(legacy(b, i) as i32 & 0xFFF);
                    let (bx, by, bz) = (i & 15, i >> 8, (i >> 4) & 15);
                    (i64::from(state) << 12) | ((bx as i64) << 8) | ((bz as i64) << 4) | by as i64
                })
                .collect();
            packets.push(out(
                cb::SECTION_BLOCKS_UPDATE,
                &play::SectionBlocksUpdate {
                    section: [x, section as i32, z],
                    changes,
                },
            ));
            let mut light = empty_light();
            let index = section + offset + 1;
            set_bit(&mut light.block_mask, index);
            light.block.push(block_light_at(k).to_vec());
            if sky {
                set_bit(&mut light.sky_mask, index);
                light.sky.push(sky_light_at(k).to_vec());
            }
            packets.push(out(cb::LIGHT_UPDATE, &play::LightUpdate { x, z, light }));
        }
        return Ok(needed);
    }

    let biomes_legacy = &data[needed - 256..needed];
    let plains = world
        .dynamic_id("minecraft:worldgen/biome", "minecraft:plains")
        .unwrap_or(0);
    let biome_of = |b: u8| {
        world
            .dynamic_id(
                "minecraft:worldgen/biome",
                &format!("minecraft:{}", super::tables::biome(b)),
            )
            .unwrap_or(plains)
    };
    // 4x4 biome cells, from the 1.8 column's block in their corner.
    let mut cells = [0i32; 16];
    for (c, cell) in cells.iter_mut().enumerate() {
        let (cx, cz) = (c & 3, c >> 2);
        *cell = biome_of(biomes_legacy[(cz * 4) << 4 | cx * 4]);
    }
    let biome_values: Vec<i32> = (0..64).map(|i| cells[i & 15]).collect();
    let biomes = Paletted::from_values(&biome_values, Strategy::Biomes, world.biome_bits);
    let air = Section {
        non_empty: 0,
        fluids: 0,
        states: Paletted::from_values(&[0], Strategy::Blocks, world.block_bits),
        biomes: biomes.clone(),
    };

    let mut out_sections = Vec::with_capacity(sections);
    let mut heights = [0i32; 256];
    let mut block_entities = Vec::new();
    for i in 0..sections {
        let Some(section) = i.checked_sub(offset).filter(|s| *s < 16 && mask & (1 << s) != 0)
        else {
            out_sections.push(air.clone());
            continue;
        };
        let b = blocks_at(rank(section));
        let mut values = Vec::with_capacity(BLOCKS);
        let (mut non_empty, mut fluids) = (0i16, 0i16);
        for idx in 0..BLOCKS {
            let id = legacy(b, idx) & 0xFFF;
            let state = world.block(id as i32);
            values.push(state);
            if id >> 4 != 0 {
                non_empty += 1;
                let column = idx & 0xFF;
                let y = (section * 16 + (idx >> 8)) as i32;
                heights[column] = heights[column].max(y + 1 - min_y);
                if super::special::is_special(id) {
                    let (bx, bz) = ((idx & 15) as i32, ((idx >> 4) & 15) as i32);
                    s.special
                        .entry((x, z))
                        .or_default()
                        .insert([x * 16 + bx, y, z * 16 + bz], id as u16);
                }
                if let Some(&kind) = world.block_entities.get(id).filter(|k| **k >= 0) {
                    let (bx, bz) = (idx & 15, (idx >> 4) & 15);
                    block_entities.push(BlockEntityInfo {
                        packed_xz: ((bx << 4) | bz) as i8,
                        y: y as i16,
                        kind,
                        tag: Tag::Compound(Compound::new()),
                    });
                }
            }
            if (8..=11).contains(&(id >> 4)) {
                fluids += 1;
            }
        }
        out_sections.push(Section {
            non_empty,
            fluids,
            states: Paletted::from_values(&values, Strategy::Blocks, world.block_bits),
            biomes: biomes.clone(),
        });
    }

    let mut light = empty_light();
    for index in 0..sections + 2 {
        let section = (index as i32) - 1 - offset as i32;
        let sent = (0..16).contains(&section) && mask & (1 << section) != 0;
        if sent {
            let k = rank(section as usize);
            set_bit(&mut light.block_mask, index);
            light.block.push(block_light_at(k).to_vec());
            if sky {
                set_bit(&mut light.sky_mask, index);
                light.sky.push(sky_light_at(k).to_vec());
            }
        } else {
            set_bit(&mut light.empty_block_mask, index);
            if sky {
                if section < 0 {
                    set_bit(&mut light.empty_sky_mask, index);
                } else {
                    set_bit(&mut light.sky_mask, index);
                    light.sky.push(vec![0xFF; LIGHT]);
                }
            }
        }
    }

    let heightmap = pack_heights(&heights, sections * 16);
    let chunk = ChunkData {
        // WORLD_SURFACE, MOTION_BLOCKING and MOTION_BLOCKING_NO_LEAVES: the client's.
        heightmaps: vec![(1, heightmap.clone()), (4, heightmap.clone()), (5, heightmap)],
        buffer: ChunkData::from_sections(&out_sections),
        block_entities,
    };
    packets.push(out(
        cb::LEVEL_CHUNK_WITH_LIGHT,
        &play::LevelChunkWithLight { x, z, chunk, light },
    ));
    Ok(needed)
}

fn empty_light() -> LightData {
    LightData {
        sky_mask: Vec::new(),
        block_mask: Vec::new(),
        empty_sky_mask: Vec::new(),
        empty_block_mask: Vec::new(),
        sky: Vec::new(),
        block: Vec::new(),
    }
}

/// Heightmap.setRawData's layout: `ceil(log2(height + 1))` bits per column, never spanning longs.
fn pack_heights(heights: &[i32; 256], height: usize) -> Vec<i64> {
    let bits = (usize::BITS - height.leading_zeros()) as usize;
    let per = 64 / bits;
    heights
        .chunks(per)
        .map(|word| {
            word.iter()
                .enumerate()
                .fold(0u64, |w, (k, &h)| w | ((h as u64) << (k * bits))) as i64
        })
        .collect()
}

/// Chunk Data (0x21).
pub(super) fn chunk_data(
    world: &World,
    s: &mut ConnState,
    r: &mut Reader,
) -> Result<Vec<(i32, Vec<u8>)>> {
    let x = r.i32()?;
    let z = r.i32()?;
    let ground_up = r.bool()?;
    let mask = r.u16()?;
    let data = r.byte_array(r.remaining())?;
    let sky = s.dimension == 0;
    let mut packets = Vec::new();
    column(
        world,
        s,
        x,
        z,
        mask,
        ground_up,
        sky,
        &data,
        &mut packets,
    )?;
    Ok(packets)
}

/// Map Chunk Bulk (0x26): columns with their data one after another.
pub(super) fn chunk_bulk(
    world: &World,
    s: &mut ConnState,
    r: &mut Reader,
) -> Result<Vec<(i32, Vec<u8>)>> {
    let sky = r.bool()?;
    let n = r.count(1024)?;
    let mut heads = Vec::with_capacity(n);
    for _ in 0..n {
        heads.push((r.i32()?, r.i32()?, r.u16()?));
    }
    let data = r.rest();
    let mut at = 0;
    let mut packets = Vec::new();
    for (x, z, mask) in heads {
        at += column(world, s, x, z, mask, true, sky, &data[at.min(data.len())..], &mut packets)?;
    }
    Ok(packets)
}

/// Multi Block Change (0x22): one section update per section touched.
pub(super) fn multi_block_change(world: &World, r: &mut Reader) -> Result<Vec<(i32, Vec<u8>)>> {
    let cx = r.i32()?;
    let cz = r.i32()?;
    let n = r.count(65536)?;
    let mut by_section: std::collections::BTreeMap<i32, Vec<i64>> = Default::default();
    for _ in 0..n {
        let xz = r.u8()?;
        let y = i32::from(r.u8()?);
        let state = world.block(r.varint()? & 0xFFF);
        let (bx, bz) = (i64::from(xz >> 4), i64::from(xz & 15));
        by_section
            .entry(y >> 4)
            .or_default()
            .push((i64::from(state) << 12) | (bx << 8) | (bz << 4) | i64::from(y & 15));
    }
    Ok(by_section
        .into_iter()
        .map(|(sy, changes)| {
            out(
                cb::SECTION_BLOCKS_UPDATE,
                &play::SectionBlocksUpdate {
                    section: [cx, sy, cz],
                    changes,
                },
            )
        })
        .collect())
}

/// Block Change (0x23).
pub(super) fn block_change(world: &World, s: &mut ConnState, r: &mut Reader) -> Result<Vec<(i32, Vec<u8>)>> {
    let pos = super::legacy_pos(r.i64()?);
    let legacy = r.varint()? & 0xFFF;
    let chunk = s.special.entry((pos[0] >> 4, pos[2] >> 4)).or_default();
    if super::special::is_special(legacy as usize) {
        chunk.insert(pos, legacy as u16);
    } else {
        chunk.remove(&pos);
    }
    let mut packets = vec![out(
        cb::BLOCK_UPDATE,
        &play::BlockUpdate {
            pos,
            state: world.block(legacy),
        },
    )];
    if let Some(&kind) = world.block_entities.get(legacy as usize).filter(|k| **k >= 0) {
        packets.push(out(
            cb::BLOCK_ENTITY_DATA,
            &play::BlockEntityData {
                pos,
                kind,
                tag: Tag::Compound(Compound::new()),
            },
        ));
    }
    Ok(packets)
}
