//! 1.8 entities as 26.3's: spawns (players, mobs, objects), movement in 1/32 blocks, metadata by
//! the entity's 1.8 class, equipment, effects and attributes.
use super::{
    ConnState, Kind, World, out,
    read::{self, Meta},
    tables,
};
use crate::{
    Result,
    buf::Reader,
    entity_data::{Value, serializer as ser},
    ids::play::clientbound as cb,
    packets::play::{self, MoveEntity, PositionPath, VecDelta},
};

type Packets = Vec<(i32, Vec<u8>)>;

fn angle(b: i8) -> f32 {
    f32::from(b) * 360.0 / 256.0
}
fn fixed(v: i32) -> f64 {
    f64::from(v) / 32.0
}
fn velocity(r: &mut Reader) -> Result<[f64; 3]> {
    Ok([
        f64::from(r.i16()?) / 8000.0,
        f64::from(r.i16()?) / 8000.0,
        f64::from(r.i16()?) / 8000.0,
    ])
}

/// The 26.3 entity type id of `name`.
fn entity_type(world: &World, name: &str) -> i32 {
    world
        .builtin_id("minecraft:entity_type", name)
        .unwrap_or(0)
}

/// Whether the 1.8 class has the living entity's metadata.
fn living(kind: Kind) -> bool {
    matches!(kind, Kind::Player | Kind::Mob(_) | Kind::Object(78))
}

/// Whether a 1.8 mob type is ageable (12: age, negative for a baby).
fn ageable(kind: u8) -> bool {
    matches!(kind, 90..=101 | 120) && !matches!(kind, 94 | 97 | 99)
}

