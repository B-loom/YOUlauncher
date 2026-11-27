//! 1.8's own wire values: item slots (short id, byte count, short damage, named NBT) and entity
//! metadata (a type and index byte per value, up to 0x7F).
use super::World;
use crate::{
    Error, Result,
    buf::{Reader, Writer},
    item::{Component, Stack},
};
use horizon_core::nbt::{self, Tag};

/// A 1.8 item stack as read, before any translation.
#[derive(Clone, Debug, PartialEq)]
pub struct LegacySlot {
    pub id: i16,
    pub count: i8,
    pub damage: i16,
    pub tag: Option<Tag>,
}

/// One slot; `None` for an empty one. The bytes it was read from are returned too.
pub fn slot(r: &mut Reader) -> Result<(Option<LegacySlot>, Vec<u8>)> {
    let start = r.position();
    let id = r.i16()?;
    if id < 0 {
        return Ok((None, r.since(start).to_vec()));
    }
    let count = r.i8()?;
    let damage = r.i16()?;
    let tag = named_nbt(r)?;
    Ok((
        Some(LegacySlot {
            id,
            count,
            damage,
            tag,
        }),
        r.since(start).to_vec(),
    ))
}

/// 1.8's NBT on the wire: a TAG_End alone for none, else a named compound.
pub fn named_nbt(r: &mut Reader) -> Result<Option<Tag>> {
    let rest = r.peek_rest();
    if rest.first() == Some(&0) {
        r.u8()?;
        return Ok(None);
    }
    let (named, used) = nbt::read_named(rest, nbt::Limits::saved())
        .map_err(|e| Error::new(format!("1.8 NBT: {e:?}")))?;
    r.bytes(used)?;
    Ok(Some(named.tag))
}

/// An empty 1.8 slot.
pub fn empty_slot(w: &mut Writer) {
    w.i16(-1);
}

/// A 1.8 stack as 26.3's: the item, its count, a custom name and the glint of its enchantments.
pub fn stack(world: &World, slot: &Option<LegacySlot>) -> Option<Stack> {
    let slot = slot.as_ref()?;
    if slot.count <= 0 {
        return None;
    }
    let item = world.item(slot.id, slot.damage)?;
    let mut stack = Stack::new(item, i32::from(slot.count));
    if let Some(tag) = &slot.tag {
        if let Some(name) = tag
            .get("display")
            .and_then(|d| d.get("Name"))
            .and_then(|n| match n {
                Tag::String(s) => Some(s.to_string_lossy()),
                _ => None,
            })
            && let Some(kind) = world.builtin_id("minecraft:data_component_type", "custom_name")
        {
            stack
                .added
                .push((kind, Component::Text(super::plain(&name))));
        }
        let enchanted = matches!(tag.get("ench"), Some(Tag::List(l)) if !l.is_empty())
            || matches!(tag.get("StoredEnchantments"), Some(Tag::List(l)) if !l.is_empty());
        if enchanted
            && let Some(kind) =
                world.builtin_id("minecraft:data_component_type", "enchantment_glint_override")
        {
            stack.added.push((kind, Component::Bool(true)));
        }
        // Damage of tools and armour: 26.3 keeps it in a component.
        if slot.damage > 0
            && super::tables::durable(slot.id)
            && let Some(kind) = world.builtin_id("minecraft:data_component_type", "damage")
        {
            stack.added.push((kind, Component::Int(i32::from(slot.damage))));
        }
    } else if slot.damage > 0
        && super::tables::durable(slot.id)
        && let Some(kind) = world.builtin_id("minecraft:data_component_type", "damage")
    {
        stack.added.push((kind, Component::Int(i32::from(slot.damage))));
    }
    Some(stack)
}

/// 26.3's stack as a 1.8 slot (the creative inventory sends whole stacks).
pub fn write_stack(world: &World, stack: Option<&Stack>, w: &mut Writer) {
    let Some(stack) = stack.filter(|s| s.count > 0) else {
        return empty_slot(w);
    };
    let Some((id, damage)) = world.item_down(stack.item) else {
        return empty_slot(w);
    };
    w.i16(id);
    w.i8(stack.count.clamp(1, 64) as i8);
    w.i16(damage);
    w.u8(0);
}

/// One 1.8 metadata value.
#[derive(Clone, Debug, PartialEq)]
pub enum Meta {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    String(String),
    Slot(Option<LegacySlot>),
    Pos([i32; 3]),
    Rotation([f32; 3]),
}

/// A 1.8 metadata list: (index, value).
pub fn metadata(r: &mut Reader) -> Result<Vec<(u8, Meta)>> {
    let mut out = Vec::new();
    loop {
        let head = r.u8()?;
        if head == 0x7F {
            return Ok(out);
        }
        let index = head & 0x1F;
        let value = match head >> 5 {
            0 => Meta::Byte(r.i8()?),
            1 => Meta::Short(r.i16()?),
            2 => Meta::Int(r.i32()?),
            3 => Meta::Float(r.f32()?),
            4 => Meta::String(r.string(32767)?),
            5 => Meta::Slot(slot(r)?.0),
            6 => Meta::Pos([r.i32()?, r.i32()?, r.i32()?]),
            7 => Meta::Rotation([r.f32()?, r.f32()?, r.f32()?]),
            _ => unreachable!("three bits"),
        };
        out.push((index, value));
    }
}

impl Meta {
    pub fn int(&self) -> i32 {
        match self {
            Self::Byte(v) => i32::from(*v),
            Self::Short(v) => i32::from(*v),
            Self::Int(v) => *v,
            Self::Float(v) => *v as i32,
            _ => 0,
        }
    }
}
