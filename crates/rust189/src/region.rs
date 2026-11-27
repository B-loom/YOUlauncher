//! Anvil region files (`region/r.X.Z.mca`): 32×32 chunks, each stored as compressed NBT.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::nbt::{self, Tag};

pub fn path(region_dir: &Path, cx: i32, cz: i32) -> PathBuf {
    region_dir.join(format!("r.{}.{}.mca", cx >> 5, cz >> 5))
}

fn index(cx: i32, cz: i32) -> usize {
    ((cx & 31) + (cz & 31) * 32) as usize
}

/// Raw entries of a region file: (compression type, compressed bytes) per chunk slot.
pub struct RegionFile {
    pub entries: Vec<Option<(u8, Vec<u8>)>>,
    pub timestamps: Vec<u32>,
}

impl RegionFile {
    pub fn empty() -> RegionFile {
        RegionFile { entries: vec![None; 1024], timestamps: vec![0; 1024] }
    }

    pub fn open(path: &Path) -> Result<RegionFile> {
        let data = match std::fs::read(path) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(RegionFile::empty()),
            Err(e) => return Err(e).with_context(|| format!("Lecture de {}", path.display())),
        };
        let mut r = RegionFile::empty();
        if data.len() < 8192 {
            return Ok(r);
        }
        for i in 0..1024 {
            let loc = u32::from_be_bytes(data[i * 4..i * 4 + 4].try_into()?);
            r.timestamps[i] = u32::from_be_bytes(data[4096 + i * 4..4096 + i * 4 + 4].try_into()?);
            let (offset, sectors) = ((loc >> 8) as usize * 4096, (loc & 0xff) as usize);
            if offset < 8192 || sectors == 0 || offset + 5 > data.len() {
                continue;
            }
            let len = u32::from_be_bytes(data[offset..offset + 4].try_into()?) as usize;
            if len < 1 || offset + 4 + len > data.len() {
                continue;
            }
            let kind = data[offset + 4];
            r.entries[i] = Some((kind, data[offset + 5..offset + 4 + len].to_vec()));
        }
        Ok(r)
    }

    pub fn read_chunk(&self, cx: i32, cz: i32) -> Result<Option<Tag>> {
        let Some((kind, bytes)) = &self.entries[index(cx, cz)] else { return Ok(None) };
        let mut out = Vec::new();
        match kind {
            1 => flate2::read::GzDecoder::new(&bytes[..]).take(64 << 20).read_to_end(&mut out)?,
            2 => flate2::read::ZlibDecoder::new(&bytes[..]).take(64 << 20).read_to_end(&mut out)?,
            _ => bail!("Compression de chunk inconnue ({kind})"),
        };
        Ok(Some(nbt::parse(&out)?))
    }

    pub fn write_chunk(&mut self, cx: i32, cz: i32, tag: &Tag, now: u32) -> Result<()> {
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(&nbt::write(tag))?;
        let i = index(cx, cz);
        self.entries[i] = Some((2, e.finish()?));
        self.timestamps[i] = now;
        Ok(())
    }

    /// Writes the whole file (atomically: temporary file, then rename).
    pub fn save(&self, path: &Path) -> Result<()> {
        let mut header = vec![0u8; 8192];
        let mut body = Vec::new();
        let mut sector = 2usize;
        for i in 0..1024 {
            let Some((kind, bytes)) = &self.entries[i] else { continue };
            let len = bytes.len() + 1;
            let sectors = (len + 4).div_ceil(4096);
            if sectors > 255 {
                bail!("Chunk trop volumineux pour le format Anvil");
            }
            let loc = ((sector as u32) << 8) | sectors as u32;
            header[i * 4..i * 4 + 4].copy_from_slice(&loc.to_be_bytes());
            header[4096 + i * 4..4096 + i * 4 + 4].copy_from_slice(&self.timestamps[i].to_be_bytes());
            body.extend_from_slice(&(len as u32).to_be_bytes());
            body.push(*kind);
            body.extend_from_slice(bytes);
            body.resize((sector - 2 + sectors) * 4096, 0);
            sector += sectors;
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("mca.tmp");
        {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&header)?;
            f.write_all(&body)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_reopen() {
        let dir = std::env::temp_dir().join(format!("yl189-region-{}", std::process::id()));
        let p = path(&dir, -1, 33);
        let mut r = RegionFile::empty();
        let t = nbt::compound(vec![("Level", nbt::compound(vec![("xPos", Tag::Int(-1)), ("zPos", Tag::Int(33))]))]);
        r.write_chunk(-1, 33, &t, 5).unwrap();
        r.save(&p).unwrap();
        let back = RegionFile::open(&p).unwrap();
        assert_eq!(back.read_chunk(-1, 33).unwrap().unwrap(), t);
        assert!(back.read_chunk(0, 32).unwrap().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
