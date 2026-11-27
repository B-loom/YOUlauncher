//! NBT (Named Binary Tag), read and write: the format of `level.dat` and of chunks in region
//! files. Sizes and depth are bounded so a damaged file cannot exhaust memory.

use std::io::{Read, Write};

use anyhow::{bail, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    /// Element type id, elements.
    List(u8, Vec<Tag>),
    /// Insertion order kept, so files we rewrite stay close to the original.
    Compound(Vec<(String, Tag)>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl Tag {
    pub fn id(&self) -> u8 {
        match self {
            Tag::End => 0,
            Tag::Byte(_) => 1,
            Tag::Short(_) => 2,
            Tag::Int(_) => 3,
            Tag::Long(_) => 4,
            Tag::Float(_) => 5,
            Tag::Double(_) => 6,
            Tag::ByteArray(_) => 7,
            Tag::String(_) => 8,
            Tag::List(..) => 9,
            Tag::Compound(_) => 10,
            Tag::IntArray(_) => 11,
            Tag::LongArray(_) => 12,
        }
    }
    pub fn get(&self, key: &str) -> Option<&Tag> {
        match self {
            Tag::Compound(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Tag> {
        match self {
            Tag::Compound(m) => m.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    /// Sets (or adds) a key of a compound.
    pub fn set(&mut self, key: &str, value: Tag) {
        if let Tag::Compound(m) = self {
            match m.iter_mut().find(|(k, _)| k == key) {
                Some((_, v)) => *v = value,
                None => m.push((key.to_string(), value)),
            }
        }
    }
    pub fn num(&self) -> Option<f64> {
        Some(match *self {
            Tag::Byte(v) => v as f64,
            Tag::Short(v) => v as f64,
            Tag::Int(v) => v as f64,
            Tag::Long(v) => v as f64,
            Tag::Float(v) => v as f64,
            Tag::Double(v) => v,
            _ => return None,
        })
    }
    pub fn int(&self) -> Option<i64> {
        self.num().map(|v| v as i64)
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Tag::String(s) => Some(s),
            _ => None,
        }
    }
    pub fn bytes(&self) -> Option<&[u8]> {
        match self {
            Tag::ByteArray(b) => Some(b),
            _ => None,
        }
    }
    pub fn list(&self) -> Option<&[Tag]> {
        match self {
            Tag::List(_, l) => Some(l),
            _ => None,
        }
    }
}

const MAX_DEPTH: u32 = 64;
const MAX_LEN: usize = 1 << 24;

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.data.len() - self.pos {
            bail!("NBT tronqué");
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
            bail!("NBT trop profond");
        }
        Ok(match kind {
            0 => Tag::End,
            1 => Tag::Byte(self.u8()? as i8),
            2 => Tag::Short(self.i16()?),
            3 => Tag::Int(self.i32()?),
            4 => Tag::Long(self.i64()?),
            5 => Tag::Float(f32::from_bits(self.i32()? as u32)),
            6 => Tag::Double(f64::from_bits(self.i64()? as u64)),
            7 => {
                let n = self.len()?;
                Tag::ByteArray(self.take(n)?.to_vec())
            }
            8 => Tag::String(self.string()?),
            9 => {
                let elem = self.u8()?;
                let n = self.len()?;
                let mut v = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    v.push(self.payload(elem, depth + 1)?);
                }
                Tag::List(elem, v)
            }
            10 => {
                let mut m = Vec::new();
                loop {
                    let k = self.u8()?;
                    if k == 0 {
                        break;
                    }
                    let name = self.string()?;
                    m.push((name, self.payload(k, depth + 1)?));
                }
                Tag::Compound(m)
            }
            11 => {
                let n = self.len()?;
                let mut v = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    v.push(self.i32()?);
                }
                Tag::IntArray(v)
            }
            12 => {
                let n = self.len()?;
                let mut v = Vec::with_capacity(n.min(4096));
                for _ in 0..n {
                    v.push(self.i64()?);
                }
                Tag::LongArray(v)
            }
            _ => bail!("Type NBT inconnu {kind}"),
        })
    }
}

/// Parses uncompressed NBT with a named root compound.
pub fn parse(data: &[u8]) -> Result<Tag> {
    let mut r = Reader { data, pos: 0 };
    if r.u8()? != 10 {
        bail!("NBT sans compound racine");
    }
    r.string()?;
    r.payload(10, 0)
}

pub fn parse_gzip(data: &[u8]) -> Result<Tag> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(data).take(64 << 20).read_to_end(&mut out)?;
    parse(&out)
}

fn write_string(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    let n = b.len().min(u16::MAX as usize);
    out.extend_from_slice(&(n as u16).to_be_bytes());
    out.extend_from_slice(&b[..n]);
}

fn write_payload(out: &mut Vec<u8>, t: &Tag) {
    match t {
        Tag::End => {}
        Tag::Byte(v) => out.push(*v as u8),
        Tag::Short(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Float(v) => out.extend_from_slice(&v.to_bits().to_be_bytes()),
        Tag::Double(v) => out.extend_from_slice(&v.to_bits().to_be_bytes()),
        Tag::ByteArray(b) => {
            out.extend_from_slice(&(b.len() as i32).to_be_bytes());
            out.extend_from_slice(b);
        }
        Tag::String(s) => write_string(out, s),
        Tag::List(elem, l) => {
            let elem = l.first().map(Tag::id).unwrap_or(*elem);
            out.push(elem);
            out.extend_from_slice(&(l.len() as i32).to_be_bytes());
            for e in l {
                write_payload(out, e);
            }
        }
        Tag::Compound(m) => {
            for (k, v) in m {
                out.push(v.id());
                write_string(out, k);
                write_payload(out, v);
            }
            out.push(0);
        }
        Tag::IntArray(v) => {
            out.extend_from_slice(&(v.len() as i32).to_be_bytes());
            for x in v {
                out.extend_from_slice(&x.to_be_bytes());
            }
        }
        Tag::LongArray(v) => {
            out.extend_from_slice(&(v.len() as i32).to_be_bytes());
            for x in v {
                out.extend_from_slice(&x.to_be_bytes());
            }
        }
    }
}

/// Serialises a root compound with an empty name.
pub fn write(root: &Tag) -> Vec<u8> {
    let mut out = vec![10];
    write_string(&mut out, "");
    write_payload(&mut out, root);
    out
}

pub fn write_gzip(root: &Tag) -> Result<Vec<u8>> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(&write(root))?;
    Ok(e.finish()?)
}

/// Shorthand to build compounds.
pub fn compound(items: Vec<(&str, Tag)>) -> Tag {
    Tag::Compound(items.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let t = compound(vec![
            ("a", Tag::Byte(-3)),
            ("b", Tag::ByteArray(vec![1, 2, 3])),
            ("c", Tag::List(10, vec![compound(vec![("x", Tag::Double(1.5))])])),
            ("d", Tag::IntArray(vec![7, -8])),
            ("e", Tag::String("é".into())),
        ]);
        assert_eq!(parse(&write(&t)).unwrap(), t);
        assert_eq!(parse_gzip(&write_gzip(&t).unwrap()).unwrap(), t);
    }
}
