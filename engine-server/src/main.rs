//! YOUlauncher's Minecraft 1.19.2 solo world: a server written in Rust on Valence 0.1.0 (MIT), which
//! the Rust 1.19.2 client joins on this computer. It generates its own terrain (YOUlauncher's, from
//! Valence's terrain example, not Mojang's generator), lets the player build and break in
//! creative mode, keeps the chat and saves every block change in the world folder.
//!
//!     youlauncher-world --port 25599 --world <dir>
//!
//! Prints `YOULAUNCHER-WORLD READY <port>` once it accepts players.
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use log::LevelFilter;
use noise::{NoiseFn, Seedable, SuperSimplex};
use valence::async_trait;
use valence::block::{BlockPos, BlockState, PropName, PropValue};
use valence::chunk::ChunkPos;
use valence::client::event::DiggingStatus;
use valence::client::{Client, ClientEvent, GameMode, Hand};
use valence::config::{Config, ServerListPing};
use valence::dimension::DimensionId;
use valence::entity::types::Pose;
use valence::entity::{Entity, EntityEvent, EntityId, EntityKind, TrackedData};
use valence::player_list::PlayerListId;
use valence::protocol::packets::c2s::play::BlockFace;
use valence::protocol::packets::s2c::play::ScreenHandlerSlotUpdate;
use valence::protocol::VarInt;
use valence::server::{Server, SharedServer, ShutdownResult};
use valence::text::{Color, TextFormat};
use valence::util::chunks_in_view_distance;
use vek::Lerp;

/// The hotbar: each slot's 1.19.2 item id and the block it places.
const PALETTE: [(i32, BlockState); 9] = [
    (287, BlockState::GLOWSTONE),
    (15, BlockState::DIRT),
    (1, BlockState::STONE),
    (22, BlockState::COBBLESTONE),
    (23, BlockState::OAK_PLANKS),
    (104, BlockState::OAK_LOG),
    (153, BlockState::GLASS),
    (40, BlockState::SAND),
    (244, BlockState::BRICKS),
];

const MAX_PLAYERS: usize = 8;
/// Sea level, as vanilla's.
const WATER_HEIGHT: i64 = 62;

pub fn main() -> ShutdownResult {
    env_logger::Builder::new()
        .filter_module("valence", LevelFilter::Warn)
        .parse_default_env()
        .init();

    let mut port = 25599u16;
    let mut world = PathBuf::from("world-1.19.2");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => port = args.next().and_then(|p| p.parse().ok()).unwrap_or(port),
            "--world" => world = args.next().map(PathBuf::from).unwrap_or(world),
            _ => {}
        }
    }
    fs::create_dir_all(&world)?;
    let seed_file = world.join("seed.txt");
    let seed: u32 = fs::read_to_string(&seed_file)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or_else(|| {
            let seed: u32 = rand::random();
            let _ = fs::write(&seed_file, seed.to_string());
            seed
        });
    let changes = load_changes(&world);
    println!("YOULAUNCHER-WORLD READY {port}");
    let _ = std::io::stdout().flush();

    valence::start_server(
        Game {
            port,
            idle: AtomicUsize::new(0),
            had_players: std::sync::atomic::AtomicBool::new(false),
            changes_file: world.join("blocks.txt"),
            changes: Mutex::new(changes),
            player_count: AtomicUsize::new(0),
            density_noise: SuperSimplex::new().set_seed(seed),
            hilly_noise: SuperSimplex::new().set_seed(seed.wrapping_add(1)),
            stone_noise: SuperSimplex::new().set_seed(seed.wrapping_add(2)),
            gravel_noise: SuperSimplex::new().set_seed(seed.wrapping_add(3)),
            grass_noise: SuperSimplex::new().set_seed(seed.wrapping_add(4)),
        },
        None,
    )
}

