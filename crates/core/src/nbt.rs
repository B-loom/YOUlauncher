//! A small reader for Minecraft's NBT format, enough to read `level.dat` (world name, version,
//! game mode). Depth and sizes are bounded: a damaged or hostile file cannot exhaust memory.

use std::collections::HashMap;
use std::io::Read;

use anyhow::{bail, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(usize),
    String(String),
    List(Vec<Tag>),
    Compound(HashMap<String, Tag>),
    IntArray(usize),
    LongArray(usize),
}

impl Tag {
    pub fn get(&self, key: &str) -> Option<&Tag> {
        match self {
            Tag::Compound(m) => m.get(key),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Tag::String(s) => Some(s),
            _ => None,
        }
    }
    pub fn int(&self) -> Option<i64> {
        match *self {
            Tag::Byte(v) => Some(v as i64),
            Tag::Short(v) => Some(v as i64),
            Tag::Int(v) => Some(v as i64),
            Tag::Long(v) => Some(v),
            _ => None,
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

const MAX_DEPTH: u32 = 64;
const MAX_LEN: usize = 1 << 24;

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.data.len() - self.pos {
            bail!("Fichier NBT tronqué");
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn i16(&mut self) -> Result<i16> {
        Ok(i16::from_be_bytes(self.take(2)?.try_into()?))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into()?))
    }
    fn i64(&mut self) -> Result<i64> {
        Ok(i64::from_be_bytes(self.take(8)?.try_into()?))
    }
    fn len(&mut self) -> Result<usize> {
        let n = self.i32()?;
        if n < 0 || n as usize > MAX_LEN {
            bail!("Longueur NBT invalide");
        }
        Ok(n as usize)
    }
    fn string(&mut self) -> Result<String> {
        let n = self.i16()? as u16 as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
    fn payload(&mut self, kind: u8, depth: u32) -> Result<Tag> {
        if depth > MAX_DEPTH {
            bail!("NBT trop imbriqué");
        }
        Ok(match kind {
            1 => Tag::Byte(self.u8()? as i8),
            2 => Tag::Short(self.i16()?),
            3 => Tag::Int(self.i32()?),
            4 => Tag::Long(self.i64()?),
            5 => Tag::Float(f32::from_bits(self.i32()? as u32)),
            6 => Tag::Double(f64::from_bits(self.i64()? as u64)),
            7 => {
                let n = self.len()?;
                self.take(n)?;
                Tag::ByteArray(n)
            }
            8 => Tag::String(self.string()?),
            9 => {
                let inner = self.u8()?;
                let n = self.len()?;
                let mut items = Vec::with_capacity(n.min(1024));
                for _ in 0..n {
                    items.push(self.payload(inner, depth + 1)?);
                }
                Tag::List(items)
            }
            10 => {
                let mut map = HashMap::new();
                loop {
                    let k = self.u8()?;
                    if k == 0 {
                        break;
                    }
                    let name = self.string()?;
                    map.insert(name, self.payload(k, depth + 1)?);
                }
                Tag::Compound(map)
            }
            11 => {
                let n = self.len()?;
                self.take(n.checked_mul(4).ok_or_else(|| anyhow::anyhow!("NBT invalide"))?)?;
                Tag::IntArray(n)
            }
            12 => {
                let n = self.len()?;
                self.take(n.checked_mul(8).ok_or_else(|| anyhow::anyhow!("NBT invalide"))?)?;
                Tag::LongArray(n)
            }
            _ => bail!("Type NBT inconnu {kind}"),
        })
    }
}

/// Parses uncompressed NBT: a named root compound.
pub fn parse(data: &[u8]) -> Result<Tag> {
    let mut r = Reader { data, pos: 0 };
    let kind = r.u8()?;
    if kind != 10 {
        bail!("NBT sans compound racine");
    }
    r.string()?;
    r.payload(10, 0)
}

/// Parses gzip-compressed NBT (`level.dat`).
pub fn parse_gzip(data: &[u8]) -> Result<Tag> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(data).take(64 << 20).read_to_end(&mut out)?;
    parse(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_compound() {
        // { "": { "Data": { "LevelName": "Test", "GameType": 1 } } }
        let mut b = vec![10, 0, 0, 10, 0, 4];
        b.extend_from_slice(b"Data");
        b.extend_from_slice(&[8, 0, 9]);
        b.extend_from_slice(b"LevelName");
        b.extend_from_slice(&[0, 4]);
        b.extend_from_slice(b"Test");
        b.extend_from_slice(&[3, 0, 8]);
        b.extend_from_slice(b"GameType");
        b.extend_from_slice(&1i32.to_be_bytes());
        b.extend_from_slice(&[0, 0]);
        let t = parse(&b).unwrap();
        let data = t.get("Data").unwrap();
        assert_eq!(data.get("LevelName").unwrap().str(), Some("Test"));
        assert_eq!(data.get("GameType").unwrap().int(), Some(1));
    }

    #[test]
    fn truncated_is_error() {
        assert!(parse(&[10, 0, 0, 8, 0]).is_err());
    }
}
