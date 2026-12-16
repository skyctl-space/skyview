//! Tile files (`SVTL`): the offline all-sky picture, HiPS style: pixels of the HEALPix NESTED scheme, each with a small picture
//! (a "tile"), at the orders from `order_min` to `order_max`. Kept in files of their own because the pictures have their own
//! licence (DSS2 colour through the CDS is ODbL-1.0 with the STScI acknowledgement). Several files can make one survey (a coarse
//! one that is loaded first and a finer one after the first frame); a reader looks a tile up in each. Documented in
//! `docs/pack-format.md`, section 8a.
//!
//! ```text
//! header (20 bytes)  "SVTL" u16 version u16 flags | u8 order_min u8 order_max u16 tile_w | u32 count | u32 reserved (0)
//! records            count x 16 bytes: u8 order | u8 format (1 = WebP) | u16 reserved | u32 npix | u32 data_off | u32 data_len
//! data               the encoded tiles, one after the other
//! ```
//! A tile is `tile_w x tile_w` pixels, RGB. Pixel (column, row) is the finer pixel of order `order + log2(tile_w)` at the face
//! coordinates (`iy` = column, `ix` = row) inside the tile, so a picture is the HEALPix pixel seen through the continuous map of
//! `healpix::pix_point` with `u` running down the rows and `v` along the columns (checked against the tile the CDS serves for
//! M 42 and Saiph).
use super::*;
use std::collections::HashMap;

pub const MAGIC: &[u8; 4] = b"SVTL";
pub const RECORD_LEN: usize = 16;
pub const MAX_TILES: usize = 400_000;
pub const MAX_BLOB: usize = 2 << 20;
pub const MAX_TILE_W: u16 = 1024;
pub mod format {
    pub const WEBP: u8 = 1;
}

#[derive(Clone, Debug, Default)]
pub struct TileFile {
    pub order_min: u8,
    pub order_max: u8,
    pub tile_w: u16,
    /// the pictures are light to add over the base (luminance, black where nothing is), not pictures that replace it
    pub overlay: bool,
    /// (order, npix) -> (offset, length) in `data`
    index: HashMap<(u8, u32), (u32, u32)>,
    data: Vec<u8>,
}
impl TileFile {
    pub fn len(&self) -> usize {
        self.index.len()
    }
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
    /// The encoded picture of a tile, if this file has it.
    pub fn tile(&self, order: u8, npix: u32) -> Option<&[u8]> {
        let &(o, l) = self.index.get(&(order, npix))?;
        self.data
            .get(o as usize..(o as usize).checked_add(l as usize)?)
    }
}

pub fn parse(b: &[u8]) -> Result<TileFile> {
    let mut c = Cursor::new(b, "tiles file");
    check_head(&mut c, MAGIC, "tiles file")?;
    let (omin, omax) = (c.u8()?, c.u8()?);
    let w = c.u16()?;
    let count = c.u32()? as usize;
    let kind = c.u32()?;
    if omin > omax
        || omax as u32 > crate::healpix::MAX_ORDER
        || w == 0
        || w > MAX_TILE_W
        || !w.is_power_of_two()
    {
        return Err(PackError::Invalid("tiles header".into()));
    }
    if count > MAX_TILES {
        return Err(PackError::Invalid(format!("{count} tiles")));
    }
    let rec_bytes = count
        .checked_mul(RECORD_LEN)
        .ok_or(PackError::Truncated("tiles"))?;
    let recs = c.take(rec_bytes)?;
    let data = c.take(c.remaining())?;
    let mut rc = Cursor::new(recs, "tile records");
    let mut index = HashMap::with_capacity(count);
    for _ in 0..count {
        let (order, fmt, _r) = (rc.u8()?, rc.u8()?, rc.u16()?);
        let (npix, off, len) = (rc.u32()?, rc.u32()?, rc.u32()?);
        if order < omin
            || order > omax
            || npix as u64 >= crate::healpix::npix(order as u32)
            || fmt != format::WEBP
        {
            return Err(PackError::Invalid("tile record".into()));
        }
        if len == 0
            || len as usize > MAX_BLOB
            || (off as usize)
                .checked_add(len as usize)
                .is_none_or(|e| e > data.len())
        {
            return Err(PackError::Invalid("tile data range".into()));
        }
        if index.insert((order, npix), (off, len)).is_some() {
            return Err(PackError::Invalid("duplicate tile".into()));
        }
    }
    Ok(TileFile {
        order_min: omin,
        order_max: omax,
        tile_w: w,
        overlay: kind & 1 == 1,
        index,
        data: data.to_vec(),
    })
}

/// Build a tile file (the packer and tests): `tiles` are (order, npix, encoded WebP).
pub fn write(order_min: u8, order_max: u8, tile_w: u16, tiles: &[(u8, u32, Vec<u8>)]) -> Vec<u8> {
    write_kind(order_min, order_max, tile_w, tiles, false)
}
/// As `write`; `overlay` marks a file of light to add (bit 0 of the header's last word).
pub fn write_kind(
    order_min: u8,
    order_max: u8,
    tile_w: u16,
    tiles: &[(u8, u32, Vec<u8>)],
    overlay: bool,
) -> Vec<u8> {
    let mut o = Vec::new();
    put_head(&mut o, MAGIC);
    o.push(order_min);
    o.push(order_max);
    o.extend_from_slice(&tile_w.to_le_bytes());
    o.extend_from_slice(&(tiles.len() as u32).to_le_bytes());
    o.extend_from_slice(&u32::from(overlay).to_le_bytes());
    let mut off = 0u32;
    for (order, npix, d) in tiles {
        o.push(*order);
        o.push(format::WEBP);
        o.extend_from_slice(&0u16.to_le_bytes());
        o.extend_from_slice(&npix.to_le_bytes());
        o.extend_from_slice(&off.to_le_bytes());
        o.extend_from_slice(&(d.len() as u32).to_le_bytes());
        off += d.len() as u32;
    }
    for (_, _, d) in tiles {
        o.extend_from_slice(d);
    }
    o
}
