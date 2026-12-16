//! Image files (`SVIM`): small cutouts of the sky (a deep-sky object and its surroundings), each with the world coordinate system
//! (WCS) that places it at its true position, size and orientation. Kept in a file of their own because the pictures have their own
//! licence (DSS2 red is CC BY-NC-SA 4.0). Documented in `docs/pack-format.md`, section 8.
//!
//! ```text
//! header (16 bytes)  "SVIM" u16 version u16 flags | u32 count | u32 strings_len
//! records            count x 36 bytes:
//!                    u32 ra_q | u32 dec_q                  sky position of the image centre
//!                    u32 scale_uas                         scale at the centre, micro-arcseconds per pixel
//!                    i32 rot_e4                            rotation, 1e-4 degrees (counter-clockwise, north from image-up)
//!                    u16 width | u16 height                pixels
//!                    u32 data_off | u32 data_len           the encoded image, an offset into the data area
//!                    u32 str_off | u16 str_len             names, TAB separated, primary first
//!                    u8 format (1 = WebP) | u8 band (0 = red, 1 = blue, 2 = infrared, 3 = visual/other)
//! strings            UTF-8
//! data               the encoded images, one after the other
//! ```
//!
//! **The WCS.** The reference point is the centre of the image (`width / 2`, `height / 2` in pixel-edge coordinates, x to the right,
//! y downwards, the top-left corner is `(0, 0)`). The projection is gnomonic (TAN), east to the left when the rotation is 0 (the sky
//! as seen from inside). With `dx = x - width/2` (right) and `dy = height/2 - y` (up), `s` the scale in degrees and `r` the
//! rotation, the tangent-plane offsets in degrees (`xi` east, `eta` north) are
//! `xi = -s (cos r dx + sin r dy)`, `eta = s (cos r dy - sin r dx)`. A positive rotation turns north counter-clockwise from the top
//! of the image. This is the FITS `CD` matrix `R(r) * diag(-s, s)`, so a DSS cutout's header converts exactly.
use super::*;

pub const MAGIC: &[u8; 4] = b"SVIM";
pub const RECORD_LEN: usize = 36;
pub const MAX_STR: usize = 400;
/// Hard limits a reader enforces: a bad file must not ask for a huge texture or draw wildly.
pub const MAX_IMAGES: usize = 50_000;
pub const MAX_DIM: u16 = 4096;
pub const MAX_PIXELS: u32 = 4096 * 2048;
pub const MAX_BLOB: usize = 8 << 20;
/// Scale limits in arc-seconds per pixel (the picture of a 60 arc-minute field at 256 pixels is 14 arc-seconds per pixel).
pub const MIN_SCALE_ARCSEC: f64 = 0.05;
pub const MAX_SCALE_ARCSEC: f64 = 600.0;
/// An image may not cover more than this many degrees on a side.
pub const MAX_FIELD_DEG: f64 = 10.0;

pub mod format {
    pub const WEBP: u8 = 1;
}
pub mod band {
    pub const RED: u8 = 0;
    pub const BLUE: u8 = 1;
    pub const INFRARED: u8 = 2;
    pub const OTHER: u8 = 3;
}

/// The placement of one image on the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wcs {
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub scale_arcsec: f64,
    pub rotation_deg: f64,
    pub width: u16,
    pub height: u16,
}

