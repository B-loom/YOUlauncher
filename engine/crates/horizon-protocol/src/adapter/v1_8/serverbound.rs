//! What the game sends, as the 1.8 packets the server reads.
use super::{Conn, ConnState, World, body, out, pack_legacy_pos, read};
use crate::{
    Result, State,
    adapter::Session,
    buf::{Codec, Reader, Writer},
    ids::{
        configuration::serverbound as csb, handshake::serverbound as hsb,
        login::serverbound as lsb, play::clientbound as cb, play::serverbound as sb,
    },
    packets::{configuration as cfg, play},
};

/// A packet body (VarInt id + payload) the game sends, as the 1.8 body to send; `None`: nothing goes
/// to the server. More bodies may follow it ([`Session::take_outgoing`]).
pub fn serverbound(session: &Session, conn: &Conn, body_in: &[u8]) -> Result<Option<Vec<u8>>> {
    let world = &conn.world;
    let mut s = conn.state.lock().unwrap();
    let mut r = Reader::new(body_in);
    let id = r.varint()?;
    let mut extra = Vec::new();
    let mut incoming = Vec::new();
    let first = match s.client.unwrap_or(State::Handshake) {
        State::Handshake if id == hsb::INTENTION => {
            let _protocol = r.varint()?;
            let host = r.string(255)?;
            let port = r.u16()?;
            let intent = r.varint()?;
            let next = if intent == 1 { State::Status } else { State::Login };
            s.client = Some(next);
            s.server = Some(next);
            Some(body(0x00, |w| {
                w.varint(super::PROTOCOL);
                w.string(&host);
                w.u16(port);
                w.varint(if next == State::Status { 1 } else { 2 });
            }))
        }
        State::Status => Some(body_in.to_vec()),
        State::Login => match id {
            lsb::HELLO => {
                let name = r.string(16)?;
                Some(body(0x00, |w| w.string(&name)))
            }
            lsb::KEY => {
                let key = r.byte_array(512)?;
                let challenge = r.byte_array(512)?;
                Some(body(0x01, |w| {
                    w.byte_array(&key);
                    w.byte_array(&challenge);
                }))
            }
            lsb::LOGIN_ACKNOWLEDGED => {
                s.client = Some(State::Configuration);
                None
            }
            _ => None,
        },
        // Held until the server's join game: a 1.8 server still reads login packets until it has
        // placed the player, and drops the connection on any other.
        State::Configuration => match id {
            csb::CLIENT_INFORMATION => {
                let held = client_information(&mut r)?;
                s.pending.push(held);
                None
            }
            csb::CUSTOM_PAYLOAD => {
                if let Some(held) = brand(&mut r)? {
                    s.pending.push(held);
                }
                None
            }
            csb::FINISH_CONFIGURATION => {
                s.client = Some(State::Play);
                None
            }
            _ => None,
        },
        State::Play if !s.joined => None,
        State::Play => {
            extra.append(&mut s.pending);
            play(world, &mut s, id, &mut r, &mut extra, &mut incoming)?
        }
        State::Handshake => None,
    };
    drop(s);
    // Bodies queued behind a packet that sends nothing go out now.
    let first = match first {
        None if !extra.is_empty() => Some(extra.remove(0)),
        first => first,
    };
    session.outgoing.lock().unwrap().extend(extra);
    session.incoming.lock().unwrap().extend(incoming);
    Ok(first)
}

/// Client Settings (0x15).
fn client_information(r: &mut Reader) -> Result<Vec<u8>> {
    let info = cfg::ClientInformation::read(r)?;
    Ok(body(0x15, |w| {
        w.string(&info.language.chars().take(7).collect::<String>());
        w.i8(info.view_distance);
        w.i8(info.chat_visibility as i8);
        w.bool(info.chat_colors);
        w.u8(info.model_customisation & 0x7F);
    }))
}

/// The game's brand as 1.8's `MC|Brand`; other channels are 26.3's own.
fn brand(r: &mut Reader) -> Result<Option<Vec<u8>>> {
    let channel = r.string(32767)?;
    if channel != "minecraft:brand" {
        return Ok(None);
    }
    let data = r.rest();
    Ok(Some(body(0x17, |w| {
        w.string("MC|Brand");
        w.bytes(data);
    })))
}

fn ack(sequence: i32, incoming: &mut Vec<(i32, Vec<u8>)>) {
    if sequence > 0 {
        incoming.push(out(
            cb::BLOCK_CHANGED_ACK,
            &play::BlockChangedAck { sequence },
        ));
    }
}

/// The held stack's 1.8 bytes, as the block placement packet carries them.
fn held(s: &ConnState, w: &mut Writer) {
    match s
        .windows
        .get(&0)
        .and_then(|slots| slots.get(36 + s.held.clamp(0, 8) as usize))
    {
        Some(bytes) if !bytes.is_empty() => w.bytes(bytes),
        _ => read::empty_slot(w),
    }
}

