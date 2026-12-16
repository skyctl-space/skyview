//! Constellation figures and boundaries (`SVLN`), as data with its own source and licence. Vertices are sky positions
//! (not star ids), so the file does not depend on a star catalogue.
//!
//! ```text
//! header (16 bytes)  "SVLN" u16 version u16 flags | u32 constellation_count | u32 0
//! per constellation  [u8;3] abbreviation | u8 name_len | name UTF-8 | u32 label_ra_q | u32 label_dec_q
//!                    | u16 n_lines  then per line:   u16 n_points, n_points x (u32 ra_q, u32 dec_q)
//!                    | u16 n_bounds then per polygon: u16 n_points, n_points x (u32 ra_q, u32 dec_q)   (closed implicitly)
//! ```
use super::*;

pub const MAGIC: &[u8; 4] = b"SVLN";

#[derive(Clone, Debug, PartialEq)]
pub struct Constellation {
    pub abbr: String,
    pub name: String,
    pub label: (f64, f64),
    /// polylines of the stick figure, (ra, dec) degrees
    pub lines: Vec<Vec<(f64, f64)>>,
    /// boundary polygons, (ra, dec) degrees
    pub bounds: Vec<Vec<(f64, f64)>>,
}

fn read_points(c: &mut Cursor) -> Result<Vec<Vec<(f64, f64)>>> {
    let n = c.u16()? as usize;
    let mut out = Vec::new();
    for _ in 0..n {
        let k = c.u16()? as usize;
        // bound the allocation by what is left
        if k.checked_mul(8).is_none_or(|b| b > c.remaining()) {
            return Err(PackError::Truncated("constellation points"));
        }
        let mut p = Vec::with_capacity(k);
        for _ in 0..k {
            let (ra, dec) = (c.u32()?, c.u32()?);
            p.push((ra_from_q(ra), dec_from_q(dec)));
        }
        out.push(p);
    }
    Ok(out)
}
fn clean(s: &[u8], max: usize) -> String {
    String::from_utf8_lossy(s)
        .chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect()
}

pub fn parse(b: &[u8]) -> Result<Vec<Constellation>> {
    let mut c = Cursor::new(b, "lines file");
    check_head(&mut c, MAGIC, "lines file")?;
    let n = c.u32()? as usize;
    c.u32()?;
    if n > c.remaining() / 15 {
        return Err(PackError::Truncated("constellations"));
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let abbr = clean(c.take(3)?, 3);
        let nl = c.u8()? as usize;
        let name = clean(c.take(nl)?, 64);
        let label = (ra_from_q(c.u32()?), dec_from_q(c.u32()?));
        let lines = read_points(&mut c)?;
        let bounds = read_points(&mut c)?;
        out.push(Constellation {
            abbr,
            name,
            label,
            lines,
            bounds,
        });
    }
    Ok(out)
}

pub fn write(cons: &[Constellation]) -> Vec<u8> {
    let mut v: Vec<&Constellation> = cons.iter().collect();
    v.sort_by(|a, b| a.abbr.cmp(&b.abbr));
    let mut o = Vec::new();
    put_head(&mut o, MAGIC);
    o.extend((v.len() as u32).to_le_bytes());
    o.extend(0u32.to_le_bytes());
    let pts = |o: &mut Vec<u8>, set: &[Vec<(f64, f64)>]| {
        o.extend((set.len() as u16).to_le_bytes());
        for l in set {
            o.extend((l.len() as u16).to_le_bytes());
            for &(ra, dec) in l {
                o.extend(ra_to_q(ra).to_le_bytes());
                o.extend(dec_to_q(dec).to_le_bytes());
            }
        }
    };
    for c in v {
        let mut ab = [b' '; 3];
        for (i, ch) in c.abbr.bytes().take(3).enumerate() {
            ab[i] = ch;
        }
        o.extend(ab);
        let mut nl = c.name.len().min(64);
        while !c.name.is_char_boundary(nl) {
            nl -= 1;
        }
        o.push(nl as u8);
        o.extend(&c.name.as_bytes()[..nl]);
        o.extend(ra_to_q(c.label.0).to_le_bytes());
        o.extend(dec_to_q(c.label.1).to_le_bytes());
        pts(&mut o, &c.lines);
        pts(&mut o, &c.bounds);
    }
    o
}