/// The blocks the players changed, by chunk: `x y z state` lines, the last one for a position wins.
fn load_changes(world: &std::path::Path) -> HashMap<(i32, i32), HashMap<(i32, i32, i32), u16>> {
    let mut out: HashMap<(i32, i32), HashMap<(i32, i32, i32), u16>> = HashMap::new();
    let Ok(text) = fs::read_to_string(world.join("blocks.txt")) else {
        return out;
    };
    for line in text.lines() {
        let v: Vec<i64> = line.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        if let [x, y, z, state] = v[..] {
            let (x, y, z) = (x as i32, y as i32, z as i32);
            out.entry((x.div_euclid(16), z.div_euclid(16)))
                .or_default()
                .insert((x, y, z), state as u16);
        }
    }
    out
}

struct Game {
    port: u16,
    /// Ticks without a player since the last one left: the world stops after a minute alone, so a game
    /// that closed without stopping it leaves nothing behind.
    idle: AtomicUsize,
    had_players: std::sync::atomic::AtomicBool,
    changes_file: PathBuf,
    changes: Mutex<HashMap<(i32, i32), HashMap<(i32, i32, i32), u16>>>,
    player_count: AtomicUsize,
    density_noise: SuperSimplex,
    hilly_noise: SuperSimplex,
    stone_noise: SuperSimplex,
    gravel_noise: SuperSimplex,
    grass_noise: SuperSimplex,
}

impl Game {
    fn remember(&self, pos: BlockPos, state: BlockState) {
        self.changes
            .lock()
            .unwrap()
            .entry((pos.x.div_euclid(16), pos.z.div_euclid(16)))
            .or_default()
            .insert((pos.x, pos.y, pos.z), state.to_raw());
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.changes_file) {
            let _ = writeln!(f, "{} {} {} {}", pos.x, pos.y, pos.z, state.to_raw());
        }
    }

    /// The highest solid block of a column, for the spawn.
    fn surface(&self, x: i64, z: i64) -> i64 {
        (0..256).rev().find(|&y| has_terrain_at(self, x, y, z)).unwrap_or(WATER_HEIGHT)
    }
}

/// Per player: their entity and the hotbar slot they hold.
pub struct Player {
    entity: EntityId,
    slot: u8,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            entity: EntityId::NULL,
            slot: 0,
        }
    }
}

#[async_trait]
impl Config for Game {
    type ServerState = Option<PlayerListId>;
    type ClientState = Player;
    type EntityState = ();
    type WorldState = ();
    /// If the chunk should stay loaded at the end of the tick.
    type ChunkState = bool;
    type PlayerListState = ();

    fn max_connections(&self) -> usize {
        MAX_PLAYERS + 16
    }