/// 1.8 metadata as 26.3's, for an entity of `kind`.
pub(super) fn metadata(
    world: &World,
    s: &mut ConnState,
    id: i32,
    kind: Kind,
    values: &[(u8, Meta)],
) -> Vec<(u8, i32, Value)> {
    let mut out = Vec::new();
    for (index, value) in values {
        match (kind, *index, value) {
            (_, 0, Meta::Byte(flags)) => {
                // 1.8's 0x10 is "using an item"; 26.3's is swimming.
                out.push((0, ser::BYTE, Value::Byte(flags & !0x10)));
                if living(kind) {
                    out.push((8, ser::BYTE, Value::Byte(i8::from(flags & 0x10 != 0))));
                }
                let crouching = flags & 0x02 != 0;
                let was = s.flags.insert(id, *flags).map(|f| f & 0x02 != 0);
                if was != Some(crouching) {
                    out.push((6, ser::POSE, Value::Id(if crouching { 5 } else { 0 })));
                }
            }
            (_, 1, Meta::Short(air)) => out.push((1, ser::INT, Value::Int(i32::from(*air)))),
            (_, 2, Meta::String(name)) => out.push((
                2,
                ser::OPTIONAL_COMPONENT,
                Value::OptText((!name.is_empty()).then(|| super::plain(name))),
            )),
            (_, 3, Meta::Byte(v)) => out.push((3, ser::BOOLEAN, Value::Bool(*v != 0))),
            (_, 4, Meta::Byte(v)) => out.push((4, ser::BOOLEAN, Value::Bool(*v != 0))),
            (k, 6, Meta::Float(health)) if living(k) => {
                out.push((9, ser::FLOAT, Value::Float(*health)))
            }
            (k, 8, Meta::Byte(v)) if living(k) => {
                out.push((11, ser::BOOLEAN, Value::Bool(*v != 0)))
            }
            (k, 9, Meta::Byte(v)) if living(k) => {
                out.push((12, ser::INT, Value::Int(i32::from(*v))))
            }
            (Kind::Mob(_), 15, Meta::Byte(v)) => {
                out.push((15, ser::BYTE, Value::Byte(i8::from(*v != 0))))
            }
            (Kind::Player, 10, Meta::Byte(v)) => out.push((16, ser::BYTE, Value::Byte(*v))),
            (Kind::Player, 17, Meta::Float(v)) => out.push((17, ser::FLOAT, Value::Float(*v))),
            (Kind::Player, 18, Meta::Int(v)) => out.push((18, ser::INT, Value::Int(*v))),
            (Kind::Mob(m), 12, Meta::Byte(age)) if ageable(m) || m == 54 || m == 57 => {
                let baby = if m == 54 || m == 57 { *age != 0 } else { *age < 0 };
                out.push((16, ser::BOOLEAN, Value::Bool(baby)))
            }
            (Kind::Mob(55 | 62), 16, Meta::Byte(size)) => {
                out.push((16, ser::INT, Value::Int(i32::from(*size))))
            }
            (Kind::Mob(50), 16, Meta::Byte(state)) => {
                out.push((16, ser::INT, Value::Int(i32::from(*state))))
            }
            (Kind::Mob(50), 17, Meta::Byte(v)) => {
                out.push((17, ser::BOOLEAN, Value::Bool(*v != 0)))
            }
            (Kind::Mob(91), 16, Meta::Byte(wool)) => {
                out.push((17, ser::BYTE, Value::Byte(*wool)))
            }
            (Kind::Mob(58), 16, Meta::Short(block)) => {
                let state = world.block(i32::from(*block) << 4);
                out.push((16, ser::OPTIONAL_BLOCK_STATE, Value::Id(state)))
            }
            (Kind::Mob(58), 18, Meta::Byte(v)) => {
                out.push((17, ser::BOOLEAN, Value::Bool(*v != 0)))
            }
            (Kind::Mob(52 | 59 | 61 | 65), 16, Meta::Byte(v)) => {
                out.push((16, ser::BYTE, Value::Byte(*v)))
            }
            (Kind::Mob(56), 16, Meta::Byte(v)) => {
                out.push((16, ser::BOOLEAN, Value::Bool(*v != 0)))
            }
            (Kind::Object(2), 10, Meta::Slot(slot)) => {
                out.push((8, ser::ITEM_STACK, Value::Item(read::stack(world, slot))))
            }
            (Kind::Object(71), 8, Meta::Slot(slot)) => {
                out.push((8, ser::ITEM_STACK, Value::Item(read::stack(world, slot))))
            }
            (Kind::Object(71), 9, Meta::Byte(v)) => {
                out.push((9, ser::INT, Value::Int(i32::from(*v))))
            }
            (Kind::Object(60), 16, Meta::Byte(v)) => out.push((8, ser::BYTE, Value::Byte(*v))),
            (Kind::Object(78), 10, Meta::Byte(flags)) => {
                out.push((15, ser::BYTE, Value::Byte(flags & !0x02)));
                out.push((5, ser::BOOLEAN, Value::Bool(flags & 0x02 != 0)));
            }
            (Kind::Object(78), 11..=16, Meta::Rotation(r)) => {
                out.push((index + 5, ser::ROTATIONS, Value::Floats(r.to_vec())))
            }
            _ => {}
        }
    }
    out
}

/// The metadata packet, when anything in it means something in 26.3.
fn entity_data(id: i32, values: Vec<(u8, i32, Value)>, packets: &mut Packets) {
    if !values.is_empty() {
        packets.push(out(
            cb::SET_ENTITY_DATA,
            &play::SetEntityData { id, values },
        ));
    }
}

fn add_entity(
    packets: &mut Packets,
    id: i32,
    uuid: u128,
    kind: i32,
    position: [f64; 3],
    velocity: [f64; 3],
    yaw: i8,
    pitch: i8,
    head_yaw: i8,
    data: i32,
) {
    packets.push(out(
        cb::ADD_ENTITY,
        &play::AddEntity {
            id,
            uuid,
            kind,
            position,
            velocity,
            pitch,
            yaw,
            head_yaw,
            data,
        },
    ));
}

/// A uuid for an entity 1.8 sent none for.
fn uuid_of(id: i32) -> u128 {
    0x594f_554c_0000_4000_8000_0000_0000_0000 | (id as u32 as u128)
}

