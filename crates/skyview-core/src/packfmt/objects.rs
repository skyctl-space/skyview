//! Deep-sky object files (`SVOB`): one record per object plus a string table. Objects are kept in their own file because
//! their source has its own licence (OpenNGC is CC BY-SA 4.0).
//!
//! ```text
//! header (16 bytes)  "SVOB" u16 version u16 flags | u32 count | u32 strings_len
//! records            count x 28 bytes:
//!                    u32 ra_q | u32 dec_q | i16 mag_milli | u16 major (0.1') | u16 minor (0.1') | u16 pa (deg, 0xFFFF unknown)
//!                    | u8 type | u8 constellation (index into CONSTELLATIONS, 255 unknown) | u32 str_off | u16 str_len | u16 opacity (0 unknown) | u16 0
//! strings            UTF-8; a record's string is its identifiers and names joined by TAB: first the primary id
//!                    ("NGC 224"), then other ids ("M 31") and common names ("Andromeda Galaxy")
//! ```
use super::*;

pub const MAGIC: &[u8; 4] = b"SVOB";
pub const RECORD_LEN: usize = 28;
pub const MAX_STR: usize = 400;

/// The 88 IAU constellation abbreviations in alphabetical order; a record stores the index.
pub const CONSTELLATIONS: [&str; 88] = [
    "And", "Ant", "Aps", "Aqr", "Aql", "Ara", "Ari", "Aur", "Boo", "Cae", "Cam", "Cnc", "CVn",
    "CMa", "CMi", "Cap", "Car", "Cas", "Cen", "Cep", "Cet", "Cha", "Cir", "Col", "Com", "CrA",
    "CrB", "Crv", "Crt", "Cru", "Cyg", "Del", "Dor", "Dra", "Equ", "Eri", "For", "Gem", "Gru",
    "Her", "Hor", "Hya", "Hyi", "Ind", "Lac", "Leo", "LMi", "Lep", "Lib", "Lup", "Lyn", "Lyr",
    "Men", "Mic", "Mon", "Mus", "Nor", "Oct", "Oph", "Ori", "Pav", "Peg", "Per", "Phe", "Pic",
    "Psc", "PsA", "Pup", "Pyx", "Ret", "Sge", "Sgr", "Sco", "Scl", "Sct", "Ser", "Sex", "Tau",
    "Tel", "Tri", "TrA", "Tuc", "UMa", "UMi", "Vel", "Vir", "Vol", "Vul",
];
pub fn constellation_index(abbr: &str) -> u8 {
    CONSTELLATIONS
        .iter()
        .position(|c| c.eq_ignore_ascii_case(abbr))
        .map_or(255, |i| i as u8)
}

