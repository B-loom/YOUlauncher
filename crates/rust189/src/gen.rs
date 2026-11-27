//! YOUlauncher's terrain generator for new 1.8.9 worlds. It is not Mojang's generator (that one
//! would have to be reproduced exactly); it produces plains, forests, deserts, snowy areas,
//! oceans, ores and trees, deterministically from the seed.

use crate::blocks::{st, State};
use crate::world::{idx, Chunk, HEIGHT};

pub const SEA: i32 = 62;

fn hash(seed: i64, x: i32, y: i32, z: i32) -> u64 {
    let mut h = seed as u64 ^ 0x9e37_79b9_7f4a_7c15;
    for v in [x as i64 as u64, y as i64 as u64, z as i64 as u64] {
        h ^= v.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ (h >> 31)).wrapping_mul(0x94d0_49bb_1331_11eb);
        h ^= h >> 29;
    }
    h
}

fn unit(seed: i64, x: i32, z: i32, salt: i32) -> f64 {
    (hash(seed, x, salt, z) >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
}

fn value_noise(seed: i64, x: f64, z: f64, salt: i32) -> f64 {
    let (x0, z0) = (x.floor(), z.floor());
    let (fx, fz) = (x - x0, z - z0);
    let (sx, sz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let (ix, iz) = (x0 as i32, z0 as i32);
    let a = unit(seed, ix, iz, salt);
    let b = unit(seed, ix + 1, iz, salt);
    let c = unit(seed, ix, iz + 1, salt);
    let d = unit(seed, ix + 1, iz + 1, salt);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sz
}

fn fbm(seed: i64, x: f64, z: f64, scale: f64, octaves: u32, salt: i32) -> f64 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0 / scale, 0.0);
    for o in 0..octaves {
        sum += value_noise(seed, x * freq, z * freq, salt + o as i32 * 31) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Biome {
    Plains,
    Forest,
    Desert,
    Snowy,
    Ocean,
}

impl Biome {
    /// 1.8.9 biome ids, saved in the chunk so Java Edition colours it the same way.
    pub fn id(self) -> u8 {
        match self {
            Biome::Plains => 1,
            Biome::Desert => 2,
            Biome::Forest => 4,
            Biome::Snowy => 12,
            Biome::Ocean => 0,
        }
    }
}

pub struct Column {
    pub height: i32,
    pub biome: Biome,
}

pub fn column(seed: i64, x: i32, z: i32) -> Column {
    let (fx, fz) = (x as f64, z as f64);
    let continent = fbm(seed, fx, fz, 420.0, 4, 1);
    let hills = fbm(seed, fx, fz, 90.0, 4, 2);
    let mountain = fbm(seed, fx, fz, 260.0, 3, 3).max(0.0);
    let mut h = 64.0 + continent * 22.0 + hills * 9.0 + mountain * mountain * 90.0;
    if continent < -0.25 {
        h -= (-0.25 - continent) * 40.0;
    }
    let height = (h.round() as i32).clamp(4, HEIGHT as i32 - 20);
    let temp = fbm(seed, fx, fz, 520.0, 3, 4);
    let wet = fbm(seed, fx, fz, 300.0, 3, 5);
    let biome = if height < SEA - 2 {
        Biome::Ocean
    } else if temp > 0.32 {
        Biome::Desert
    } else if temp < -0.33 || height > 110 {
        Biome::Snowy
    } else if wet > 0.05 {
        Biome::Forest
    } else {
        Biome::Plains
    };
    Column { height, biome }
}

fn set(c: &mut Chunk, x: i32, y: i32, z: i32, s: State) {
    if (0..16).contains(&x) && (0..16).contains(&z) && (0..HEIGHT as i32).contains(&y) {
        c.blocks[idx(x as usize, y as usize, z as usize)] = s;
    }
}

fn get(c: &Chunk, x: i32, y: i32, z: i32) -> State {
    if (0..16).contains(&x) && (0..16).contains(&z) && (0..HEIGHT as i32).contains(&y) {
        c.blocks[idx(x as usize, y as usize, z as usize)]
    } else {
        0
    }
}

pub fn generate(seed: i64, cx: i32, cz: i32) -> Chunk {
    let mut c = Chunk::empty(cx, cz);
    let (bx, bz) = (cx * 16, cz * 16);
    for z in 0..16 {
        for x in 0..16 {
            let (wx, wz) = (bx + x, bz + z);
            let col = column(seed, wx, wz);
            c.biomes[(z * 16 + x) as usize] = col.biome.id();
            let h = col.height;
            for y in 0..=h.max(SEA) {
                let s = if y == 0 || (y < 5 && hash(seed, wx, y, wz) % 5 < (5 - y) as u64) {
                    st(7, 0)
                } else if y > h {
                    if col.biome == Biome::Snowy && y == SEA {
                        st(79, 0)
                    } else {
                        st(9, 0)
                    }
                } else if y > h - 4 {
                    let shore = h <= SEA + 1;
                    match col.biome {
                        Biome::Desert => {
                            if y > h - 3 {
                                st(12, 0)
                            } else {
                                st(24, 0)
                            }
                        }
                        Biome::Ocean => {
                            if hash(seed, wx, 7, wz) % 3 == 0 {
                                st(13, 0)
                            } else {
                                st(12, 0)
                            }
                        }
                        _ if shore => st(12, 0),
                        _ => {
                            if y == h {
                                st(2, 0)
                            } else {
                                st(3, 0)
                            }
                        }
                    }
                } else {
                    ore(seed, wx, y, wz)
                };
                set(&mut c, x, y, z, s);
            }
            if col.biome == Biome::Snowy && h >= SEA && get(&c, x, h, z) == st(2, 0) {
                set(&mut c, x, h + 1, z, st(78, 0));
            }
            // Small plants.
            if matches!(col.biome, Biome::Plains | Biome::Forest) && h > SEA && get(&c, x, h, z) == st(2, 0) {
                let r = hash(seed, wx, 900, wz) % 1000;
                let plant = match r {
                    0..=79 => Some(st(31, 1)),
                    80..=86 => Some(st(37, 0)),
                    87..=93 => Some(st(38, (hash(seed, wx, 901, wz) % 9) as u16)),
                    _ => None,
                };
                if let Some(p) = plant {
                    set(&mut c, x, h + 1, z, p);
                }
            }
            if col.biome == Biome::Desert && h > SEA && hash(seed, wx, 902, wz) % 1000 < 4 {
                let tall = 1 + (hash(seed, wx, 903, wz) % 3) as i32;
                for dy in 1..=tall {
                    set(&mut c, x, h + dy, z, st(81, 0));
                }
            } else if col.biome == Biome::Desert && h > SEA && hash(seed, wx, 904, wz) % 1000 < 6 {
                set(&mut c, x, h + 1, z, st(32, 0));
            }
        }
    }
    // Trees whose trunk is in this chunk or close enough for their leaves to reach it.
    for tz in bz - 3..bz + 19 {
        for tx in bx - 3..bx + 19 {
            let r = hash(seed, tx, 1000, tz) % 1000;
            let col = column(seed, tx, tz);
            let density = match col.biome {
                Biome::Forest => 45,
                Biome::Plains => 3,
                Biome::Snowy => 12,
                _ => 0,
            };
            if r >= density || col.height <= SEA || col.height > 120 {
                continue;
            }
            let base = col.height + 1;
            let (lx, lz) = (tx - bx, tz - bz);
            let hgt = 4 + (hash(seed, tx, 1001, tz) % 3) as i32;
            if col.biome == Biome::Snowy {
                spruce(&mut c, seed, lx, base, lz, hgt + 2, tx, tz);
            } else {
                let birch = hash(seed, tx, 1002, tz) % 5 == 0;
                oak(&mut c, seed, lx, base, lz, hgt, tx, tz, if birch { 2 } else { 0 });
            }
        }
    }
    c.dirty = true;
    c
}

fn ore(seed: i64, x: i32, y: i32, z: i32) -> State {
    let r = hash(seed, x, y, z) % 1000;
    match r {
        0..=7 if y < 128 => st(16, 0),
        8..=12 if y < 64 => st(15, 0),
        13 if y < 32 => st(14, 0),
        14..=16 if y < 16 => st(73, 0),
        17 if y < 16 => st(56, 0),
        18 if y < 30 => st(21, 0),
        19..=24 if y < 60 => st(13, 0),
        _ => st(1, 0),
    }
}

fn leaf(c: &mut Chunk, x: i32, y: i32, z: i32, s: State) {
    if get(c, x, y, z) == 0 || get(c, x, y, z) >> 4 == 31 || get(c, x, y, z) >> 4 == 78 {
        set(c, x, y, z, s);
    }
}

#[allow(clippy::too_many_arguments)]
fn oak(c: &mut Chunk, seed: i64, x: i32, base: i32, z: i32, h: i32, wx: i32, wz: i32, kind: u16) {
    let top = base + h - 1;
    let leaves = st(18, kind);
    for y in top - 3..=top + 1 {
        let r: i32 = if y >= top { 1 } else { 2 };
        for dz in -r..=r {
            for dx in -r..=r {
                let corner = dx.abs() == r && dz.abs() == r;
                if corner && (y == top + 1 || hash(seed, wx + dx, y, wz + dz) % 2 == 0) {
                    continue;
                }
                leaf(c, x + dx, y, z + dz, leaves);
            }
        }
    }
    for y in base..=top {
        set(c, x, y, z, st(17, kind));
    }
    if (0..16).contains(&x) && (0..16).contains(&z) && get(c, x, base - 1, z) == st(2, 0) {
        set(c, x, base - 1, z, st(3, 0));
    }
}

#[allow(clippy::too_many_arguments)]
fn spruce(c: &mut Chunk, _seed: i64, x: i32, base: i32, z: i32, h: i32, _wx: i32, _wz: i32) {
    let top = base + h - 1;
    let leaves = st(18, 1);
    leaf(c, x, top + 1, z, leaves);
    let mut r: i32 = 0;
    for y in (base + 2..=top).rev() {
        for dz in -r..=r {
            for dx in -r..=r {
                if r > 0 && dx.abs() == r && dz.abs() == r {
                    continue;
                }
                leaf(c, x + dx, y, z + dz, leaves);
            }
        }
        r = if r >= 2 { 1 } else { r + 1 };
    }
    for y in base..=top {
        set(c, x, y, z, st(17, 1));
    }
}

/// A spawn point on land near the origin.
pub fn spawn(seed: i64) -> (i32, i32, i32) {
    for r in 0..64 {
        for (x, z) in [(r * 16, 0), (0, r * 16), (-r * 16, 0), (0, -r * 16)] {
            let col = column(seed, x, z);
            if col.height > SEA {
                return (x, col.height + 1, z);
            }
        }
    }
    (0, column(seed, 0, 0).height.max(SEA) + 1, 0)
}
