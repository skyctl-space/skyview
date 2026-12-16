//! Star layer files (`SVST`): stars of one magnitude band, sliced into HEALPix NESTED tiles, with a tile directory so a client
//! can fetch the whole file or only the tiles it looks at (HTTP range request).
//!
//! ```text
//! header (32 bytes)   "SVST" u16 version u16 flags | u8 order u8 layer u16 0 | i16 mag_lo i16 mag_hi (milli-mag, lo <= m < hi)
//!                     | u32 star_count u32 tile_count | u32 0 u32 0
//! directory           (tile_count) x 12 bytes: u32 first_star | u16 cap_ra u16 cap_dec u16 cap_radius u16 0
//! records             star_count x 16 bytes: u32 ra_q u32 dec_q i16 mag_milli i16 bv_centi u32 id
//! ```
//! Stars are sorted by (tile, magnitude, id). Tile `i` holds records `first_star[i] .. first_star[i+1]` (the last tile ends
//! at `star_count`). The cap is a circle (centre in 16-bit fixed point, radius in 0.01 degrees, rounded up) that contains all
//! the tile's stars, so a reader selects tiles without any HEALPix maths.
use super::*;

pub const MAGIC: &[u8; 4] = b"SVST";
pub const HEADER_LEN: usize = 32;
pub const DIR_ENTRY_LEN: usize = 12;
pub const RECORD_LEN: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct RawStar {
    pub id: u32,
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub mag: f64,
    pub bv: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StarHeader {
    pub order: u8,
    pub layer: u8,
    pub mag_lo_milli: i16,
    pub mag_hi_milli: i16,
    pub star_count: u32,
    pub tile_count: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileEntry {
    pub first: u32,
    pub cap_ra: u16,
    pub cap_dec: u16,
    pub cap_r: u16,
}
#[derive(Clone, Debug)]
pub struct StarFile {
    pub header: StarHeader,
    pub dir: Vec<TileEntry>,
    pub stars: Vec<RawStar>,
}

/// Bytes needed to read the header and the directory of a file of this order (what a range request fetches first).
pub fn prefix_len(order: u8) -> usize {
    HEADER_LEN + DIR_ENTRY_LEN * super::healpix::npix(order.min(super::healpix::MAX_ORDER)) as usize
}

/// Parse the header and directory from the start of a file (the whole file or just `prefix_len(order)` bytes).
pub fn parse_prefix(b: &[u8]) -> Result<(StarHeader, Vec<TileEntry>)> {
    let mut c = Cursor::new(b, "star file");
    check_head(&mut c, MAGIC, "star file")?;
    let order = c.u8()?;
    let layer = c.u8()?;
    let _ = c.u16()?;
    let (mag_lo_milli, mag_hi_milli) = (c.i16()?, c.i16()?);
    let (star_count, tile_count) = (c.u32()?, c.u32()?);
    c.take(8)?;
    if order > healpix::MAX_ORDER {
        return Err(PackError::Invalid(format!("star order {order}")));
    }
    if tile_count != healpix::npix(order) {
        return Err(PackError::Invalid(
            "tile count does not match the order".into(),
        ));
    }
    // the allocation below is bounded by the input length
    if (tile_count as usize)
        .checked_mul(DIR_ENTRY_LEN)
        .is_none_or(|n| n > c.remaining())
    {
        return Err(PackError::Truncated("star directory"));
    }
    let mut dir = Vec::with_capacity(tile_count as usize);
    let mut prev = 0u32;
    for _ in 0..tile_count {
        let first = c.u32()?;
        let (cap_ra, cap_dec, cap_r) = (c.u16()?, c.u16()?, c.u16()?);
        c.u16()?;
        if first < prev || first > star_count {
            return Err(PackError::Invalid("tile directory not increasing".into()));
        }
        prev = first;
        dir.push(TileEntry {
            first,
            cap_ra,
            cap_dec,
            cap_r,
        });
    }
    Ok((
        StarHeader {
            order,
            layer,
            mag_lo_milli,
            mag_hi_milli,
            star_count,
            tile_count,
        },
        dir,
    ))
}

fn parse_records(b: &[u8], out: &mut Vec<RawStar>) -> Result<()> {
    let mut c = Cursor::new(b, "star records");
    while c.remaining() >= RECORD_LEN {
        let (ra, dec, mag, bv, id) = (c.u32()?, c.u32()?, c.i16()?, c.i16()?, c.u32()?);
        let Some(mag) = mag_from_milli(mag) else {
            continue;
        };
        out.push(RawStar {
            id,
            ra_deg: ra_from_q(ra),
            dec_deg: dec_from_q(dec),
            mag,
            bv: (bv != UNKNOWN_I16).then(|| bv as f64 / 100.0),
        });
    }
    Ok(())
}

/// The records of one tile, from the bytes of exactly that tile (a range response).
pub fn parse_tile(b: &[u8]) -> Result<Vec<RawStar>> {
    let mut v = Vec::with_capacity(b.len() / RECORD_LEN);
    parse_records(b, &mut v)?;
    Ok(v)
}

/// Byte range `[start, end)` of tile `i` inside the file, or `None` for a tile that does not exist.
pub fn tile_range(h: &StarHeader, dir: &[TileEntry], i: usize) -> Option<(usize, usize)> {
    let first = dir.get(i)?.first;
    let next = dir.get(i + 1).map_or(h.star_count, |t| t.first);
    let base = HEADER_LEN + DIR_ENTRY_LEN * h.tile_count as usize;
    Some((
        base + first as usize * RECORD_LEN,
        base + next as usize * RECORD_LEN,
    ))
}

pub fn parse(b: &[u8]) -> Result<StarFile> {
    let (header, dir) = parse_prefix(b)?;
    let base = HEADER_LEN + DIR_ENTRY_LEN * header.tile_count as usize;
    let need = (header.star_count as usize)
        .checked_mul(RECORD_LEN)
        .and_then(|n| n.checked_add(base))
        .ok_or(PackError::Truncated("star records"))?;
    if b.len() < need {
        return Err(PackError::Truncated("star records"));
    }
    let mut stars = Vec::with_capacity(header.star_count as usize);
    parse_records(&b[base..need], &mut stars)?;
    Ok(StarFile { header, dir, stars })
}

fn unit(ra: f64, dec: f64) -> [f64; 3] {
    let (r, d) = (ra.to_radians(), dec.to_radians());
    [d.cos() * r.cos(), d.cos() * r.sin(), d.sin()]
}
/// Angular separation in degrees.
pub fn sep_deg(ra1: f64, d1: f64, ra2: f64, d2: f64) -> f64 {
    let (a, b) = (unit(ra1, d1), unit(ra2, d2));
    let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
    // atan2 form: accurate for tiny angles as well
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let cn = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
    cn.atan2(dot).to_degrees()
}

impl TileEntry {
    pub fn centre(&self) -> (f64, f64) {
        (
            self.cap_ra as f64 / 65536.0 * 360.0,
            self.cap_dec as f64 / 65535.0 * 180.0 - 90.0,
        )
    }
    pub fn radius_deg(&self) -> f64 {
        self.cap_r as f64 / 100.0
    }
}

/// Tiles (by index) that may hold stars within `radius_deg` of the point; empty tiles are never returned.
pub fn tiles_in_cap(
    h: &StarHeader,
    dir: &[TileEntry],
    ra: f64,
    dec: f64,
    radius_deg: f64,
) -> Vec<u32> {
    let mut out = Vec::new();
    for (i, t) in dir.iter().enumerate() {
        let next = dir.get(i + 1).map_or(h.star_count, |n| n.first);
        if next <= t.first {
            continue;
        }
        let (cr, cd) = t.centre();
        if sep_deg(ra, dec, cr, cd) <= radius_deg + t.radius_deg() {
            out.push(i as u32);
        }
    }
    out
}

/// Write a star file. Deterministic: sorted by (tile, magnitude, id); the same input gives the same bytes.
pub fn write(stars: &[RawStar], order: u8, layer: u8, mag_lo: f64, mag_hi: f64) -> Vec<u8> {
    let order = order.min(healpix::MAX_ORDER);
    let n_tiles = healpix::npix(order) as usize;
    struct Q {
        tile: u32,
        ra: u32,
        dec: u32,
        mag: i16,
        bv: i16,
        id: u32,
    }
    let mut q: Vec<Q> = stars
        .iter()
        .map(|s| {
            let (ra, dec) = (ra_to_q(s.ra_deg), dec_to_q(s.dec_deg));
            Q {
                tile: healpix::ang2pix_nest(order, ra_from_q(ra), dec_from_q(dec)),
                ra,
                dec,
                mag: mag_to_milli(s.mag),
                bv: s.bv.map_or(UNKNOWN_I16, |b| {
                    (b * 100.0).round().clamp(-3000.0, 3000.0) as i16
                }),
                id: s.id,
            }
        })
        .collect();
    q.sort_by_key(|s| (s.tile, s.mag, s.id, s.ra, s.dec));
    let mut o = Vec::with_capacity(HEADER_LEN + n_tiles * DIR_ENTRY_LEN + q.len() * RECORD_LEN);
    put_head(&mut o, MAGIC);
    o.push(order);
    o.push(layer);
    o.extend(0u16.to_le_bytes());
    o.extend(mag_to_milli(mag_lo).to_le_bytes());
    o.extend(mag_to_milli(mag_hi).to_le_bytes());
    o.extend((q.len() as u32).to_le_bytes());
    o.extend((n_tiles as u32).to_le_bytes());
    o.extend([0u8; 8]);
    let mut first = 0usize;
    for t in 0..n_tiles {
        let end = first
            + q[first..]
                .iter()
                .take_while(|s| s.tile as usize == t)
                .count();
        let tile = &q[first..end];
        let (cra, cdec, cr) = if tile.is_empty() {
            (0u16, 0u16, 0u16)
        } else {
            let mut v = [0.0f64; 3];
            for s in tile {
                let u = unit(ra_from_q(s.ra), dec_from_q(s.dec));
                v[0] += u[0];
                v[1] += u[1];
                v[2] += u[2];
            }
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
            let ra = v[1].atan2(v[0]).to_degrees().rem_euclid(360.0);
            let dec = (v[2] / n).clamp(-1.0, 1.0).asin().to_degrees();
            let cra = ((ra / 360.0 * 65536.0).round() as u32 % 65536) as u16;
            let cdec = ((dec + 90.0) / 180.0 * 65535.0).round() as u16;
            let e = TileEntry {
                first: 0,
                cap_ra: cra,
                cap_dec: cdec,
                cap_r: 0,
            };
            let (c0, c1) = e.centre();
            let r = tile
                .iter()
                .map(|s| sep_deg(c0, c1, ra_from_q(s.ra), dec_from_q(s.dec)))
                .fold(0.0f64, f64::max);
            (cra, cdec, ((r * 100.0).ceil() + 1.0).min(65535.0) as u16)
        };
        o.extend((first as u32).to_le_bytes());
        o.extend(cra.to_le_bytes());
        o.extend(cdec.to_le_bytes());
        o.extend(cr.to_le_bytes());
        o.extend(0u16.to_le_bytes());
        first = end;
    }
    for s in &q {
        o.extend(s.ra.to_le_bytes());
        o.extend(s.dec.to_le_bytes());
        o.extend(s.mag.to_le_bytes());
        o.extend(s.bv.to_le_bytes());
        o.extend(s.id.to_le_bytes());
    }
    o
}
