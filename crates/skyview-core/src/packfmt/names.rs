//! Proper names of stars (`SVNM`), a separate file so the names carry their own source and licence.
//!
//! ```text
//! header (16 bytes)  "SVNM" u16 version u16 flags | u32 count | u32 0
//! entries            u32 star_id | u8 kind (0 proper name, 1 Bayer, 2 Flamsteed, other: ignored) | u8 len | len bytes UTF-8
//! ```
use super::*;

pub const MAGIC: &[u8; 4] = b"SVNM";
pub const MAX_LEN: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StarName {
    pub star_id: u32,
    pub kind: u8,
    pub name: String,
}

pub fn parse(b: &[u8]) -> Result<Vec<StarName>> {
    let mut c = Cursor::new(b, "names file");
    check_head(&mut c, MAGIC, "names file")?;
    let n = c.u32()? as usize;
    c.u32()?;
    // every entry takes at least 6 bytes: a count the input cannot hold is refused before allocating
    if n > c.remaining() / 6 {
        return Err(PackError::Truncated("names"));
    }
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let (star_id, kind, len) = (c.u32()?, c.u8()?, c.u8()? as usize);
        let s = c.take(len)?;
        // text from a file: lossy UTF-8, control characters dropped, length capped
        let name: String = String::from_utf8_lossy(s)
            .chars()
            .filter(|ch| !ch.is_control())
            .take(MAX_LEN)
            .collect();
        if !name.is_empty() {
            v.push(StarName {
                star_id,
                kind,
                name,
            });
        }
    }
    Ok(v)
}

pub fn write(names: &[StarName]) -> Vec<u8> {
    let mut v: Vec<&StarName> = names.iter().collect();
    v.sort_by(|a, b| (a.star_id, a.kind, &a.name).cmp(&(b.star_id, b.kind, &b.name)));
    let mut o = Vec::new();
    put_head(&mut o, MAGIC);
    o.extend((v.len() as u32).to_le_bytes());
    o.extend(0u32.to_le_bytes());
    for n in v {
        let bytes = n.name.as_bytes();
        let mut len = bytes.len().min(MAX_LEN);
        while !n.name.is_char_boundary(len) {
            len -= 1;
        }
        o.extend(n.star_id.to_le_bytes());
        o.push(n.kind);
        o.push(len as u8);
        o.extend(&bytes[..len]);
    }
    o
}
