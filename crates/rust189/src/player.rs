//! The player: movement at 20 ticks per second with Minecraft 1.8.9's constants (walk
//! 4.3 m/s, sprint 5.6 m/s, jump 1.25 blocks, creative flight), collisions, block targeting.

use crate::blocks::Shape;
use crate::mesh::Table;
use crate::world::World;

pub const WIDTH: f64 = 0.6;
pub const TALL: f64 = 1.8;
pub const EYE: f64 = 1.62;
pub const REACH: f64 = 5.0;

#[derive(Default, Clone, Copy)]
pub struct Input {
    pub forward: f32,
    pub strafe: f32,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
}

pub struct Player {
    pub pos: [f64; 3],
    pub prev: [f64; 3],
    pub vel: [f64; 3],
    /// Degrees, Minecraft convention: yaw 0 = south (+z), 90 = west; pitch > 0 looks down.
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub flying: bool,
    pub in_water: bool,
    pub sprinting: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Aabb {
    fn intersects(&self, o: &Aabb) -> bool {
        (0..3).all(|i| self.min[i] < o.max[i] && self.max[i] > o.min[i])
    }
}

fn block_box(table: &Table, world: &World, x: i32, y: i32, z: i32) -> Option<Aabb> {
    let info = &table.get(world.get(x, y, z)).info;
    if !info.solid {
        return None;
    }
    let (y0, y1) = match info.shape {
        Shape::Box(a, b) => (a as f64, b as f64),
        _ => (0.0, 1.0),
    };
    Some(Aabb { min: [x as f64, y as f64 + y0, z as f64], max: [x as f64 + 1.0, y as f64 + y1, z as f64 + 1.0] })
}

impl Player {
    pub fn new(pos: [f64; 3], yaw: f32, pitch: f32, flying: bool) -> Player {
        Player { pos, prev: pos, vel: [0.0; 3], yaw, pitch, on_ground: false, flying, in_water: false, sprinting: false }
    }

    pub fn aabb_at(p: [f64; 3]) -> Aabb {
        let h = WIDTH / 2.0;
        Aabb { min: [p[0] - h, p[1], p[2] - h], max: [p[0] + h, p[1] + TALL, p[2] + h] }
    }

    pub fn aabb(&self) -> Aabb {
        Player::aabb_at(self.pos)
    }

    pub fn eye(&self, t: f64) -> [f64; 3] {
        let p = self.interp(t);
        [p[0], p[1] + EYE, p[2]]
    }

    pub fn interp(&self, t: f64) -> [f64; 3] {
        [0, 1, 2].map(|i| self.prev[i] + (self.pos[i] - self.prev[i]) * t)
    }

    pub fn look(&self) -> [f64; 3] {
        let (y, p) = ((self.yaw as f64).to_radians(), (self.pitch as f64).to_radians());
        [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()]
    }

    fn colliders(&self, table: &Table, world: &World, area: &Aabb) -> Vec<Aabb> {
        let mut v = Vec::new();
        for x in area.min[0].floor() as i32..=area.max[0].floor() as i32 {
            for y in (area.min[1].floor() as i32 - 1)..=area.max[1].floor() as i32 {
                for z in area.min[2].floor() as i32..=area.max[2].floor() as i32 {
                    if !world.is_loaded(x, z) {
                        // Unloaded chunks are walls, so nobody falls out of the world.
                        v.push(Aabb { min: [x as f64, y as f64, z as f64], max: [x as f64 + 1.0, y as f64 + 1.0, z as f64 + 1.0] });
                    } else if let Some(b) = block_box(table, world, x, y, z) {
                        v.push(b);
                    }
                }
            }
        }
        v
    }

