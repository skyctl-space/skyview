//! The skyview pack format (v1), documented in `docs/pack-format.md`: a `manifest.json` plus little-endian binary files
//! (stars in HEALPix tiles and magnitude layers, objects, names, constellation lines and boundaries).
//!
//! Everything here is pure and total: a reader returns `Err` on bad input, never panics, never allocates more than the input
//! length justifies, and every coordinate it returns is in range by construction (angles are quantised integers).
use std::fmt;

pub mod healpix;
pub mod images;
pub mod index;
pub mod lines;
pub mod manifest;
pub mod names;
pub mod objects;
pub mod reader;
pub mod stars;
pub mod tiles;

pub use index::{IndexEntry, PackIndex, PackVersion};
pub use manifest::{FileEntry, Manifest, Source};
pub use reader::{FileRequest, PackReader, SkyData};

pub const FORMAT: &str = "skyview-pack";
pub const FORMAT_VERSION: u16 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    Truncated(&'static str),
    BadMagic(&'static str),
    Unsupported(String),
    Invalid(String),
    Checksum(String),
}
impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::Truncated(w) => write!(f, "truncated {w}"),
            PackError::BadMagic(w) => write!(f, "not a {w} file"),
            PackError::Unsupported(s) => write!(f, "unsupported: {s}"),
            PackError::Invalid(s) => write!(f, "invalid: {s}"),
            PackError::Checksum(p) => write!(f, "checksum mismatch: {p}"),
        }
    }
}
impl std::error::Error for PackError {}
pub type Result<T> = std::result::Result<T, PackError>;

// ---- angles: u32 fixed point ----
const TWO32: f64 = 4_294_967_296.0;

/// Right ascension in degrees -> u32 (0 .. 2^32 is 0 .. 360 degrees, wraps).
pub fn ra_to_q(deg: f64) -> u32 {
    if !deg.is_finite() {
        return 0;
    }
    ((deg.rem_euclid(360.0) / 360.0 * TWO32).round() as u64 % (1u64 << 32)) as u32
}
/// Always in `[0, 360)`.
pub fn ra_from_q(q: u32) -> f64 {
    q as f64 * 360.0 / TWO32
}
/// Declination in degrees -> u32 (0 .. 2^32-1 is -90 .. +90 degrees, clamped).
pub fn dec_to_q(deg: f64) -> u32 {
    if !deg.is_finite() {
        return u32::MAX / 2;
    }
    ((deg.clamp(-90.0, 90.0) + 90.0) / 180.0 * (u32::MAX as f64)).round() as u32
}
/// Always in `[-90, 90]`.
pub fn dec_from_q(q: u32) -> f64 {
    q as f64 / (u32::MAX as f64) * 180.0 - 90.0
}

/// Milli-magnitude i16 sentinel for "unknown".
pub const UNKNOWN_I16: i16 = i16::MIN;
pub fn mag_to_milli(m: f64) -> i16 {
    if !m.is_finite() {
        return UNKNOWN_I16;
    }
    (m * 1000.0).round().clamp(-32_000.0, 32_000.0) as i16
}
pub fn mag_from_milli(q: i16) -> Option<f64> {
    (q != UNKNOWN_I16).then(|| q as f64 / 1000.0)
}

/// A bounds-checked little-endian cursor: every read returns `Err(Truncated)` instead of panicking.
pub(crate) struct Cursor<'a> {
    b: &'a [u8],
    o: usize,
    what: &'static str,
}
impl<'a> Cursor<'a> {
    pub fn new(b: &'a [u8], what: &'static str) -> Self {
        Cursor { b, o: 0, what }
    }
    pub fn remaining(&self) -> usize {
        self.b.len() - self.o
    }
    pub fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .o
            .checked_add(n)
            .ok_or(PackError::Truncated(self.what))?;
        let s = self
            .b
            .get(self.o..end)
            .ok_or(PackError::Truncated(self.what))?;
        self.o = end;
        Ok(s)
    }
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    pub fn u16(&mut self) -> Result<u16> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    pub fn i16(&mut self) -> Result<i16> {
        Ok(self.u16()? as i16)
    }
    pub fn u32(&mut self) -> Result<u32> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
}

/// Read and check the common start of every binary file: 4 magic bytes, `u16` format version, `u16` flags.
pub(crate) fn check_head(c: &mut Cursor, magic: &[u8; 4], what: &'static str) -> Result<()> {
    if c.take(4).map_err(|_| PackError::BadMagic(what))? != magic {
        return Err(PackError::BadMagic(what));
    }
    let v = c.u16()?;
    if v != FORMAT_VERSION {
        return Err(PackError::Unsupported(format!("{what} version {v}")));
    }
    let _flags = c.u16()?;
    Ok(())
}
pub(crate) fn put_head(o: &mut Vec<u8>, magic: &[u8; 4]) {
    o.extend_from_slice(magic);
    o.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    o.extend_from_slice(&0u16.to_le_bytes());
}

/// Lower-case hex SHA-256.
pub fn sha256_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let d = Sha256::digest(b);
    let mut s = String::with_capacity(64);
    for x in d {
        s.push_str(&format!("{x:02x}"));
    }
    s
}

/// Spectral class 0..6 = O B A F G K M from the B-V colour index (a display hint, not a classification).
pub fn class_from_bv(bv: Option<f64>) -> u8 {
    match bv {
        None => 4,
        Some(b) if b < -0.25 => 0,
        Some(b) if b < 0.0 => 1,
        Some(b) if b < 0.30 => 2,
        Some(b) if b < 0.58 => 3,
        Some(b) if b < 0.81 => 4,
        Some(b) if b < 1.40 => 5,
        Some(_) => 6,
    }
}