    fn address(&self) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], self.port))
    }

    fn online_mode(&self) -> bool {
        // A local world: the game on this computer joins it with its own profile.
        false
    }

    async fn server_list_ping(
        &self,
        _server: &SharedServer<Self>,
        _remote_addr: SocketAddr,
        _protocol_version: i32,
    ) -> ServerListPing {
        ServerListPing::Respond {
            online_players: self.player_count.load(Ordering::SeqCst) as i32,
            max_players: MAX_PLAYERS as i32,
            description: "Monde solo YOUlauncher".color(Color::GREEN),
            favicon_png: None,
        }
    }

    fn init(&self, server: &mut Server<Self>) {
        server.worlds.insert(DimensionId::default(), ());
        server.state = Some(server.player_lists.insert(()).0);
    }

    fn update(&self, server: &mut Server<Self>) {
        if server.clients.iter().next().is_some() {
            self.had_players.store(true, Ordering::Relaxed);
            self.idle.store(0, Ordering::Relaxed);
        } else if self.had_players.load(Ordering::Relaxed)
            && self.idle.fetch_add(1, Ordering::Relaxed) > 20 * 60
        {
            std::process::exit(0);
        }
        let (world_id, world) = server.worlds.iter_mut().next().unwrap();
        let mut chat = Vec::new();
        let mut changes: Vec<(BlockPos, BlockState)> = Vec::new();

        server.clients.retain(|_, client| {
            if client.created_this_tick() {
                if self
                    .player_count
                    .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |count| {
                        (count < MAX_PLAYERS).then_some(count + 1)
                    })
                    .is_err()
                {
                    client.disconnect("Le monde est plein".color(Color::RED));
                    return false;
                }

                match server
                    .entities
                    .insert_with_uuid(EntityKind::Player, client.uuid(), ())
                {
                    Some((id, _)) => client.state.entity = id,
                    None => {
                        client.disconnect("UUID deja utilise");
                        return false;
                    }
                }

                client.spawn(world_id);
                client.set_game_mode(GameMode::Creative);
                let y = self.surface(0, 0) + 2;
                client.teleport([0.5, y as f64, 0.5], 0.0, 0.0);
                client.set_spawn_position(BlockPos::new(0, y as i32, 0), 0.0);
                client.set_player_list(server.state.clone());
                if let Some(id) = &server.state {
                    server.player_lists.get_mut(id).insert(
                        client.uuid(),
                        client.username(),
                        client.textures().cloned(),
                        client.game_mode(),
                        0,
                        None,
                    );
                }
                for (i, (item, _)) in PALETTE.iter().enumerate() {
                    client.send_packet(ScreenHandlerSlotUpdate {
                        window_id: 0,
                        state_id: VarInt(0),
                        slot: 36 + i as i16,
                        present: true,
                        item_id: VarInt(*item),
                        count: 64,
                        nbt_end: 0,
                    });
                }
                chat.push(format!("{} a rejoint le monde", client.username()));
                client.send_message("Monde solo YOUlauncher : tout en Rust, sans Java.".italic());
            }

            if client.is_disconnected() {
                self.player_count.fetch_sub(1, Ordering::SeqCst);
                if let Some(id) = &server.state {
                    server.player_lists.get_mut(id).remove(client.uuid());
                }
                server.entities.remove(client.state.entity);
                chat.push(format!("{} a quitte le monde", client.username()));
                return false;
            }

            if let Some(entity) = server.entities.get_mut(client.state.entity) {
                while let Some(event) = client_event_boilerplate(client, entity) {
                    match event {
                        ClientEvent::ChatMessage { message, .. } => {
                            chat.push(format!("<{}> {}", client.username(), message));
                        }
                        ClientEvent::SelectedSlot(slot) => client.state.slot = slot.min(8),
                        ClientEvent::Digging {
                            status: DiggingStatus::Start | DiggingStatus::Finish,
                            position,
                            ..
                        } => changes.push((position, BlockState::AIR)),
                        ClientEvent::InteractWithBlock {
                            hand: Hand::Main,
                            position,
                            face,
                            ..
                        } => {
                            let target = beside(position, face);
                            let block = PALETTE[client.state.slot as usize].1;
                            changes.push((target, block));
                        }
                        _ => {}
                    }
                }
            }

            let dist = client.view_distance();
            let p = client.position();
            for pos in chunks_in_view_distance(ChunkPos::at(p.x, p.z), dist) {
                if let Some(chunk) = world.chunks.get_mut(pos) {
                    chunk.state = true;
                } else {
                    world.chunks.insert(pos, true);
                }
            }
            true
        });

        for line in chat {
            for (_, client) in server.clients.iter_mut() {
                client.send_message(line.clone());
            }
        }

        // Chunks outside every player's view go.
        world.chunks.retain(|_, chunk| {
            if chunk.state {
                chunk.state = false;
                true
            } else {
                false
            }
        });

        // New chunks: the terrain, then the blocks the players changed in them.
        let min_y = -64i64;
        let saved = self.changes.lock().unwrap();
        for (pos, chunk) in world.chunks.iter_mut() {
            if !chunk.created_this_tick() {
                continue;
            }
            for z in 0..16 {
                for x in 0..16 {
                    let block_x = x as i64 + pos.x as i64 * 16;
                    let block_z = z as i64 + pos.z as i64 * 16;
                    let mut in_terrain = false;
                    let mut depth = 0;
                    for y in (0..chunk.height()).rev() {
                        let b = if y == 0 {
                            BlockState::BEDROCK
                        } else {
                            terrain_column(
                                self,
                                block_x,
                                y as i64 + min_y,
                                block_z,
                                &mut in_terrain,
                                &mut depth,
                            )
                        };
                        chunk.set_block_state(x, y, z, b);
                    }
                    for y in (1..chunk.height() - 1).rev() {
                        if chunk.get_block_state(x, y, z).is_air()
                            && chunk.get_block_state(x, y - 1, z) == BlockState::GRASS_BLOCK
                        {
                            let density = fbm(
                                &self.grass_noise,
                                [block_x, y as i64, block_z].map(|a| a as f64 / 5.0),
                                4,
                                2.0,
                                0.7,
                            );
                            if density > 0.55 {
                                if density > 0.7 && chunk.get_block_state(x, y + 1, z).is_air() {
                                    let upper = BlockState::TALL_GRASS
                                        .set(PropName::Half, PropValue::Upper);
                                    let lower = BlockState::TALL_GRASS
                                        .set(PropName::Half, PropValue::Lower);
                                    chunk.set_block_state(x, y + 1, z, upper);
                                    chunk.set_block_state(x, y, z, lower);
                                } else {
                                    chunk.set_block_state(x, y, z, BlockState::GRASS);
                                }
                            }
                        }
                    }
                }
            }
            if let Some(blocks) = saved.get(&(pos.x, pos.z)) {
                for (&(bx, by, bz), &raw) in blocks {
                    let y = by as i64 - min_y;
                    if (0..chunk.height() as i64).contains(&y) {
                        if let Some(state) = BlockState::from_raw(raw) {
                            chunk.set_block_state(
                                bx.rem_euclid(16) as usize,
                                y as usize,
                                bz.rem_euclid(16) as usize,
                                state,
                            );
                        }
                    }
                }
            }
        }
        drop(saved);

        for (pos, state) in changes {
            // Bedrock stays, and a block is only placed in air or a liquid.
            let current = world.chunks.get_block_state(pos);
            let allowed = match current {
                Some(c) if c == BlockState::BEDROCK => false,
                Some(c) if state != BlockState::AIR => {
                    c.is_air() || c == BlockState::WATER || c == BlockState::GRASS
                }
                Some(_) => true,
                None => false,
            };
            if allowed && world.chunks.set_block_state(pos, state) {
                self.remember(pos, state);
            }
        }
    }
}