    /// Moves with collisions, axis by axis (y, x, z), with a 0.6 step-up like Minecraft.
    fn move_by(&mut self, table: &Table, world: &World, d: [f64; 3]) {
        let start = self.aabb();
        let area = Aabb {
            min: [0, 1, 2].map(|i| start.min[i] + d[i].min(0.0) - 1.0),
            max: [0, 1, 2].map(|i| start.max[i] + d[i].max(0.0) + 1.0),
        };
        let boxes = self.colliders(table, world, &area);
        let clip = |b: Aabb, axis: usize, mut dist: f64| -> f64 {
            for o in &boxes {
                let others = (0..3).filter(|&i| i != axis).all(|i| b.max[i] > o.min[i] && b.min[i] < o.max[i]);
                if !others {
                    continue;
                }
                if dist > 0.0 && b.max[axis] <= o.min[axis] {
                    dist = dist.min(o.min[axis] - b.max[axis]);
                } else if dist < 0.0 && b.min[axis] >= o.max[axis] {
                    dist = dist.max(o.max[axis] - b.min[axis]);
                }
            }
            dist
        };
        let shift = |b: Aabb, axis: usize, v: f64| -> Aabb {
            let mut b = b;
            b.min[axis] += v;
            b.max[axis] += v;
            b
        };
        let attempt = |b: Aabb, d: [f64; 3]| -> (Aabb, [f64; 3]) {
            let dy = clip(b, 1, d[1]);
            let b = shift(b, 1, dy);
            let dx = clip(b, 0, d[0]);
            let b = shift(b, 0, dx);
            let dz = clip(b, 2, d[2]);
            (shift(b, 2, dz), [dx, dy, dz])
        };
        let (mut b, mut got) = attempt(start, d);
        let blocked_h = got[0] != d[0] || got[2] != d[2];
        if blocked_h && (self.on_ground || got[1] != d[1] && d[1] < 0.0) && !self.flying {
            // Step up (slabs, one block of snow…).
            let up = clip(start, 1, 0.6);
            let (b2, g2) = attempt(shift(start, 1, up), [d[0], 0.0, d[2]]);
            let down = clip(b2, 1, -up);
            let b2 = shift(b2, 1, down);
            if g2[0] * g2[0] + g2[2] * g2[2] > got[0] * got[0] + got[2] * got[2] + 1e-9 {
                b = b2;
                got = [g2[0], up + down, g2[2]];
            }
        }
        self.on_ground = d[1] < 0.0 && got[1] != d[1];
        if got[0] != d[0] {
            self.vel[0] = 0.0;
        }
        if got[1] != d[1] {
            self.vel[1] = 0.0;
        }
        if got[2] != d[2] {
            self.vel[2] = 0.0;
        }
        self.pos = [(b.min[0] + b.max[0]) / 2.0, b.min[1], (b.min[2] + b.max[2]) / 2.0];
    }

