//! Minecraft 1.8.9 servers (protocol 47), added by YOUlauncher. Unlike the release-by-release steps
//! of the other versions, 1.8 predates the configuration state, the flattening and most of today's
//! packets: this module ends the 1.8 protocol and speaks 26.3 to the game, both ways.
//!
//! * Login: 1.8's login start, encryption and login success become 26.3's; the game's
//!   `login_acknowledged` is answered here with a whole configuration (the registries and tags of
//!   the game's own data, [`World::config`]), as a vanilla 26.3 server would send it.
//! * Play: every 1.8 packet the game needs is rebuilt as its 26.3 packet ([`clientbound`]), and
//!   every 26.3 packet the game sends as its 1.8 one ([`serverbound`]).
//! * Ids: 1.8 block ids and data (`id << 4 | data`), item ids and damage values go through the
//!   game's datafixers (the flattening and every fix since), then its registries ([`World`]).
mod chunks;
mod clientbound;
mod entities;
mod read;
mod serverbound;
mod special;
mod tables;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::{
    Result, State,
    buf::{Codec, Reader, Writer},
    ids,
    packets::configuration as cfg,
    registry::Ids,
};
use horizon_core::nbt::Tag;

pub use clientbound::clientbound;
pub use serverbound::serverbound;

pub const PROTOCOL: i32 = 47;
pub const NAME: &str = "1.8.9";

/// What a 1.8 connection is translated with, built once from the game's prepared resources.
pub struct World {
    /// The configuration a 26.3 server would send, as (pinned id, payload), without
    /// `finish_configuration`.
    pub config: Vec<(i32, Vec<u8>)>,
    /// 1.8 block state (`id << 4 | data`) to 26.3 block state.
    pub blocks: Vec<i32>,
    /// 1.8 block state to the block entity type 26.3 draws it with (-1: none).
    pub block_entities: Vec<i32>,
    /// 1.8 block state to its 26.3 block (for block events).
    pub block_of_state: Vec<i32>,
    /// Bits of the global block-state and biome palettes.
    pub block_bits: u8,
    pub biome_bits: u8,
    pub builtin: crate::registry::Builtin,
    /// The synchronized registries as [`Self::config`] numbers them.
    pub dynamic: HashMap<String, Ids>,
    /// 1.8 item (id, damage) to 26.3 item, filled as items are seen.
    items: Mutex<HashMap<(i16, i16), Option<i32>>>,
    /// 26.3 item to a 1.8 (id, damage), for the creative inventory.
    items_down: Mutex<HashMap<i32, (i16, i16)>>,
    registry: horizon_world::registry::BlockRegistry,
}

impl World {
    /// `config` as described on [`Self::config`]; `builtin` the game's registries report and
    /// `registry` its block states.
    pub fn new(
        config: Vec<(i32, Vec<u8>)>,
        builtin: crate::registry::Builtin,
        registry: horizon_world::registry::BlockRegistry,
    ) -> Self {
        let (blocks, block_entities, block_of_state) = tables::blocks(&registry, &builtin);
        let block_states = registry.len();
        let mut dynamic = HashMap::new();
        for (id, payload) in &config {
            if *id != ids::configuration::clientbound::REGISTRY_DATA {
                continue;
            }
            if let Ok(data) = cfg::RegistryData::read(&mut Reader::new(payload)) {
                let names = data.entries.into_iter().map(|e| e.id).collect();
                dynamic.insert(data.registry, Ids::from_names(names));
            }
        }
        let bits = |n: usize| (usize::BITS - n.saturating_sub(1).max(1).leading_zeros()) as u8;
        let biomes = dynamic
            .get("minecraft:worldgen/biome")
            .map_or(64, |ids| ids.names.len());
        Self {
            config,
            blocks,
            block_entities,
            block_of_state,
            block_bits: bits(block_states),
            biome_bits: bits(biomes),
            builtin,
            dynamic,
            items: Mutex::new(HashMap::new()),
            items_down: Mutex::new(HashMap::new()),
            registry,
        }
    }

    /// The 26.3 state `name[key=value,...]` is (unset properties at their default).
    pub fn state(&self, text: &str) -> Option<i32> {
        let (name, props) = match text.split_once('[') {
            Some((name, rest)) => (name, rest.strip_suffix(']')?),
            None => (text, ""),
        };
        let properties: Vec<(&str, Tag)> = props
            .split(',')
            .filter_map(|p| p.split_once('='))
            .map(|(k, v)| (k, Tag::String(v.into())))
            .collect();
        let tag = Tag::compound([
            ("Name", Tag::String(name.into())),
            ("Properties", Tag::compound(properties)),
        ]);
        self.registry
            .saved_state_id(&tag)
            .or_else(|| self.registry.default_state(name))
            .map(|s| s.0 as i32)
    }

