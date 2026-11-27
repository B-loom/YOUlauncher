//! What a 1.8 server sends, as the 26.3 packets the game reads.
use super::{
    Conn, ConnState, World, chunks, entities, out, plain, read, read_text, tables,
};
use crate::{
    Result, State,
    adapter::Session,
    buf::Reader,
    ids::{
        configuration::clientbound as ccb, login::clientbound as lcb, play::clientbound as cb,
    },
    item::Stack,
    packets::{
        configuration as cfg, login,
        play::{self, ClockState, GlobalPos, SpawnInfo},
    },
};
use horizon_core::nbt::Tag;

type Packets = Vec<(i32, Vec<u8>)>;

/// A packet the server sent: the first 26.3 packet it makes (the others queue behind it). `None`: the
/// game has nothing to read from it.
pub fn clientbound(
    session: &Session,
    conn: &Conn,
    id: i32,
    payload: Vec<u8>,
) -> Result<Option<(i32, Vec<u8>)>> {
    let world = &conn.world;
    let mut s = conn.state.lock().unwrap();
    let mut r = Reader::new(&payload);
    let packets = match s.server {
        Some(State::Login) => login(world, &mut s, id, &mut r)?,
        Some(State::Play) => match play(world, &mut s, id, &mut r) {
            Ok(packets) => packets,
            Err(e) => {
                log::warn!("YOUlauncher: 1.8 packet 0x{id:02X} not translated: {e}");
                Vec::new()
            }
        },
        // Status: the same packets.
        _ => vec![(id, payload.clone())],
    };
    drop(s);
    let mut packets = packets.into_iter();
    let first = packets.next();
    session.incoming.lock().unwrap().extend(packets);
    Ok(first)
}

fn login(world: &World, s: &mut ConnState, id: i32, r: &mut Reader) -> Result<Packets> {
    Ok(match id {
        0x00 => vec![out(
            lcb::LOGIN_DISCONNECT,
            &login::Disconnect {
                reason_json: r.string(262144)?,
            },
        )],
        0x01 => {
            let server_id = r.string(20)?;
            let public_key = r.byte_array(512)?;
            let challenge = r.byte_array(64)?;
            vec![out(
                lcb::HELLO,
                &login::Hello {
                    server_id,
                    public_key,
                    challenge,
                    should_authenticate: true,
                },
            )]
        }
        0x02 => {
            let uuid = r.string(36)?;
            let name = r.string(16)?;
            let uuid = u128::from_str_radix(&uuid.replace('-', ""), 16).unwrap_or(0);
            s.server = Some(State::Play);
            // The configuration a 26.3 server would send, then the play packets as they come.
            let mut packets = vec![out(
                lcb::LOGIN_FINISHED,
                &login::LoginFinished {
                    profile: login::GameProfile {
                        uuid,
                        name,
                        properties: Vec::new(),
                    },
                    session: uuid,
                },
            )];
            packets.extend(world.config.iter().cloned());
            packets.push((ccb::FINISH_CONFIGURATION, Vec::new()));
            packets
        }
        0x03 => vec![out(
            lcb::LOGIN_COMPRESSION,
            &login::Compression {
                threshold: r.varint()?,
            },
        )],
        _ => Vec::new(),
    })
}

const DIMENSIONS: [&str; 3] = ["minecraft:the_nether", "minecraft:overworld", "minecraft:the_end"];

fn dimension_name(dimension: i32) -> &'static str {
    DIMENSIONS[(dimension.clamp(-1, 1) + 1) as usize]
}

fn spawn_info(world: &World, s: &ConnState) -> SpawnInfo {
    let name = dimension_name(s.dimension);
    SpawnInfo {
        dimension_type: world.dynamic_id("minecraft:dimension_type", name).unwrap_or(0),
        dimension: name.to_owned(),
        seed: 0,
        game_type: s.game_mode,
        previous_game_type: None,
        debug: false,
        flat: s.level_type.eq_ignore_ascii_case("flat"),
        last_death: None,
        portal_cooldown: 0,
        sea_level: 63,
    }
}

/// 1.8's window 0 has no off-hand slot (45); the brewing stand no fuel slot (4).
fn window_items(s: &ConnState, window: u8, mut items: Vec<Option<Stack>>) -> Vec<Option<Stack>> {
    if window == 0 && items.len() == 45 {
        items.push(None);
    } else if s.brewing.contains(&window) && items.len() >= 4 {
        items.insert(4, None);
    }
    items
}