/// Spawn Player (0x0C).
pub(super) fn spawn_player(world: &World, s: &mut ConnState, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let uuid = r.uuid()?;
    let position = [fixed(r.i32()?), fixed(r.i32()?), fixed(r.i32()?)];
    let yaw = r.i8()?;
    let pitch = r.i8()?;
    let item = r.i16()?;
    let values = read::metadata(r)?;
    let mut packets = Vec::new();
    s.entities.insert(id, (Kind::Player, entity_type(world, "player")));
    add_entity(
        &mut packets,
        id,
        uuid,
        entity_type(world, "player"),
        position,
        [0.0; 3],
        yaw,
        pitch,
        yaw,
        0,
    );
    let values = metadata(world, s, id, Kind::Player, &values);
    entity_data(id, values, &mut packets);
    if item > 0
        && let Some(item) = world.item(item, 0)
    {
        packets.push(out(
            cb::SET_EQUIPMENT,
            &play::SetEquipment {
                id,
                slots: vec![(0, Some(crate::item::Stack::new(item, 1)))],
            },
        ));
    }
    Ok(packets)
}

/// Spawn Object (0x0E).
pub(super) fn spawn_object(world: &World, s: &mut ConnState, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let kind = r.u8()?;
    let position = [fixed(r.i32()?), fixed(r.i32()?), fixed(r.i32()?)];
    let pitch = r.i8()?;
    let yaw = r.i8()?;
    let data = r.i32()?;
    let motion = if data != 0 { velocity(r)? } else { [0.0; 3] };
    let Some(name) = tables::object(kind, data) else {
        return Ok(Vec::new());
    };
    let kind_id = entity_type(world, name);
    s.entities.insert(id, (Kind::Object(kind), kind_id));
    let data = match kind {
        // Falling block: 1.8's id | data << 12.
        70 => world.block(((data & 0xFFF) << 4) | ((data >> 12) & 15)),
        // Item frame: 1.8's south, west, north, east as a 3D direction.
        71 => [3, 4, 2, 5][(data & 3) as usize],
        // Fishing bobber: its owner, which 26.3 needs to keep it.
        90 => data,
        _ => 0,
    };
    let mut packets = Vec::new();
    add_entity(
        &mut packets,
        id,
        uuid_of(id),
        kind_id,
        position,
        motion,
        yaw,
        pitch,
        yaw,
        data,
    );
    Ok(packets)
}

/// Spawn Mob (0x0F).
pub(super) fn spawn_mob(world: &World, s: &mut ConnState, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let kind = r.u8()?;
    let position = [fixed(r.i32()?), fixed(r.i32()?), fixed(r.i32()?)];
    let yaw = r.i8()?;
    let pitch = r.i8()?;
    let head = r.i8()?;
    let motion = velocity(r)?;
    let values = read::metadata(r)?;
    let variant = tables::mob_variant_index(kind)
        .and_then(|i| values.iter().find(|(index, _)| *index == i))
        .map_or(0, |(_, v)| v.int());
    let kind_id = entity_type(world, tables::mob(kind, variant));
    s.entities.insert(id, (Kind::Mob(kind), kind_id));
    let mut packets = Vec::new();
    add_entity(
        &mut packets,
        id,
        uuid_of(id),
        kind_id,
        position,
        motion,
        yaw,
        pitch,
        head,
        0,
    );
    let values = metadata(world, s, id, Kind::Mob(kind), &values);
    entity_data(id, values, &mut packets);
    Ok(packets)
}

/// Spawn Experience Orb (0x11).
pub(super) fn spawn_orb(world: &World, s: &mut ConnState, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let position = [fixed(r.i32()?), fixed(r.i32()?), fixed(r.i32()?)];
    let count = r.i16()?;
    let kind = entity_type(world, "experience_orb");
    s.entities.insert(id, (Kind::Other, kind));
    let mut packets = Vec::new();
    add_entity(&mut packets, id, uuid_of(id), kind, position, [0.0; 3], 0, 0, 0, 0);
    entity_data(
        id,
        vec![(8, ser::INT, Value::Int(i32::from(count)))],
        &mut packets,
    );
    Ok(packets)
}

/// Spawn Global Entity (0x2C): lightning.
pub(super) fn spawn_global(world: &World, s: &mut ConnState, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let _kind = r.u8()?;
    let position = [fixed(r.i32()?), fixed(r.i32()?), fixed(r.i32()?)];
    let kind = entity_type(world, "lightning_bolt");
    s.entities.insert(id, (Kind::Other, kind));
    let mut packets = Vec::new();
    add_entity(&mut packets, id, uuid_of(id), kind, position, [0.0; 3], 0, 0, 0, 0);
    Ok(packets)
}