    /// A built-in registry's id for `name` (`minecraft:` added when missing).
    pub fn builtin_id(&self, registry: &str, name: &str) -> Option<i32> {
        let ids = self.builtin.get(registry)?;
        ids.id(name)
            .or_else(|| ids.id(&format!("minecraft:{name}")))
    }
    /// A synchronized registry's id for `name`, as this connection's configuration numbered it.
    pub fn dynamic_id(&self, registry: &str, name: &str) -> Option<i32> {
        self.dynamic.get(registry)?.id(name)
    }
    pub fn block(&self, legacy: i32) -> i32 {
        usize::try_from(legacy)
            .ok()
            .and_then(|i| self.blocks.get(i))
            .copied()
            .unwrap_or(0)
    }
    /// The 26.3 item a 1.8 stack of `id` and `damage` is.
    pub fn item(&self, id: i16, damage: i16) -> Option<i32> {
        if let Some(found) = self.items.lock().unwrap().get(&(id, damage)) {
            return *found;
        }
        let found = tables::item_name(id, damage).and_then(|name| self.builtin_id("minecraft:item", &name));
        if let Some(item) = found {
            self.items_down
                .lock()
                .unwrap()
                .entry(item)
                .or_insert((id, damage));
        }
        self.items.lock().unwrap().insert((id, damage), found);
        found
    }
    /// The 1.8 (id, damage) of a 26.3 item, when one was seen or the item's own name is a 1.8 one.
    pub fn item_down(&self, item: i32) -> Option<(i16, i16)> {
        if let Some(found) = self.items_down.lock().unwrap().get(&item) {
            return Some(*found);
        }
        let name = self.builtin.get("minecraft:item")?.name(item)?.to_owned();
        tables::legacy_item(&name)
    }
}

/// The per-connection state of a 1.8 server.
pub struct Conn {
    pub world: Arc<World>,
    pub(super) state: Mutex<ConnState>,
}

impl Conn {
    pub fn new(world: Arc<World>) -> Self {
        Self {
            world,
            state: Mutex::new(ConnState::default()),
        }
    }
}

/// An entity the server spawned: what its 1.8 metadata means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Player,
    /// A living entity, by its 1.8 mob type.
    Mob(u8),
    /// A non-living entity, by its 1.8 object type.
    Object(u8),
    Other,
}

#[derive(Default)]
pub(super) struct ConnState {
    /// The 1.8 server's state (it is in play right after login success; the game is configuring).
    pub server: Option<State>,
    /// The state the game writes in.
    pub client: Option<State>,
    pub player_id: i32,
    /// 0 overworld, -1 nether, 1 end.
    pub dimension: i32,
    pub game_mode: i32,
    pub level_type: String,
    pub teleports: i32,
    pub entities: HashMap<i32, (Kind, i32)>,
    /// The players the tab list knows: name and skin properties, for their spawn.
    pub players: HashMap<u128, (String, Vec<crate::packets::login::Property>)>,
    /// Vehicle by rider, for detaching.
    pub vehicles: HashMap<i32, i32>,
    /// 1.8 slot bytes per window and slot, as the server last sent them.
    pub windows: HashMap<u8, Vec<Vec<u8>>>,
    pub held: i16,
    pub actions: i16,
    pub flying_speed: f32,
    pub walking_speed: f32,
    pub center: Option<(i32, i32)>,
    /// The player's last position the game sent, for the chunk cache centre.
    pub moved: bool,
    pub on_ground: bool,
    pub sneaking: bool,
    pub first_position: bool,
    /// Last metadata flags byte per entity (pose follows its crouch bit).
    pub flags: HashMap<i32, i8>,
    /// The windows that are brewing stands (1.8's has no fuel slot).
    pub brewing: HashSet<u8>,
    /// By chunk, the 1.8 state of the blocks whose 26.3 state their block entity picks
    /// ([`special`]).
    pub special: HashMap<(i32, i32), HashMap<[i32; 3], u16>>,
    /// The riding vehicle, for steering.
    pub riding: bool,
    /// The server sent its join game: it reads play packets from then on.
    pub joined: bool,
    /// What the game sent before that, sent after it.
    pub pending: Vec<Vec<u8>>,
    /// An attack sent its swing first: the game's own swing after it is not sent again.
    pub swung: bool,
}

/// The pinned packet `id` with `packet`'s payload.
pub(super) fn out<T: Codec<T>>(id: i32, packet: &T) -> (i32, Vec<u8>) {
    let mut w = Writer::new();
    T::write(packet, &mut w);
    (id, w.data)
}

/// A 1.8 packet body: `id` then the payload `write` makes.
pub(super) fn body(id: i32, write: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::new();
    w.varint(id);
    write(&mut w);
    w.data
}

/// 1.8's block position: x (26 bits), y (12), z (26), in that order.
pub(super) fn legacy_pos(v: i64) -> [i32; 3] {
    [(v >> 38) as i32, ((v << 26) >> 52) as i32, ((v << 38) >> 38) as i32]
}
pub(super) fn pack_legacy_pos(p: [i32; 3]) -> i64 {
    ((i64::from(p[0]) & 0x3FF_FFFF) << 38)
        | ((i64::from(p[1]) & 0xFFF) << 26)
        | (i64::from(p[2]) & 0x3FF_FFFF)
}

/// A 1.8 JSON text component as a 26.3 one (an NBT tag), through the game's text datafixers.
pub(super) fn text(json: &str) -> Tag {
    let mut tag = Tag::String(json.into());
    horizon_world::datafix::update(
        horizon_world::datafix::schema::Ty::TextComponent,
        &mut tag,
        99,
        horizon_world::datafix::CURRENT,
    );
    match tag {
        // Still a JSON string: fall back to its text as written.
        Tag::String(s) if s.to_string_lossy() == json => {
            let mut w = Writer::new();
            w.string(json);
            crate::adapter::read_legacy_component(&mut Reader::new(&w.data))
                .unwrap_or_else(|_| plain(json))
        }
        other => other,
    }
}

/// A literal text (with its `§` codes kept, as the game draws them).
pub(super) fn plain(text: &str) -> Tag {
    Tag::compound([("text", Tag::String(text.into()))])
}

pub(super) fn read_text(r: &mut Reader) -> Result<Tag> {
    Ok(text(&r.string(262144)?))
}