/// Object type codes (the `type` byte). Unknown codes read as `Other`.
pub mod kind {
    pub const OTHER: u8 = 0;
    pub const GALAXY: u8 = 1;
    pub const GALAXY_GROUP: u8 = 2; // pairs, triplets, groups
    pub const GLOBULAR: u8 = 3;
    pub const OPEN_CLUSTER: u8 = 4;
    pub const CLUSTER_NEBULA: u8 = 5;
    pub const PLANETARY_NEBULA: u8 = 6;
    pub const EMISSION_NEBULA: u8 = 7; // HII region, emission nebula
    pub const REFLECTION_NEBULA: u8 = 8;
    pub const DARK_NEBULA: u8 = 9;
    pub const NEBULA: u8 = 10;
    pub const SUPERNOVA_REMNANT: u8 = 11;
    pub const STARS: u8 = 12; // a star, double star, asterism, association
    pub const NOVA: u8 = 13;
    pub const MAX: u8 = 13;
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectRec {
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub mag: Option<f64>,
    /// arc-minutes
    pub major_arcmin: Option<f64>,
    pub minor_arcmin: Option<f64>,
    /// position angle of the major axis, degrees, north through east
    pub pa_deg: Option<f64>,
    pub kind: u8,
    pub constellation: Option<&'static str>,
    /// Opacity class of a dark nebula, 1 (lightest) to 6 (darkest) in Lynds' catalogue; `None` when unknown or not a dark nebula.
    /// Stored in the first of the record's two reserved 16-bit fields (0 = unknown), so a reader that ignores it still reads the file.
    pub opacity: Option<u8>,
    /// primary id first, then other ids and names
    pub names: Vec<String>,
}

pub fn parse(b: &[u8]) -> Result<Vec<ObjectRec>> {
    let mut c = Cursor::new(b, "objects file");
    check_head(&mut c, MAGIC, "objects file")?;
    let (count, slen) = (c.u32()? as usize, c.u32()? as usize);
    let rec_bytes = count
        .checked_mul(RECORD_LEN)
        .ok_or(PackError::Truncated("objects"))?;
    if rec_bytes
        .checked_add(slen)
        .is_none_or(|n| n > c.remaining())
    {
        return Err(PackError::Truncated("objects"));
    }
    let recs = c.take(rec_bytes)?;
    let strings = c.take(slen)?;
    let mut rc = Cursor::new(recs, "object records");
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let (ra, dec, mag) = (rc.u32()?, rc.u32()?, rc.i16()?);
        let (major, minor, pa, kind, con) = (rc.u16()?, rc.u16()?, rc.u16()?, rc.u8()?, rc.u8()?);
        let (off, len) = (rc.u32()? as usize, rc.u16()? as usize);
        let opacity = rc.u16()?;
        rc.take(2)?;
        let s = off
            .checked_add(len)
            .and_then(|e| strings.get(off..e))
            .unwrap_or(&[]);
        let names: Vec<String> = String::from_utf8_lossy(s)
            .split('\t')
            .map(|n| {
                n.chars()
                    .filter(|ch| !ch.is_control())
                    .take(MAX_STR)
                    .collect::<String>()
            })
            .filter(|n| !n.is_empty())
            .collect();
        if names.is_empty() {
            continue; // an object nobody can name or find: skipped
        }
        out.push(ObjectRec {
            ra_deg: ra_from_q(ra),
            dec_deg: dec_from_q(dec),
            mag: mag_from_milli(mag),
            major_arcmin: (major != 0).then(|| major as f64 / 10.0),
            minor_arcmin: (minor != 0).then(|| minor as f64 / 10.0),
            pa_deg: (pa < 360).then_some(pa as f64),
            kind: if kind > self::kind::MAX { 0 } else { kind },
            constellation: CONSTELLATIONS.get(con as usize).copied(),
            opacity: (1..=6).contains(&opacity).then_some(opacity as u8),
            names,
        });
    }
    Ok(out)
}

/// Deterministic writer: objects are sorted by (magnitude, primary id); unknown magnitudes last.
pub fn write(objs: &[ObjectRec]) -> Vec<u8> {
    let mut v: Vec<&ObjectRec> = objs.iter().filter(|o| !o.names.is_empty()).collect();
    v.sort_by(|a, b| {
        let ma = a.mag.map_or(i32::MAX, |m| mag_to_milli(m) as i32);
        let mb = b.mag.map_or(i32::MAX, |m| mag_to_milli(m) as i32);
        (ma, &a.names[0]).cmp(&(mb, &b.names[0]))
    });
    let mut recs = Vec::with_capacity(v.len() * RECORD_LEN);
    let mut strs: Vec<u8> = Vec::new();
    for o in &v {
        let mut s = o.names.join("\t");
        while s.len() > MAX_STR * 2 {
            s.pop();
        }
        let off = strs.len() as u32;
        strs.extend(s.as_bytes());
        recs.extend(ra_to_q(o.ra_deg).to_le_bytes());
        recs.extend(dec_to_q(o.dec_deg).to_le_bytes());
        recs.extend(o.mag.map_or(UNKNOWN_I16, mag_to_milli).to_le_bytes());
        let ten =
            |x: Option<f64>| x.map_or(0u16, |m| (m * 10.0).round().clamp(1.0, 65535.0) as u16);
        recs.extend(ten(o.major_arcmin).to_le_bytes());
        recs.extend(ten(o.minor_arcmin).to_le_bytes());
        recs.extend(
            o.pa_deg
                .map_or(0xFFFFu16, |p| p.rem_euclid(180.0).round() as u16)
                .to_le_bytes(),
        );
        recs.push(o.kind);
        recs.push(o.constellation.map_or(255, constellation_index));
        recs.extend(off.to_le_bytes());
        recs.extend((s.len() as u16).to_le_bytes());
        recs.extend(
            u16::from(o.opacity.filter(|q| (1..=6).contains(q)).unwrap_or(0)).to_le_bytes(),
        );
        recs.extend([0u8; 2]);
    }
    let mut o = Vec::new();
    put_head(&mut o, MAGIC);
    o.extend((v.len() as u32).to_le_bytes());
    o.extend((strs.len() as u32).to_le_bytes());
    o.extend(recs);
    o.extend(strs);
    o
}