    pub fn tick(&mut self, table: &Table, world: &World, input: Input) {
        self.prev = self.pos;
        let feet = world.get(self.pos[0].floor() as i32, (self.pos[1] + 0.4).floor() as i32, self.pos[2].floor() as i32);
        self.in_water = matches!(feet >> 4, 8 | 9);
        self.sprinting = input.sprint && input.forward > 0.0 && !input.sneak;
        let (mut fwd, mut strafe) = (input.forward * 0.98, input.strafe * 0.98);
        if input.sneak && !self.flying {
            fwd *= 0.3;
            strafe *= 0.3;
        }
        let accel = if self.flying {
            if self.sprinting {
                0.1
            } else {
                0.05
            }
        } else if self.in_water {
            0.02
        } else if self.on_ground {
            if self.sprinting {
                0.13
            } else {
                0.1
            }
        } else if self.sprinting {
            0.026
        } else {
            0.02
        };
        let len = ((fwd * fwd + strafe * strafe) as f64).sqrt();
        if len > 0.01 {
            let k = accel / len.max(1.0);
            let (s, c) = ((self.yaw as f64).to_radians().sin(), (self.yaw as f64).to_radians().cos());
            let (f, st) = (fwd as f64 * k, strafe as f64 * k);
            self.vel[0] += st * c - f * s;
            self.vel[2] += f * c + st * s;
        }
        if self.flying {
            if input.jump {
                self.vel[1] += 0.15;
            }
            if input.sneak {
                self.vel[1] -= 0.15;
            }
        } else if input.jump {
            if self.in_water {
                self.vel[1] += 0.04;
            } else if self.on_ground {
                self.vel[1] = 0.42;
                if self.sprinting {
                    let y = (self.yaw as f64).to_radians();
                    self.vel[0] -= y.sin() * 0.2;
                    self.vel[2] += y.cos() * 0.2;
                }
            }
        }
        let v = self.vel;
        self.move_by(table, world, v);
        if self.flying {
            self.vel[0] *= 0.91;
            self.vel[2] *= 0.91;
            self.vel[1] *= 0.6;
            if self.on_ground {
                self.flying = false;
            }
        } else if self.in_water {
            self.vel = [self.vel[0] * 0.8, self.vel[1] * 0.8 - 0.02, self.vel[2] * 0.8];
        } else {
            let f = if self.on_ground { 0.546 } else { 0.91 };
            self.vel[0] *= f;
            self.vel[2] *= f;
            self.vel[1] = (self.vel[1] - 0.08) * 0.98;
        }
        if self.pos[1] < -64.0 {
            self.pos[1] = 300.0;
            self.vel = [0.0; 3];
        }
    }
}

pub struct Hit {
    pub block: [i32; 3],
    pub normal: [i32; 3],
}

/// Walks the voxel grid along the view ray (Amanatides–Woo).
pub fn raycast(table: &Table, world: &World, eye: [f64; 3], dir: [f64; 3]) -> Option<Hit> {
    let mut b = [eye[0].floor() as i32, eye[1].floor() as i32, eye[2].floor() as i32];
    let step = dir.map(|d| if d > 0.0 { 1 } else { -1 });
    let mut t_max = [0.0f64; 3];
    let mut t_delta = [0.0f64; 3];
    for i in 0..3 {
        if dir[i].abs() < 1e-12 {
            t_max[i] = f64::INFINITY;
            t_delta[i] = f64::INFINITY;
        } else {
            let next = if dir[i] > 0.0 { b[i] as f64 + 1.0 } else { b[i] as f64 };
            t_max[i] = (next - eye[i]) / dir[i];
            t_delta[i] = 1.0 / dir[i].abs();
        }
    }
    let mut normal = [0; 3];
    loop {
        let s = world.get(b[0], b[1], b[2]);
        let info = &table.get(s).info;
        if s != 0 && info.shape != Shape::Liquid {
            return Some(Hit { block: b, normal });
        }
        let i = if t_max[0] < t_max[1] && t_max[0] < t_max[2] {
            0
        } else if t_max[1] < t_max[2] {
            1
        } else {
            2
        };
        if t_max[i] > REACH {
            return None;
        }
        b[i] += step[i];
        t_max[i] += t_delta[i];
        normal = [0; 3];
        normal[i] = -step[i];
    }
}

pub fn blocks_player(p: &Player, b: [i32; 3]) -> bool {
    let bb = Aabb { min: [b[0] as f64, b[1] as f64, b[2] as f64], max: [b[0] as f64 + 1.0, b[1] as f64 + 1.0, b[2] as f64 + 1.0] };
    p.aabb().intersects(&bb)
}

impl Player {
    /// Inside a solid block (used once at spawn).
    pub fn stuck(&self, table: &Table, world: &World) -> bool {
        let b = self.aabb();
        for x in b.min[0].floor() as i32..=b.max[0].floor() as i32 {
            for y in b.min[1].floor() as i32..=b.max[1].floor() as i32 {
                for z in b.min[2].floor() as i32..=b.max[2].floor() as i32 {
                    if block_box(table, world, x, y, z).is_some_and(|o| o.intersects(&b)) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::{self, st};

    #[test]
    fn walks_like_minecraft_on_flat_ground() {
        let saves = std::env::temp_dir().join(format!("yl189-walk-{}", std::process::id()));
        let mut w = World::create(&saves, "Plat", 1).unwrap();
        for cx in -1..=1 {
            for cz in -1..=2 {
                w.load_chunk(cx, cz).unwrap();
            }
        }
        for x in -16..32 {
            for z in -16..48 {
                for y in 0..256 {
                    w.set(x, y, z, if y <= 64 { st(1, 0) } else { 0 });
                }
            }
        }
        let infos: Vec<blocks::Info> = (0..4096u16).map(blocks::info).collect();
        let atlas = crate::atlas::Atlas::empty();
        let table = Table::new(&infos, &atlas);
        let mut p = Player::new([0.5, 65.0, 0.5], 0.0, 0.0, false);
        for _ in 0..5 {
            p.tick(&table, &w, Input::default());
        }
        assert!(p.on_ground, "au sol");
        let start = p.pos;
        for _ in 0..40 {
            p.tick(&table, &w, Input { forward: 1.0, ..Default::default() });
        }
        let d = p.pos[2] - start[2];
        assert!((8.0..9.2).contains(&d), "distance {d}");
        let _ = std::fs::remove_dir_all(saves);
    }
}