/// Entity Relative Move (0x15), Look (0x16), Look And Relative Move (0x17).
pub(super) fn movement(packet: i32, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let delta = if packet != 0x16 {
        // 1/32 block to 1/4096.
        let d = [r.i8()?, r.i8()?, r.i8()?].map(|v| i16::from(v) * 128);
        Some(VecDelta::Linear(d))
    } else {
        None
    };
    let rotation = if packet != 0x15 {
        Some((r.i8()?, r.i8()?))
    } else {
        None
    };
    let on_ground = r.bool()?;
    let m = MoveEntity {
        id,
        delta,
        rotation,
        on_ground,
    };
    Ok(vec![match packet {
        0x15 => out(cb::MOVE_ENTITY_POS, &play::MoveEntityPos(m)),
        0x16 => out(cb::MOVE_ENTITY_ROT, &play::MoveEntityRot(m)),
        _ => out(cb::MOVE_ENTITY_POS_ROT, &play::MoveEntityPosRot(m)),
    }])
}

/// Entity Teleport (0x18).
pub(super) fn teleport(r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let position = [fixed(r.i32()?), fixed(r.i32()?), fixed(r.i32()?)];
    let yaw = angle(r.i8()?);
    let pitch = angle(r.i8()?);
    let on_ground = r.bool()?;
    Ok(vec![out(
        cb::ENTITY_POSITION_SYNC,
        &play::EntityPositionSync {
            id,
            path: PositionPath::Linear(position),
            yaw,
            pitch,
            on_ground,
        },
    )])
}

/// Entity Metadata (0x1C).
pub(super) fn entity_metadata(world: &World, s: &mut ConnState, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let values = read::metadata(r)?;
    let kind = if id == s.player_id {
        Kind::Player
    } else {
        s.entities.get(&id).map_or(Kind::Other, |(k, _)| *k)
    };
    let values = metadata(world, s, id, kind, &values);
    let mut packets = Vec::new();
    entity_data(id, values, &mut packets);
    Ok(packets)
}

/// Entity Equipment (0x04).
pub(super) fn equipment(world: &World, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let slot = r.i16()?;
    let (item, _) = read::slot(r)?;
    let slot = match slot {
        0 => 0,
        1..=4 => slot as u8 + 1,
        _ => return Ok(Vec::new()),
    };
    Ok(vec![out(
        cb::SET_EQUIPMENT,
        &play::SetEquipment {
            id,
            slots: vec![(slot, read::stack(world, &item))],
        },
    )])
}

/// Entity Effect (0x1D).
pub(super) fn effect(world: &World, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let effect = r.u8()?;
    let amplifier = r.i8()?;
    let duration = r.varint()?;
    let hide = r.bool()?;
    let Some(effect) = tables::effect(effect).and_then(|e| world.builtin_id("minecraft:mob_effect", e))
    else {
        return Ok(Vec::new());
    };
    Ok(vec![out(
        cb::UPDATE_MOB_EFFECT,
        &play::UpdateMobEffect {
            id,
            effect,
            amplifier: i32::from(amplifier),
            duration,
            // Visible particles and icon unless hidden.
            flags: if hide { 0x04 } else { 0x06 },
        },
    )])
}

/// Remove Entity Effect (0x1E).
pub(super) fn remove_effect(world: &World, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let effect = r.u8()?;
    let Some(effect) = tables::effect(effect).and_then(|e| world.builtin_id("minecraft:mob_effect", e))
    else {
        return Ok(Vec::new());
    };
    Ok(vec![out(
        cb::REMOVE_MOB_EFFECT,
        &play::RemoveMobEffect { id, effect },
    )])
}

/// Entity Properties (0x20).
pub(super) fn properties(world: &World, r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let n = r.i32()?.clamp(0, 64);
    let mut values = Vec::new();
    for _ in 0..n {
        let key = r.string(64)?;
        let base = r.f64()?;
        let m = r.count(1024)?;
        let mut modifiers = Vec::with_capacity(m);
        for _ in 0..m {
            let uuid = r.uuid()?;
            let amount = r.f64()?;
            let operation = i32::from(r.i8()?);
            let id = if uuid == 0x662a6b8d_da3e_4c1c_8813_96ea6097278d {
                "minecraft:sprinting".to_owned()
            } else {
                format!("youlauncher:legacy_{uuid:032x}")
            };
            modifiers.push(play::AttributeModifier {
                id,
                amount,
                operation,
            });
        }
        if let Some(attribute) =
            tables::attribute(&key).and_then(|a| world.builtin_id("minecraft:attribute", a))
        {
            values.push(play::AttributeSnapshot {
                attribute,
                base,
                modifiers,
            });
        }
    }
    if values.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![out(
        cb::UPDATE_ATTRIBUTES,
        &play::UpdateAttributes { id, values },
    )])
}