fn beside(pos: BlockPos, face: BlockFace) -> BlockPos {
    let (dx, dy, dz) = match face {
        BlockFace::Bottom => (0, -1, 0),
        BlockFace::Top => (0, 1, 0),
        BlockFace::North => (0, 0, -1),
        BlockFace::South => (0, 0, 1),
        BlockFace::West => (-1, 0, 0),
        BlockFace::East => (1, 0, 0),
    };
    BlockPos::new(pos.x + dx, pos.y + dy, pos.z + dz)
}

// The terrain of Valence's terrain example (MIT), with its sea at vanilla's level.

fn terrain_column(
    g: &Game,
    x: i64,
    y: i64,
    z: i64,
    in_terrain: &mut bool,
    depth: &mut u32,
) -> BlockState {
    if has_terrain_at(g, x, y, z) {
        let gravel_height = WATER_HEIGHT
            - 1
            - (fbm(&g.gravel_noise, [x, y, z].map(|a| a as f64 / 10.0), 3, 2.0, 0.5) * 6.0)
                .floor() as i64;
        if *in_terrain {
            if *depth > 0 {
                *depth -= 1;
                if y < gravel_height {
                    BlockState::GRAVEL
                } else {
                    BlockState::DIRT
                }
            } else {
                BlockState::STONE
            }
        } else {
            *in_terrain = true;
            let n = noise01(&g.stone_noise, [x, y, z].map(|a| a as f64 / 15.0));
            *depth = (n * 5.0).round() as u32;
            if y < gravel_height {
                BlockState::GRAVEL
            } else if y < WATER_HEIGHT - 1 {
                BlockState::DIRT
            } else {
                BlockState::GRASS_BLOCK
            }
        }
    } else {
        *in_terrain = false;
        *depth = 0;
        if y < WATER_HEIGHT {
            BlockState::WATER
        } else {
            BlockState::AIR
        }
    }
}