impl Wcs {
    /// `Ok` only for a placement a reader may draw: finite, inside the limits.
    pub fn check(&self) -> Result<()> {
        let bad = |s: &str| Err(PackError::Invalid(format!("image WCS: {s}")));
        if !(self.ra_deg.is_finite() && self.dec_deg.is_finite() && self.scale_arcsec.is_finite())
            || !self.rotation_deg.is_finite()
        {
            return bad("not finite");
        }
        if !(0.0..360.0).contains(&self.ra_deg) || !(-90.0..=90.0).contains(&self.dec_deg) {
            return bad("position out of range");
        }
        if !(MIN_SCALE_ARCSEC..=MAX_SCALE_ARCSEC).contains(&self.scale_arcsec) {
            return bad("scale out of range");
        }
        if !(-180.0..=180.0).contains(&self.rotation_deg) {
            return bad("rotation out of range");
        }
        if self.width == 0 || self.height == 0 || self.width > MAX_DIM || self.height > MAX_DIM {
            return bad("size out of range");
        }
        if self.width as u32 * self.height as u32 > MAX_PIXELS {
            return bad("too many pixels");
        }
        let long = self.width.max(self.height) as f64 * self.scale_arcsec / 3600.0;
        if long > MAX_FIELD_DEG {
            return bad("field too large");
        }
        Ok(())
    }
    /// Pixel (edge coordinates, y down) to the tangent plane `(xi, eta)` in degrees (east, north).
    pub fn pixel_to_plane(&self, x: f64, y: f64) -> (f64, f64) {
        let s = self.scale_arcsec / 3600.0;
        let (sr, cr) = self.rotation_deg.to_radians().sin_cos();
        let dx = x - self.width as f64 / 2.0;
        let dy = self.height as f64 / 2.0 - y;
        (-s * (cr * dx + sr * dy), s * (cr * dy - sr * dx))
    }
    pub fn plane_to_pixel(&self, xi: f64, eta: f64) -> (f64, f64) {
        let s = self.scale_arcsec / 3600.0;
        let (sr, cr) = self.rotation_deg.to_radians().sin_cos();
        // [xi; eta] = s * [[-c, -sn], [-sn, c]] [dx; dy]; the matrix is its own inverse up to a factor s
        let (u, v) = (xi / s, eta / s);
        let dx = -cr * u - sr * v;
        let dy = -sr * u + cr * v;
        (dx + self.width as f64 / 2.0, self.height as f64 / 2.0 - dy)
    }
    /// Gnomonic: the tangent-plane offsets (degrees) to RA and Dec (degrees, RA in `[0, 360)`).
    pub fn plane_to_sky(&self, xi: f64, eta: f64) -> (f64, f64) {
        let (x, y) = (xi.to_radians(), eta.to_radians());
        let (d0, a0) = (self.dec_deg.to_radians(), self.ra_deg.to_radians());
        let den = d0.cos() - y * d0.sin();
        let ra = a0 + x.atan2(den);
        let dec = ((d0.sin() + y * d0.cos()) / (x * x + y * y + 1.0).sqrt()).asin();
        (ra.to_degrees().rem_euclid(360.0), dec.to_degrees())
    }
    /// RA and Dec to the tangent plane, in degrees; `None` more than 90 degrees from the centre.
    pub fn sky_to_plane(&self, ra_deg: f64, dec_deg: f64) -> Option<(f64, f64)> {
        let (d0, a0) = (self.dec_deg.to_radians(), self.ra_deg.to_radians());
        let (d, a) = (dec_deg.to_radians(), ra_deg.to_radians());
        let cosc = d0.sin() * d.sin() + d0.cos() * d.cos() * (a - a0).cos();
        if cosc <= 1e-9 {
            return None;
        }
        let xi = d.cos() * (a - a0).sin() / cosc;
        let eta = (d0.cos() * d.sin() - d0.sin() * d.cos() * (a - a0).cos()) / cosc;
        Some((xi.to_degrees(), eta.to_degrees()))
    }
    pub fn pixel_to_sky(&self, x: f64, y: f64) -> (f64, f64) {
        let (xi, eta) = self.pixel_to_plane(x, y);
        self.plane_to_sky(xi, eta)
    }
    pub fn sky_to_pixel(&self, ra_deg: f64, dec_deg: f64) -> Option<(f64, f64)> {
        let (xi, eta) = self.sky_to_plane(ra_deg, dec_deg)?;
        Some(self.plane_to_pixel(xi, eta))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImageRec {
    /// primary id first ("NGC 6205"), then other ids ("M 13") and names
    pub names: Vec<String>,
    pub wcs: Wcs,
    pub format: u8,
    pub band: u8,
    /// the encoded image (WebP)
    pub data: Vec<u8>,
}

/// Width and height from the header of a WebP file (lossy `VP8 `, lossless `VP8L` or extended `VP8X`), `None` if it is not one.
pub fn webp_dims(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 30 || &b[0..4] != b"RIFF" || &b[8..12] != b"WEBP" {
        return None;
    }
    let le24 = |o: usize| b[o] as u32 | (b[o + 1] as u32) << 8 | (b[o + 2] as u32) << 16;
    match &b[12..16] {
        b"VP8 " => {
            // chunk header 8 bytes, then the 3-byte frame tag, the start code 9d 01 2a, then 14-bit width and height
            if b[23..26] != [0x9d, 0x01, 0x2a] {
                return None;
            }
            let w = u16::from_le_bytes([b[26], b[27]]) as u32 & 0x3fff;
            let h = u16::from_le_bytes([b[28], b[29]]) as u32 & 0x3fff;
            Some((w, h))
        }
        b"VP8L" => {
            if b[20] != 0x2f {
                return None;
            }
            let bits = u32::from_le_bytes([b[21], b[22], b[23], b[24]]);
            Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
        }
        b"VP8X" => Some((le24(24) + 1, le24(27) + 1)),
        _ => None,
    }
}

pub fn parse(b: &[u8]) -> Result<Vec<ImageRec>> {
    let mut c = Cursor::new(b, "images file");
    check_head(&mut c, MAGIC, "images file")?;
    let (count, slen) = (c.u32()? as usize, c.u32()? as usize);
    if count > MAX_IMAGES {
        return Err(PackError::Invalid(format!("{count} images")));
    }
    let rec_bytes = count
        .checked_mul(RECORD_LEN)
        .ok_or(PackError::Truncated("images"))?;
    rec_bytes
        .checked_add(slen)
        .filter(|n| *n <= c.remaining())
        .ok_or(PackError::Truncated("images"))?;
    let recs = c.take(rec_bytes)?;
    let strings = c.take(slen)?;
    let data = c.take(c.remaining())?;
    let mut rc = Cursor::new(recs, "image records");
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let (ra, dec, scale, rot) = (rc.u32()?, rc.u32()?, rc.u32()?, rc.u32()? as i32);
        let (w, h) = (rc.u16()?, rc.u16()?);
        let (doff, dlen) = (rc.u32()? as usize, rc.u32()? as usize);
        let (soff, slen2) = (rc.u32()? as usize, rc.u16()? as usize);
        let (fmt, bnd) = (rc.u8()?, rc.u8()?);
        let wcs = Wcs {
            ra_deg: ra_from_q(ra),
            dec_deg: dec_from_q(dec),
            scale_arcsec: scale as f64 / 1e6,
            rotation_deg: rot as f64 / 1e4,
            width: w,
            height: h,
        };
        // a record that cannot be drawn is an error: the file is not trustworthy
        wcs.check()?;
        if fmt != format::WEBP {
            return Err(PackError::Unsupported(format!("image format {fmt}")));
        }
        if dlen == 0 || dlen > MAX_BLOB {
            return Err(PackError::Invalid("image data length".into()));
        }
        let blob = doff
            .checked_add(dlen)
            .and_then(|e| data.get(doff..e))
            .ok_or(PackError::Truncated("image data"))?;
        match webp_dims(blob) {
            Some((bw, bh)) if bw == w as u32 && bh == h as u32 => {}
            _ => {
                return Err(PackError::Invalid(
                    "image data is not a WebP of the stated size".into(),
                ))
            }
        }
        let s = soff
            .checked_add(slen2)
            .and_then(|e| strings.get(soff..e))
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
            return Err(PackError::Invalid("image without a name".into()));
        }
        out.push(ImageRec {
            names,
            wcs,
            format: fmt,
            band: bnd.min(band::OTHER),
            data: blob.to_vec(),
        });
    }
    Ok(out)
}

