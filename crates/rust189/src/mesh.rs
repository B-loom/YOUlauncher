//! Chunk meshes: visible faces only, textured from the atlas, shaded per face direction (as
//! Minecraft does) and darker where the sky is hidden (caves, under trees).

use crate::atlas::Atlas;
use crate::blocks::{self, Info, Shape, State};
use crate::world::{World, HEIGHT};

pub const FLOATS: usize = 8;

pub struct Rend {
    pub info: Info,
    pub tiles: [u32; 6],
    pub tint: [f32; 3],
}

/// Render info of all 4096 states, built once.
pub struct Table {
    pub r: Vec<Rend>,
}

impl Table {
    pub fn new(infos: &[Info], atlas: &Atlas) -> Table {
        Table {
            r: infos
                .iter()
                .map(|i| Rend { info: *i, tiles: i.tex.map(|t| atlas.tile(t)), tint: blocks::tint_rgb(i.tint) })
                .collect(),
        }
    }
    #[inline]
    pub fn get(&self, s: State) -> &Rend {
        &self.r[(s as usize).min(self.r.len() - 1)]
    }
}

pub struct ChunkMesh {
    pub solid: Vec<f32>,
    pub translucent: Vec<f32>,
}

const SHADE: [f32; 6] = [0.5, 1.0, 0.8, 0.8, 0.6, 0.6];
const DIRS: [(i32, i32, i32); 6] = [(0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0)];
/// Corners (bottom-left, bottom-right, top-right, top-left seen from outside) of each face.
const FACES: [[[f32; 3]; 4]; 6] = [
    [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
    [[0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
    [[1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]],
    [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]],
    [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]],
    [[1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]],
];

fn quad(out: &mut Vec<f32>, p: [[f32; 3]; 4], uv: [f32; 4], vtop: f32, vbot: f32, c: [f32; 3]) {
    let [u0, v0, u1, v1] = uv;
    let h = v1 - v0;
    let (vt, vb) = (v0 + h * vtop, v0 + h * vbot);
    let tex = [[u0, vb], [u1, vb], [u1, vt], [u0, vt]];
    for i in [0, 1, 2, 0, 2, 3] {
        out.extend_from_slice(&[p[i][0], p[i][1], p[i][2], tex[i][0], tex[i][1], c[0], c[1], c[2]]);
    }
}

fn is_liquid(i: &Info) -> bool {
    i.shape == Shape::Liquid
}

pub fn build(world: &World, table: &Table, cx: i32, cz: i32) -> ChunkMesh {
    let mut m = ChunkMesh { solid: Vec::new(), translucent: Vec::new() };
    let (bx, bz) = (cx * 16, cz * 16);
    // Highest sky-blocking block per column, chunk plus a one-block border.
    let mut top = [0i32; 18 * 18];
    for z in -1..17 {
        for x in -1..17 {
            let mut t = 0;
            for y in (0..HEIGHT as i32).rev() {
                let i = &table.get(world.get(bx + x, y, bz + z)).info;
                if i.opaque {
                    t = y + 1;
                    break;
                }
            }
            top[((z + 1) * 18 + x + 1) as usize] = t;
        }
    }
    let sky = |x: i32, y: i32, z: i32| -> f32 {
        let (lx, lz) = (x - bx + 1, z - bz + 1);
        if !(0..18).contains(&lx) || !(0..18).contains(&lz) {
            return 1.0;
        }
        if y >= top[(lz * 18 + lx) as usize] {
            1.0
        } else {
            0.55
        }
    };
    let chunk = match world.chunks.get(&(cx, cz)) {
        Some(c) => c,
        None => return m,
    };
    for y in 0..HEIGHT as i32 {
        for z in 0..16 {
            for x in 0..16 {
                let s = chunk.blocks[crate::world::idx(x as usize, y as usize, z as usize)];
                if s == 0 {
                    continue;
                }
                let r = table.get(s);
                let info = &r.info;
                let (wx, wz) = (bx + x, bz + z);
                let out = if info.translucent { &mut m.translucent } else { &mut m.solid };
                let (fx, fy, fz) = (wx as f32, y as f32, wz as f32);
                match info.shape {
                    Shape::Air => {}
                    Shape::Cross => {
                        let uv = Atlas::uv(r.tiles[2]);
                        let l = sky(wx, y, wz);
                        let c = [r.tint[0] * l, r.tint[1] * l, r.tint[2] * l];
                        let (a, b) = (0.15f32, 0.85f32);
                        let q1 = [[fx + a, fy, fz + a], [fx + b, fy, fz + b], [fx + b, fy + 1.0, fz + b], [fx + a, fy + 1.0, fz + a]];
                        let q2 = [[fx + a, fy, fz + b], [fx + b, fy, fz + a], [fx + b, fy + 1.0, fz + a], [fx + a, fy + 1.0, fz + b]];
                        for q in [q1, q2] {
                            quad(out, q, uv, 0.0, 1.0, c);
                            quad(out, [q[1], q[0], q[3], q[2]], [uv[2], uv[1], uv[0], uv[3]], 0.0, 1.0, c);
                        }
                    }
                    Shape::Cube | Shape::Box(..) | Shape::Liquid => {
                        let (y0, y1) = match info.shape {
                            Shape::Box(a, b) => (a, b),
                            Shape::Liquid => {
                                let above = table.get(world.get(wx, y + 1, wz));
                                (0.0, if above.info.shape == Shape::Liquid && above.info.name == info.name { 1.0 } else { 0.875 })
                            }
                            _ => (0.0, 1.0),
                        };
                        for f in 0..6 {
                            let (dx, dy, dz) = DIRS[f];
                            let (nx, ny, nz) = (wx + dx, y + dy, wz + dz);
                            let ns = world.get(nx, ny, nz);
                            let n = &table.get(ns).info;
                            let flush = match f {
                                0 => y0 == 0.0,
                                1 => y1 == 1.0,
                                _ => true,
                            };
                            if flush && n.opaque && ny >= 0 {
                                continue;
                            }
                            if flush && ns == s && (info.translucent || info.id_glass()) {
                                continue;
                            }
                            if is_liquid(info) && is_liquid(n) && n.name == info.name {
                                continue;
                            }
                            if is_liquid(info) && f == 0 && n.solid {
                                continue;
                            }
                            let light = if flush { sky(nx, ny, nz) } else { sky(wx, y, wz) } * SHADE[f];
                            let tint = if info.tint_mask & (1 << f) != 0 { r.tint } else { [1.0; 3] };
                            let c = [tint[0] * light, tint[1] * light, tint[2] * light];
                            let mut p = FACES[f];
                            for v in &mut p {
                                v[1] = if v[1] == 0.0 { y0 } else { y1 };
                                if f == 0 {
                                    v[1] = y0;
                                } else if f == 1 {
                                    v[1] = y1;
                                }
                                v[0] += fx;
                                v[1] += fy;
                                v[2] += fz;
                            }
                            let (vt, vb) = if f < 2 { (0.0, 1.0) } else { (1.0 - y1, 1.0 - y0) };
                            quad(out, p, Atlas::uv(r.tiles[f]), vt, vb, c);
                        }
                    }
                }
            }
        }
    }
    m
}

impl Info {
    /// Glass-like blocks hide the faces between two identical neighbours.
    pub fn id_glass(&self) -> bool {
        self.cutout && self.shape == Shape::Cube && !self.name.starts_with("Feuilles")
    }
}