/// Whether a block is solid ground: the example's density, its heights raised to vanilla's sea.
fn has_terrain_at(g: &Game, x: i64, y: i64, z: i64) -> bool {
    let y = y - (WATER_HEIGHT - 55);
    let hilly = Lerp::lerp_unclamped(
        0.1,
        1.0,
        noise01(&g.hilly_noise, [x, y, z].map(|a| a as f64 / 400.0)).powi(2),
    );
    let lower = 15.0 + 100.0 * hilly;
    let upper = lower + 100.0 * hilly;
    if y as f64 <= lower {
        return true;
    } else if y as f64 >= upper {
        return false;
    }
    let density = 1.0 - lerpstep(lower, upper, y as f64);
    let n = fbm(&g.density_noise, [x, y, z].map(|a| a as f64 / 100.0), 4, 2.0, 0.5);
    n < density
}

fn lerpstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    if x <= edge0 {
        0.0
    } else if x >= edge1 {
        1.0
    } else {
        (x - edge0) / (edge1 - edge0)
    }
}

fn fbm(noise: &SuperSimplex, p: [f64; 3], octaves: u32, lacunarity: f64, persistence: f64) -> f64 {
    let mut freq = 1.0;
    let mut amp = 1.0;
    let mut amp_sum = 0.0;
    let mut sum = 0.0;
    for _ in 0..octaves {
        let n = noise01(noise, p.map(|a| a * freq));
        sum += n * amp;
        amp_sum += amp;
        freq *= lacunarity;
        amp *= persistence;
    }
    sum / amp_sum
}

fn noise01(noise: &SuperSimplex, xyz: [f64; 3]) -> f64 {
    (noise.get(xyz) + 1.0) / 2.0
}

/// Movement, skin and pose, as Valence's examples follow them.
fn client_event_boilerplate(
    client: &mut Client<Game>,
    entity: &mut Entity<Game>,
) -> Option<ClientEvent> {
    let event = client.pop_event()?;
    match &event {
        ClientEvent::SettingsChanged {
            view_distance,
            main_hand,
            displayed_skin_parts,
            ..
        } => {
            client.set_view_distance(*view_distance);
            if let TrackedData::Player(player) = entity.data_mut() {
                player.set_cape(displayed_skin_parts.cape());
                player.set_jacket(displayed_skin_parts.jacket());
                player.set_left_sleeve(displayed_skin_parts.left_sleeve());
                player.set_right_sleeve(displayed_skin_parts.right_sleeve());
                player.set_left_pants_leg(displayed_skin_parts.left_pants_leg());
                player.set_right_pants_leg(displayed_skin_parts.right_pants_leg());
                player.set_hat(displayed_skin_parts.hat());
                player.set_main_arm(*main_hand as u8);
            }
        }
        ClientEvent::MovePosition {
            position,
            on_ground,
        } => {
            entity.set_position(*position);
            entity.set_on_ground(*on_ground);
        }
        ClientEvent::MovePositionAndRotation {
            position,
            yaw,
            pitch,
            on_ground,
        } => {
            entity.set_position(*position);
            entity.set_yaw(*yaw);
            entity.set_head_yaw(*yaw);
            entity.set_pitch(*pitch);
            entity.set_on_ground(*on_ground);
        }
        ClientEvent::MoveRotation {
            yaw,
            pitch,
            on_ground,
        } => {
            entity.set_yaw(*yaw);
            entity.set_head_yaw(*yaw);
            entity.set_pitch(*pitch);
            entity.set_on_ground(*on_ground);
        }
        ClientEvent::MoveOnGround { on_ground } => entity.set_on_ground(*on_ground),
        ClientEvent::StartSneaking | ClientEvent::StopSneaking => {
            let sneaking = matches!(event, ClientEvent::StartSneaking);
            if let TrackedData::Player(player) = entity.data_mut() {
                player.set_pose(if sneaking { Pose::Sneaking } else { Pose::Standing });
            }
        }
        ClientEvent::StartSprinting | ClientEvent::StopSprinting => {
            let sprinting = matches!(event, ClientEvent::StartSprinting);
            if let TrackedData::Player(player) = entity.data_mut() {
                player.set_sprinting(sprinting);
            }
        }
        ClientEvent::ArmSwing(hand) => entity.push_event(match hand {
            Hand::Main => EntityEvent::SwingMainHand,
            Hand::Off => EntityEvent::SwingOffHand,
        }),
        _ => {}
    }
    entity.set_world(client.world());
    Some(event)
}