/// Deterministic writer: images sorted by primary name. Errors on a record a reader would refuse.
pub fn write(images: &[ImageRec]) -> Result<Vec<u8>> {
    let mut v: Vec<&ImageRec> = images.iter().collect();
    v.sort_by(|a, b| a.names.first().cmp(&b.names.first()));
    let (mut recs, mut strs, mut data): (Vec<u8>, Vec<u8>, Vec<u8>) =
        (Vec::new(), Vec::new(), Vec::new());
    for im in &v {
        im.wcs.check()?;
        if im.names.is_empty() || im.data.is_empty() || im.data.len() > MAX_BLOB {
            return Err(PackError::Invalid("image record".into()));
        }
        if webp_dims(&im.data) != Some((im.wcs.width as u32, im.wcs.height as u32)) {
            return Err(PackError::Invalid(
                "image data is not a WebP of the stated size".into(),
            ));
        }
        let mut s = im.names.join("\t");
        while s.len() > MAX_STR * 2 {
            s.pop();
        }
        let (soff, doff) = (strs.len() as u32, data.len() as u32);
        strs.extend(s.as_bytes());
        data.extend(&im.data);
        recs.extend(ra_to_q(im.wcs.ra_deg).to_le_bytes());
        recs.extend(dec_to_q(im.wcs.dec_deg).to_le_bytes());
        recs.extend(((im.wcs.scale_arcsec * 1e6).round() as u32).to_le_bytes());
        recs.extend(((im.wcs.rotation_deg * 1e4).round() as i32).to_le_bytes());
        recs.extend(im.wcs.width.to_le_bytes());
        recs.extend(im.wcs.height.to_le_bytes());
        recs.extend(doff.to_le_bytes());
        recs.extend((im.data.len() as u32).to_le_bytes());
        recs.extend(soff.to_le_bytes());
        recs.extend((s.len() as u16).to_le_bytes());
        recs.push(im.format);
        recs.push(im.band);
    }
    let mut o = Vec::new();
    put_head(&mut o, MAGIC);
    o.extend((v.len() as u32).to_le_bytes());
    o.extend((strs.len() as u32).to_le_bytes());
    o.extend(recs);
    o.extend(strs);
    o.extend(data);
    Ok(o)
}