#[allow(dead_code)]
fn json_string(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

fn play(world: &World, s: &mut ConnState, id: i32, r: &mut Reader) -> Result<Packets> {
    Ok(match id {
        0x00 => vec![out(
            cb::KEEP_ALIVE,
            &cfg::KeepAlive {
                id: i64::from(r.varint()?),
            },
        )],
        0x01 => {
            let player_id = r.i32()?;
            let mode = r.u8()?;
            let dimension = r.i8()?;
            let difficulty = r.u8()?;
            let max_players = r.u8()?;
            let level_type = r.string(16)?;
            let reduced_debug_info = r.bool()?;
            s.player_id = player_id;
            s.joined = true;
            s.game_mode = i32::from(mode & 7);
            s.dimension = i32::from(dimension);
            s.level_type = level_type;
            s.first_position = true;
            let mut packets = vec![out(
                cb::LOGIN,
                &play::Login {
                    player_id,
                    hardcore: mode & 8 != 0,
                    levels: DIMENSIONS.iter().map(|d| (*d).to_owned()).collect(),
                    max_players: i32::from(max_players),
                    chunk_radius: 12,
                    simulation_distance: 12,
                    reduced_debug_info,
                    show_death_screen: true,
                    limited_crafting: false,
                    spawn: spawn_info(world, s),
                    online_mode: false,
                    enforces_secure_chat: false,
                },
            )];
            packets.push(out(
                cb::CHANGE_DIFFICULTY,
                &play::ChangeDifficulty {
                    difficulty: i32::from(difficulty),
                    locked: false,
                },
            ));
            packets.extend(entities::no_cooldown(world, player_id));
            packets
        }
        0x02 => {
            let content = read_text(r)?;
            let position = r.i8()?;
            vec![out(
                cb::SYSTEM_CHAT,
                &play::SystemChat {
                    content,
                    overlay: position == 2,
                },
            )]
        }
        0x03 => {
            let game_time = r.i64()?;
            let time = r.i64()?;
            let clocks = world
                .dynamic_id("minecraft:world_clock", "minecraft:overworld")
                .map(|clock| ClockState {
                    clock,
                    total_ticks: time.abs(),
                    partial_tick: 0.0,
                    rate: if time < 0 { 0.0 } else { 1.0 },
                })
                .into_iter()
                .collect();
            vec![out(cb::SET_TIME, &play::SetTime { game_time, clocks })]
        }
        0x04 => entities::equipment(world, r)?,
        0x05 => {
            let pos = super::legacy_pos(r.i64()?);
            vec![out(
                cb::SET_DEFAULT_SPAWN_POSITION,
                &play::SetDefaultSpawnPosition {
                    pos: GlobalPos {
                        dimension: dimension_name(s.dimension).to_owned(),
                        pos,
                    },
                    yaw: 0.0,
                    pitch: 0.0,
                },
            )]
        }
        0x06 => vec![out(
            cb::SET_HEALTH,
            &play::SetHealth {
                health: r.f32()?,
                food: r.varint()?,
                saturation: r.f32()?,
            },
        )],
        0x07 => {
            s.dimension = r.i32()?.clamp(-1, 1);
            let difficulty = r.u8()?;
            s.game_mode = i32::from(r.u8()? & 7);
            s.level_type = r.string(16)?;
            s.center = None;
            s.first_position = true;
            s.entities.clear();
            s.flags.clear();
            s.vehicles.clear();
            vec![
                out(
                    cb::RESPAWN,
                    &play::Respawn {
                        spawn: spawn_info(world, s),
                        keep: 0,
                    },
                ),
                out(
                    cb::CHANGE_DIFFICULTY,
                    &play::ChangeDifficulty {
                        difficulty: i32::from(difficulty),
                        locked: false,
                    },
                ),
            ]
        }
        0x08 => {
            let position = [r.f64()?, r.f64()?, r.f64()?];
            let yaw = r.f32()?;
            let pitch = r.f32()?;
            let relatives = i32::from(r.u8()? & 0x1F);
            s.teleports += 1;
            let mut packets = Vec::new();
            if s.first_position {
                s.first_position = false;
                // GameEvent.LEVEL_CHUNKS_LOAD_START: the client leaves its loading screen once the
                // chunk it stands in has arrived.
                packets.push(out(
                    cb::GAME_EVENT,
                    &play::GameEvent {
                        event: 13,
                        param: 0.0,
                    },
                ));
            }
            if relatives & 0b101 == 0 {
                let center = (
                    (position[0].floor() as i32) >> 4,
                    (position[2].floor() as i32) >> 4,
                );
                if s.center != Some(center) {
                    s.center = Some(center);
                    packets.push(out(
                        cb::SET_CHUNK_CACHE_CENTER,
                        &play::SetChunkCacheCenter {
                            x: center.0,
                            z: center.1,
                        },
                    ));
                }
            }
            packets.push(out(
                cb::PLAYER_POSITION,
                &play::PlayerPosition {
                    teleport: s.teleports,
                    position,
                    delta: [0.0; 3],
                    yaw,
                    pitch,
                    relatives,
                },
            ));
            packets
        }
        0x09 => {
            let slot = r.i8()?;
            s.held = i16::from(slot);
            vec![out(
                cb::SET_HELD_SLOT,
                &play::SetHeldSlot {
                    slot: i32::from(slot),
                },
            )]
        }
        0x0B => entities::animation(r)?,
        0x0C => entities::spawn_player(world, s, r)?,
        0x0D => vec![out(
            cb::TAKE_ITEM_ENTITY,
            &play::TakeItemEntity {
                item: r.varint()?,
                player: r.varint()?,
                amount: 1,
            },
        )],
        0x0E => entities::spawn_object(world, s, r)?,
        0x0F => entities::spawn_mob(world, s, r)?,
        0x11 => entities::spawn_orb(world, s, r)?,
        0x12 => {
            let id = r.varint()?;
            let v = [r.i16()?, r.i16()?, r.i16()?].map(|v| f64::from(v) / 8000.0);
            vec![out(
                cb::SET_ENTITY_MOTION,
                &play::SetEntityMotion { id, velocity: v },
            )]
        }
        0x13 => entities::destroy(s, r)?,
        0x15..=0x17 => entities::movement(id, r)?,
        0x18 => entities::teleport(r)?,
        0x19 => vec![out(
            cb::ROTATE_HEAD,
            &play::RotateHead {
                id: r.varint()?,
                head_yaw: r.i8()?,
            },
        )],
        0x1A => entities::status(world, r)?,
        0x1B => entities::attach(s, r)?,
        0x1C => entities::entity_metadata(world, s, r)?,
        0x1D => entities::effect(world, r)?,
        0x1E => entities::remove_effect(world, r)?,
        0x1F => vec![out(
            cb::SET_EXPERIENCE,
            &play::SetExperience {
                progress: r.f32()?,
                level: r.varint()?,
                total: r.varint()?,
            },
        )],
        0x20 => entities::properties(world, r)?,
        0x21 => chunks::chunk_data(world, s, r)?,
        0x22 => chunks::multi_block_change(world, r)?,
        0x23 => chunks::block_change(world, s, r)?,
        0x24 => {
            let pos = super::legacy_pos(r.i64()?);
            let b0 = r.u8()?;
            let b1 = r.u8()?;
            let legacy = r.varint()? & 0xFF;
            let block = world
                .block_of_state
                .get((legacy << 4) as usize)
                .copied()
                .unwrap_or(0);
            vec![out(
                cb::BLOCK_EVENT,
                &play::BlockEvent { pos, b0, b1, block },
            )]
        }
        0x25 => vec![out(
            cb::BLOCK_DESTRUCTION,
            &play::BlockDestruction {
                id: r.varint()?,
                pos: super::legacy_pos(r.i64()?),
                progress: r.i8()? as u8,
            },
        )],
        0x26 => chunks::chunk_bulk(world, s, r)?,
        0x27 => {
            let center = [r.f32()?, r.f32()?, r.f32()?];
            let _radius = r.f32()?;
            let n = r.i32()?.clamp(0, 1 << 16);
            let base = center.map(|v| v.floor() as i32);
            let mut packets = Vec::new();
            for _ in 0..n {
                let d = [r.i8()?, r.i8()?, r.i8()?];
                packets.push(out(
                    cb::BLOCK_UPDATE,
                    &play::BlockUpdate {
                        pos: [
                            base[0] + i32::from(d[0]),
                            base[1] + i32::from(d[1]),
                            base[2] + i32::from(d[2]),
                        ],
                        state: 0,
                    },
                ));
            }
            packets
        }
        0x28 => {
            let kind = r.i32()?;
            let pos = super::legacy_pos(r.i64()?);
            let data = r.i32()?;
            let global = r.bool()?;
            let data = if kind == 2001 {
                // Block break particles: 1.8's id | data << 12.
                world.block(((data & 0xFFF) << 4) | ((data >> 12) & 15))
            } else {
                data
            };
            vec![out(
                cb::LEVEL_EVENT,
                &play::LevelEvent {
                    kind,
                    pos,
                    data,
                    global,
                },
            )]
        }
        0x29 => {
            let name = r.string(256)?;
            let (x, y, z) = (r.i32()?, r.i32()?, r.i32()?);
            let volume = r.f32()?;
            let pitch = f32::from(r.u8()?) / 63.0;
            let Some((sound, source)) = tables::sound(&name) else {
                return Ok(Vec::new());
            };
            let Some(sound) = world.builtin_id("minecraft:sound_event", &sound) else {
                return Ok(Vec::new());
            };
            vec![out(
                cb::SOUND,
                &play::Sound {
                    sound: (sound, None),
                    source,
                    x,
                    y,
                    z,
                    volume,
                    pitch,
                    seed: i64::from(x) ^ i64::from(z) << 20 ^ i64::from(y) << 40,
                },
            )]
        }
        0x2B => {
            let event = r.u8()?;
            let param = r.f32()?;
            if event == 3 {
                s.game_mode = param as i32;
            }
            vec![out(cb::GAME_EVENT, &play::GameEvent { event, param })]
        }
        0x2C => entities::spawn_global(world, s, r)?,
        0x2D => {
            let window = r.u8()?;
            let kind = r.string(32)?;
            let title = read_text(r)?;
            let slots = r.u8()?;
            if kind == "minecraft:brewing_stand" {
                s.brewing.insert(window);
            } else {
                s.brewing.remove(&window);
            }
            let Some(menu) = tables::menu(&kind, slots)
                .and_then(|m| world.builtin_id("minecraft:menu", m))
            else {
                return Ok(Vec::new());
            };
            vec![out(
                cb::OPEN_SCREEN,
                &play::OpenScreen {
                    container: i32::from(window),
                    menu,
                    title,
                },
            )]
        }
        0x2E => {
            let window = r.u8()?;
            s.windows.remove(&window);
            vec![out(
                cb::CONTAINER_CLOSE,
                &play::ContainerClose {
                    container: i32::from(window),
                },
            )]
        }
        0x2F => {
            let window = r.i8()?;
            let mut slot = r.i16()?;
            let (item, bytes) = read::slot(r)?;
            let stack = read::stack(world, &item);
            if window == -1 && slot == -1 {
                return Ok(vec![out(
                    cb::SET_CURSOR_ITEM,
                    &play::SetCursorItem { item: stack },
                )]);
            }
            let window = window as u8;
            if let Some(slots) = s.windows.get_mut(&window)
                && let Some(at) = usize::try_from(slot).ok().and_then(|i| slots.get_mut(i))
            {
                *at = bytes;
            }
            if s.brewing.contains(&window) && slot >= 4 {
                slot += 1;
            }
            vec![out(
                cb::CONTAINER_SET_SLOT,
                &play::ContainerSetSlot {
                    container: i32::from(window),
                    state: 0,
                    slot,
                    item: stack,
                },
            )]
        }
        0x30 => {
            let window = r.u8()?;
            let n = r.i16()?.max(0);
            let mut raw = Vec::with_capacity(n as usize);
            let mut items = Vec::with_capacity(n as usize + 1);
            for _ in 0..n {
                let (item, bytes) = read::slot(r)?;
                items.push(read::stack(world, &item));
                raw.push(bytes);
            }
            s.windows.insert(window, raw);
            let items = window_items(s, window, items);
            vec![out(
                cb::CONTAINER_SET_CONTENT,
                &play::ContainerSetContent {
                    container: i32::from(window),
                    state: 0,
                    items,
                    carried: None,
                },
            )]
        }
        0x31 => vec![out(
            cb::CONTAINER_SET_DATA,
            &play::ContainerSetData {
                container: i32::from(r.u8()?),
                id: r.i16()?,
                value: r.i16()?,
            },
        )],
        0x32 => {
            let window = r.i8()?;
            let action = r.i16()?;
            let accepted = r.bool()?;
            if accepted {
                return Ok(Vec::new());
            }
            // A refused click (or a server's transaction ping) wants its confirmation back: the
            // game answers a ping with a pong (serverbound), which becomes it.
            vec![out(
                cb::PING,
                &cfg::Ping {
                    id: i32::from(window as u8) << 16 | i32::from(action as u16),
                },
            )]
        }
        0x33 => {
            let pos = super::legacy_pos(r.i64()?);
            let lines: Vec<Tag> = (0..4).map(|_| read_text(r)).collect::<Result<_>>()?;
            sign(world, pos, lines)
        }
        0x35 => {
            let pos = super::legacy_pos(r.i64()?);
            let action = r.u8()?;
            let tag = read::named_nbt(r)?;
            block_entity(world, s, pos, action, tag)
        }
        0x36 => vec![out(
            cb::OPEN_SIGN_EDITOR,
            &play::OpenSignEditor {
                pos: super::legacy_pos(r.i64()?),
                front: true,
            },
        )],
        0x38 => player_list(s, r)?,
        0x39 => {
            let flags = r.i8()?;
            let flying_speed = r.f32()?;
            let walking_speed = r.f32()?;
            s.flying_speed = flying_speed;
            s.walking_speed = walking_speed;
            vec![out(
                cb::PLAYER_ABILITIES,
                &play::PlayerAbilities {
                    flags,
                    flying_speed,
                    walking_speed,
                },
            )]
        }
        0x3B => {
            let name = r.string(16)?;
            let method = r.i8()?;
            let display = if method == 0 || method == 2 {
                let display = r.string(32)?;
                let kind = r.string(16)?;
                Some((plain(&display), i32::from(kind == "hearts"), None))
            } else {
                None
            };
            vec![out(
                cb::SET_OBJECTIVE,
                &play::SetObjective {
                    name,
                    method,
                    display,
                },
            )]
        }
        0x3C => {
            let owner = r.string(40)?;
            let action = r.i8()?;
            let objective = r.string(16)?;
            if action == 1 {
                vec![out(
                    cb::RESET_SCORE,
                    &play::ResetScore {
                        owner,
                        objective: (!objective.is_empty()).then_some(objective),
                    },
                )]
            } else {
                vec![out(
                    cb::SET_SCORE,
                    &play::SetScore {
                        owner,
                        objective,
                        score: r.varint()?,
                        display: None,
                        number_format: None,
                    },
                )]
            }
        }
        0x3D => vec![out(
            cb::SET_DISPLAY_OBJECTIVE,
            &play::SetDisplayObjective {
                slot: i32::from(r.i8()?),
                objective: r.string(16)?,
            },
        )],
        0x3E => team(r)?,
        0x3F => {
            let channel = r.string(20)?;
            let data = r.rest().to_vec();
            if channel != "MC|Brand" {
                return Ok(Vec::new());
            }
            let mut w = crate::buf::Writer::new();
            w.string("minecraft:brand");
            w.bytes(&data);
            vec![(cb::CUSTOM_PAYLOAD, w.data)]
        }
        0x40 => vec![out(
            cb::DISCONNECT,
            &cfg::Disconnect {
                reason: read_text(r)?,
            },
        )],
        0x41 => vec![out(
            cb::CHANGE_DIFFICULTY,
            &play::ChangeDifficulty {
                difficulty: i32::from(r.u8()?),
                locked: false,
            },
        )],
        0x42 => {
            if r.varint()? != 2 {
                return Ok(Vec::new());
            }
            let id = r.varint()?;
            let _killer = r.i32()?;
            let message = read_text(r)?;
            vec![out(
                cb::PLAYER_COMBAT_KILL,
                &play::PlayerCombatKill { id, message },
            )]
        }
        0x43 => vec![out(
            cb::SET_CAMERA,
            &play::SetCamera {
                camera_id: r.varint()?,
            },
        )],
        0x44 => border(r)?,
        0x45 => match r.varint()? {
            0 => vec![out(cb::SET_TITLE_TEXT, &play::Text { text: read_text(r)? })],
            1 => vec![out(cb::SET_SUBTITLE_TEXT, &play::Text { text: read_text(r)? })],
            2 => vec![out(
                cb::SET_TITLES_ANIMATION,
                &play::TitlesAnimation {
                    fade_in: r.i32()?,
                    stay: r.i32()?,
                    fade_out: r.i32()?,
                },
            )],
            action @ (3 | 4) => vec![out(
                cb::CLEAR_TITLES,
                &play::Bool1 { value: action == 4 },
            )],
            _ => Vec::new(),
        },
        0x47 => vec![out(
            cb::TAB_LIST,
            &play::TabList {
                header: read_text(r)?,
                footer: read_text(r)?,
            },
        )],
        _ => Vec::new(),
    })
}

/// Update Sign (0x33): the sign's text as its block entity.
fn sign(world: &World, pos: [i32; 3], lines: Vec<Tag>) -> Packets {
    let Some(kind) = world.builtin_id("minecraft:block_entity_type", "sign") else {
        return Vec::new();
    };
    let side = |messages: Vec<Tag>| {
        Tag::compound([
            ("messages", Tag::List(messages)),
            ("color", Tag::String("black".into())),
            ("has_glowing_text", Tag::Byte(0)),
        ])
    };
    let empty = (0..4).map(|_| Tag::String("".into())).collect();
    let tag = Tag::compound([
        ("front_text", side(lines)),
        ("back_text", side(empty)),
        ("is_waxed", Tag::Byte(0)),
    ]);
    vec![out(
        cb::BLOCK_ENTITY_DATA,
        &play::BlockEntityData { pos, kind, tag },
    )]
}

/// Update Block Entity (0x35): spawners, command blocks, beacons, skulls, flower pots and banners,
/// through the block entity datafixers.
fn block_entity(
    world: &World,
    s: &mut ConnState,
    pos: [i32; 3],
    action: u8,
    tag: Option<Tag>,
) -> Packets {
    let Some(mut tag) = tag else {
        return Vec::new();
    };
    let (id, kind) = match action {
        1 => ("MobSpawner", "mob_spawner"),
        2 => ("Control", "command_block"),
        3 => ("Beacon", "beacon"),
        4 => ("Skull", "skull"),
        5 => ("FlowerPot", "flower_pot"),
        6 => ("Banner", "banner"),
        _ => return Vec::new(),
    };
    let Some(kind) = world.builtin_id("minecraft:block_entity_type", kind) else {
        return Vec::new();
    };
    let mut packets = Vec::new();
    if let Some(state) = super::special::state(world, s, pos, action, &tag) {
        packets.push(out(cb::BLOCK_UPDATE, &play::BlockUpdate { pos, state }));
    }
    if let Tag::Compound(c) = &mut tag {
        c.insert("id".into(), Tag::String(id.into()));
    }
    horizon_world::datafix::update(
        horizon_world::datafix::schema::Ty::BlockEntity,
        &mut tag,
        99,
        horizon_world::datafix::CURRENT,
    );
    if let Tag::Compound(c) = &mut tag {
        for key in ["id", "x", "y", "z"] {
            c.remove(&key.into());
        }
    }
    packets.push(out(
        cb::BLOCK_ENTITY_DATA,
        &play::BlockEntityData { pos, kind, tag },
    ));
    packets
}

/// Player List Item (0x38).
fn player_list(s: &mut ConnState, r: &mut Reader) -> Result<Packets> {
    let action = r.varint()?;
    let n = r.count(4096)?;
    let mut entries = Vec::with_capacity(n);
    let mut removed = Vec::new();
    for _ in 0..n {
        let uuid = r.uuid()?;
        let mut e = play::PlayerInfo {
            uuid,
            ..Default::default()
        };
        match action {
            0 => {
                let name = r.string(16)?;
                let m = r.count(16)?;
                let mut properties = Vec::with_capacity(m);
                for _ in 0..m {
                    let name = r.string(64)?;
                    let value = r.string(32767)?;
                    let signature = if r.bool()? {
                        Some(r.string(32767)?)
                    } else {
                        None
                    };
                    properties.push(login::Property {
                        name,
                        value,
                        signature,
                    });
                }
                e.game_mode = Some(r.varint()?);
                e.latency = Some(r.varint()?);
                e.display_name = Some(if r.bool()? { Some(read_text(r)?) } else { None });
                e.listed = Some(true);
                e.show_hat = Some(true);
                s.players.insert(uuid, (name.clone(), properties.clone()));
                e.name = Some(name);
                e.properties = properties;
            }
            1 => e.game_mode = Some(r.varint()?),
            2 => e.latency = Some(r.varint()?),
            3 => e.display_name = Some(if r.bool()? { Some(read_text(r)?) } else { None }),
            4 => {
                s.players.remove(&uuid);
                removed.push(uuid);
                continue;
            }
            _ => return Ok(Vec::new()),
        }
        entries.push(e);
    }
    if action == 4 {
        return Ok(vec![out(
            cb::PLAYER_INFO_REMOVE,
            &play::PlayerInfoRemove { uuids: removed },
        )]);
    }
    // ADD_PLAYER + UPDATE_GAME_MODE + UPDATE_LISTED + UPDATE_LATENCY + UPDATE_DISPLAY_NAME + UPDATE_HAT.
    let actions = match action {
        0 => 1 | 4 | 8 | 16 | 32 | 128,
        1 => 4,
        2 => 16,
        _ => 32,
    };
    Ok(vec![out(
        cb::PLAYER_INFO_UPDATE,
        &play::PlayerInfoUpdate { actions, entries },
    )])
}

/// Teams (0x3E).
fn team(r: &mut Reader) -> Result<Packets> {
    let name = r.string(16)?;
    let method = r.i8()?;
    let parameters = if method == 0 || method == 2 {
        let display = r.string(32)?;
        let prefix = r.string(16)?;
        let suffix = r.string(16)?;
        let options = r.i8()?;
        let visibility = r.string(32)?;
        let color = r.i8()?;
        Some(play::TeamParameters {
            display_name: plain(&display),
            prefix: plain(&prefix),
            suffix: plain(&suffix),
            name_tag_visibility: match visibility.as_str() {
                "never" => 1,
                "hideForOtherTeams" => 2,
                "hideForOwnTeam" => 3,
                _ => 0,
            },
            collision_rule: 0,
            color: (0..16).contains(&color).then_some(i32::from(color)),
            options,
        })
    } else {
        None
    };
    let players = if matches!(method, 0 | 3 | 4) {
        let n = r.count(65536)?;
        (0..n).map(|_| r.string(40)).collect::<Result<_>>()?
    } else {
        Vec::new()
    };
    Ok(vec![out(
        cb::SET_PLAYER_TEAM,
        &play::SetPlayerTeam {
            name,
            method,
            parameters,
            players,
        },
    )])
}

/// World Border (0x44).
fn border(r: &mut Reader) -> Result<Packets> {
    Ok(match r.varint()? {
        0 => vec![out(
            cb::SET_BORDER_SIZE,
            &play::SetBorderSize { size: r.f64()? },
        )],
        1 => vec![out(
            cb::SET_BORDER_LERP_SIZE,
            &play::SetBorderLerpSize {
                old_size: r.f64()?,
                new_size: r.f64()?,
                lerp_time: r.varlong()?,
            },
        )],
        2 => vec![out(
            cb::SET_BORDER_CENTER,
            &play::SetBorderCenter {
                x: r.f64()?,
                z: r.f64()?,
            },
        )],
        3 => {
            let center_x = r.f64()?;
            let center_z = r.f64()?;
            let old_size = r.f64()?;
            let new_size = r.f64()?;
            let lerp_time = r.varlong()?;
            let absolute_max_size = r.varint()?;
            let warning_time = r.varint()?;
            let warning_blocks = r.varint()?;
            vec![out(
                cb::INITIALIZE_BORDER,
                &play::InitializeBorder {
                    center_x,
                    center_z,
                    old_size,
                    new_size,
                    lerp_time,
                    absolute_max_size,
                    warning_blocks,
                    warning_time,
                },
            )]
        }
        4 => vec![out(
            cb::SET_BORDER_WARNING_DELAY,
            &play::SetBorderWarningDelay { delay: r.varint()? },
        )],
        5 => vec![out(
            cb::SET_BORDER_WARNING_DISTANCE,
            &play::SetBorderWarningDistance {
                blocks: r.varint()?,
            },
        )],
        _ => Vec::new(),
    })
}