/// The chunk cache centre follows the player across chunks (a 26.3 client draws no chunk outside it).
fn moved(s: &mut ConnState, x: f64, z: f64, incoming: &mut Vec<(i32, Vec<u8>)>) {
    let center = ((x.floor() as i32) >> 4, (z.floor() as i32) >> 4);
    if s.center != Some(center) {
        s.center = Some(center);
        incoming.push(out(
            cb::SET_CHUNK_CACHE_CENTER,
            &play::SetChunkCacheCenter {
                x: center.0,
                z: center.1,
            },
        ));
    }
}

fn play(
    world: &World,
    s: &mut ConnState,
    id: i32,
    r: &mut Reader,
    extra: &mut Vec<Vec<u8>>,
    incoming: &mut Vec<(i32, Vec<u8>)>,
) -> Result<Option<Vec<u8>>> {
    Ok(match id {
        sb::KEEP_ALIVE => {
            let id = r.i64()?;
            Some(body(0x00, |w| w.varint(id as i32)))
        }
        sb::CHAT => {
            let message = r.string(256)?;
            Some(body(0x01, |w| {
                w.string(&message.chars().take(100).collect::<String>())
            }))
        }
        sb::CHAT_COMMAND | sb::CHAT_COMMAND_SIGNED => {
            let command = r.string(32767)?;
            Some(body(0x01, |w| {
                w.string(&format!("/{command}").chars().take(100).collect::<String>())
            }))
        }
        sb::INTERACT => {
            let p = play::Interact::read(r)?;
            if p.hand != 0 {
                return Ok(None);
            }
            extra.push(body(0x02, |w| {
                w.varint(p.id);
                w.varint(0);
            }));
            Some(body(0x02, |w| {
                w.varint(p.id);
                w.varint(2);
                w.f32(p.location[0] as f32);
                w.f32(p.location[1] as f32);
                w.f32(p.location[2] as f32);
            }))
        }
        // 26.3 sends the attack, then the swing; a 1.8 client swings first, and servers check it.
        sb::ATTACK => {
            let p = play::Attack::read(r)?;
            s.swung = true;
            extra.push(body(0x02, |w| {
                w.varint(p.id);
                w.varint(1);
            }));
            Some(body(0x0A, |_| {}))
        }
        sb::MOVE_PLAYER_STATUS_ONLY => {
            let flags = r.u8()?;
            s.moved = true;
            s.on_ground = flags & 1 != 0;
            Some(body(0x03, |w| w.bool(flags & 1 != 0)))
        }
        sb::MOVE_PLAYER_POS => {
            let p = play::MovePlayerPos::read(r)?;
            s.moved = true;
            s.on_ground = p.flags & 1 != 0;
            moved(s, p.x, p.z, incoming);
            Some(body(0x04, |w| {
                w.f64(p.x);
                w.f64(p.y);
                w.f64(p.z);
                w.bool(p.flags & 1 != 0);
            }))
        }
        sb::MOVE_PLAYER_ROT => {
            let p = play::MovePlayerRot::read(r)?;
            s.moved = true;
            s.on_ground = p.flags & 1 != 0;
            Some(body(0x05, |w| {
                w.f32(p.yaw);
                w.f32(p.pitch);
                w.bool(p.flags & 1 != 0);
            }))
        }
        sb::MOVE_PLAYER_POS_ROT => {
            let p = play::MovePlayerPosRot::read(r)?;
            s.moved = true;
            s.on_ground = p.flags & 1 != 0;
            moved(s, p.x, p.z, incoming);
            Some(body(0x06, |w| {
                w.f64(p.x);
                w.f64(p.y);
                w.f64(p.z);
                w.f32(p.yaw);
                w.f32(p.pitch);
                w.bool(p.flags & 1 != 0);
            }))
        }
        // 1.8 clients send a movement packet every tick: the tick's end stands for one when the
        // game sent none.
        sb::CLIENT_TICK_END => {
            s.swung = false;
            let moved = std::mem::take(&mut s.moved);
            (!moved).then(|| body(0x03, |w| w.bool(s.on_ground)))
        }
        sb::PLAYER_ACTION => {
            let p = play::PlayerAction::read(r)?;
            ack(p.sequence, incoming);
            if p.action > 5 {
                return Ok(None);
            }
            Some(body(0x07, |w| {
                w.i8(p.action as i8);
                w.i64(pack_legacy_pos(p.pos));
                w.i8(p.direction as i8);
            }))
        }
        sb::USE_ITEM_ON => {
            let p = play::UseItemOn::read(r)?;
            ack(p.sequence, incoming);
            if p.hand != 0 {
                return Ok(None);
            }
            let mut w = Writer::new();
            w.varint(0x08);
            w.i64(pack_legacy_pos(p.pos));
            w.i8(p.face as i8);
            held(s, &mut w);
            for c in p.cursor {
                w.u8((c * 16.0).clamp(0.0, 15.0) as u8);
            }
            Some(w.data)
        }
        sb::USE_ITEM => {
            let p = play::UseItem::read(r)?;
            ack(p.sequence, incoming);
            if p.hand != 0 {
                return Ok(None);
            }
            let mut w = Writer::new();
            w.varint(0x08);
            w.i64(-1);
            w.i8(-1);
            held(s, &mut w);
            w.bytes(&[0, 0, 0]);
            Some(w.data)
        }
        sb::SET_CARRIED_ITEM => {
            let slot = r.i16()?;
            s.held = slot;
            Some(body(0x09, |w| w.i16(slot)))
        }
        sb::PUNCH => (!std::mem::take(&mut s.swung)).then(|| body(0x0A, |_| {})),
        sb::PLAYER_COMMAND => {
            let p = play::PlayerCommand::read(r)?;
            let action = match p.action {
                0 => 2,
                1 => 3,
                2 => 4,
                3 => 5,
                5 if s.riding => 6,
                _ => return Ok(None),
            };
            let player = s.player_id;
            Some(body(0x0B, |w| {
                w.varint(player);
                w.varint(action);
                w.varint(p.data);
            }))
        }
        sb::PLAYER_INPUT => {
            let flags = r.u8()?;
            let sneaking = flags & 0x20 != 0;
            let player = s.player_id;
            if s.riding {
                let forward = match (flags & 1 != 0, flags & 2 != 0) {
                    (true, false) => 0.98f32,
                    (false, true) => -0.98,
                    _ => 0.0,
                };
                let sideways = match (flags & 4 != 0, flags & 8 != 0) {
                    (true, false) => 0.98f32,
                    (false, true) => -0.98,
                    _ => 0.0,
                };
                extra.push(body(0x0C, |w| {
                    w.f32(sideways);
                    w.f32(forward);
                    w.u8(u8::from(flags & 0x10 != 0) | u8::from(sneaking) << 1);
                }));
            }
            if sneaking == s.sneaking {
                return Ok(extra.pop());
            }
            s.sneaking = sneaking;
            Some(body(0x0B, |w| {
                w.varint(player);
                w.varint(if sneaking { 0 } else { 1 });
                w.varint(0);
            }))
        }
        sb::CONTAINER_CLOSE => {
            let window = r.varint()?;
            s.windows.retain(|w, _| *w == 0);
            Some(body(0x0D, |w| w.u8(window as u8)))
        }
        sb::CONTAINER_CLICK => {
            let p = play::ContainerClick::read(r)?;
            let window = p.container as u8;
            let mut slot = p.slot;
            if s.brewing.contains(&window) && slot >= 4 {
                if slot == 4 {
                    return Ok(None);
                }
                slot -= 1;
            }
            if window == 0 && slot == 45 {
                return Ok(None);
            }
            s.actions = s.actions.wrapping_add(1).max(1);
            let action = s.actions;
            let clicked = usize::try_from(slot)
                .ok()
                .and_then(|i| s.windows.get(&window).and_then(|w| w.get(i)))
                .cloned()
                .unwrap_or_default();
            let mut w = Writer::new();
            w.varint(0x0E);
            w.u8(window);
            w.i16(slot);
            w.i8(p.button);
            w.i16(action);
            w.i8(p.input as i8);
            if clicked.is_empty() {
                read::empty_slot(&mut w);
            } else {
                w.bytes(&clicked);
            }
            Some(w.data)
        }
        sb::PONG => {
            let id = r.i32()?;
            Some(body(0x0F, |w| {
                w.i8((id >> 16) as u8 as i8);
                w.i16(id as u16 as i16);
                w.bool(true);
            }))
        }
        sb::SET_CREATIVE_MODE_SLOT => {
            let p = play::SetCreativeModeSlot::read(r)?;
            let mut w = Writer::new();
            w.varint(0x10);
            w.i16(p.slot);
            read::write_stack(world, p.item.as_ref(), &mut w);
            Some(w.data)
        }
        sb::SIGN_UPDATE => {
            let p = play::SignUpdate::read(r)?;
            Some(body(0x12, |w| {
                w.i64(pack_legacy_pos(p.pos));
                for line in &p.lines {
                    w.string(&serde_json::json!({ "text": line }).to_string());
                }
            }))
        }
        sb::PLAYER_ABILITIES => {
            let flags = r.i8()?;
            let (fly, walk) = (s.flying_speed, s.walking_speed);
            Some(body(0x13, |w| {
                w.i8(flags);
                w.f32(if fly > 0.0 { fly } else { 0.05 });
                w.f32(if walk > 0.0 { walk } else { 0.1 });
            }))
        }
        sb::CLIENT_INFORMATION => Some(client_information(r)?),
        sb::CLIENT_COMMAND => {
            let action = r.varint()?;
            Some(body(0x16, |w| w.varint(action)))
        }
        sb::CUSTOM_PAYLOAD => brand(r)?,
        sb::TELEPORT_TO_ENTITY => {
            let uuid = r.uuid()?;
            Some(body(0x18, |w| w.uuid(uuid)))
        }
        _ => None,
    })
}