/// The local player's attack speed, so 26.3's attack cooldown never shows: 1.8 has none.
pub(super) fn no_cooldown(world: &World, id: i32) -> Option<(i32, Vec<u8>)> {
    let attribute = world.builtin_id("minecraft:attribute", "attack_speed")?;
    Some(out(
        cb::UPDATE_ATTRIBUTES,
        &play::UpdateAttributes {
            id,
            values: vec![play::AttributeSnapshot {
                attribute,
                base: 1024.0,
                modifiers: Vec::new(),
            }],
        },
    ))
}

/// Entity Status (0x1A).
pub(super) fn status(world: &World, r: &mut Reader) -> Result<Packets> {
    let id = r.i32()?;
    let event = r.i8()?;
    Ok(vec![if event == 2 {
        // Hurt: 26.3 plays it from a damage event.
        let source_type = world
            .dynamic_id("minecraft:damage_type", "minecraft:generic")
            .unwrap_or(0);
        out(
            cb::DAMAGE_EVENT,
            &play::DamageEvent {
                id,
                source_type,
                cause: None,
                direct: None,
                position: None,
            },
        )
    } else {
        out(cb::ENTITY_EVENT, &play::EntityEvent { id, event })
    }])
}

/// Attach Entity (0x1B): a lead, or riding.
pub(super) fn attach(s: &mut ConnState, r: &mut Reader) -> Result<Packets> {
    let rider = r.i32()?;
    let vehicle = r.i32()?;
    let leash = r.bool()?;
    if leash {
        return Ok(vec![out(
            cb::SET_ENTITY_LINK,
            &play::SetEntityLink {
                source: rider,
                dest: vehicle.max(0),
            },
        )]);
    }
    if rider == s.player_id {
        s.riding = vehicle >= 0;
    }
    let vehicle = if vehicle < 0 {
        match s.vehicles.remove(&rider) {
            Some(old) => old,
            None => return Ok(Vec::new()),
        }
    } else {
        s.vehicles.insert(rider, vehicle);
        vehicle
    };
    let passengers = s
        .vehicles
        .iter()
        .filter(|(_, v)| **v == vehicle)
        .map(|(r, _)| *r)
        .collect();
    Ok(vec![out(
        cb::SET_PASSENGERS,
        &play::SetPassengers {
            vehicle,
            passengers,
        },
    )])
}

/// Destroy Entities (0x13).
pub(super) fn destroy(s: &mut ConnState, r: &mut Reader) -> Result<Packets> {
    let n = r.count(65536)?;
    let ids: Vec<i32> = (0..n).map(|_| r.varint()).collect::<Result<_>>()?;
    for id in &ids {
        s.entities.remove(id);
        s.flags.remove(id);
        s.vehicles.remove(id);
    }
    Ok(vec![out(cb::REMOVE_ENTITIES, &play::RemoveEntities { ids })])
}

/// Animation (0x0B).
pub(super) fn animation(r: &mut Reader) -> Result<Packets> {
    let id = r.varint()?;
    let action = r.u8()?;
    Ok(vec![match action {
        0 => out(
            cb::SWING_ANIMATION,
            &play::SwingAnimation {
                id,
                hand: 0,
                kind: 1,
                duration: 6,
            },
        ),
        1 => out(cb::HURT_ANIMATION, &play::HurtAnimation { id, yaw: 0.0 }),
        2 => out(cb::ANIMATE, &play::Animate { id, action: 0 }),
        4 => out(cb::ANIMATE, &play::Animate { id, action: 1 }),
        5 => out(cb::ANIMATE, &play::Animate { id, action: 2 }),
        _ => return Ok(Vec::new()),
    }])
}
