//! The image stage: which objects get a picture, the request to STScI's DSS cutout service, the FITS cutout reader, the
//! stretch and downsizing to a small grey picture, WebP encoding, and the `SVIM` file. Deterministic: the same downloads give
//! the same bytes (only `+ - * / sqrt` and a fixed libwebp are involved; no platform maths library).
use crate::Res;
use serde_json::Value;
use skyview_core::packfmt::images::{self, band, format, ImageRec, Wcs};
use skyview_core::packfmt::objects::{kind, ObjectRec};
use skyview_core::packfmt::sha256_hex;

/// The DSS2 red survey name in the STScI cutout service.
pub const SURVEY: &str = "poss2ukstu_red";
pub const SERVICE: &str = "https://archive.stsci.edu/cgi-bin/dss_search";
/// Side of a stored picture in pixels.
pub const SIDE: usize = 256;
pub const FOV_MIN_ARCMIN: f64 = 6.0;
pub const FOV_MAX_ARCMIN: f64 = 60.0;
pub const PN_COUNT: usize = 30;
pub const DEFAULT_QUALITY: f32 = 75.0;
pub const USER_AGENT: &str = "skyview-packer (github.com/skyctl-space/skyview)";

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// the object's names, primary first
    pub names: Vec<String>,
    pub ra_deg: f64,
    pub dec_deg: f64,
    /// side of the (square) cutout
    pub fov_arcmin: f64,
    /// cache file name (`.fits.gz`)
    pub file: String,
    pub url: String,
    /// "M", "C" or "PN": why the object is in the set
    pub why: &'static str,
}

fn designation(names: &[String], prefix: &str) -> bool {
    names.iter().any(|n| {
        n.strip_prefix(prefix)
            .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// The cutout field: twice the major axis, at least 6 and at most 60 arc-minutes (the service's limit); 6 when the size is unknown.
pub fn field_arcmin(major: Option<f64>) -> f64 {
    let f = major.map_or(FOV_MIN_ARCMIN, |m| 2.0 * m);
    (f.clamp(FOV_MIN_ARCMIN, FOV_MAX_ARCMIN) * 10.0).round() / 10.0
}

pub fn request_url(ra: f64, dec: f64, fov_arcmin: f64) -> String {
    format!(
        "{SERVICE}?v={SURVEY}&r={ra:.5}&d={dec:+.5}&e=J2000&h={fov_arcmin:.1}&w={fov_arcmin:.1}&f=fits&c=gz&fov=NONE&v3="
    )
}

fn slug(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).collect()
}

/// The set: every Messier and Caldwell object, and the 30 brightest planetary nebulae that are neither. Sorted by primary name.
pub fn plan(objs: &[ObjectRec]) -> Vec<Target> {
    let mk = |o: &ObjectRec, why: &'static str| {
        let fov = field_arcmin(o.major_arcmin);
        Target {
            names: o.names.clone(),
            ra_deg: o.ra_deg,
            dec_deg: o.dec_deg,
            fov_arcmin: fov,
            file: format!("dss2r-{}.fits.gz", slug(&o.names[0])),
            url: request_url(o.ra_deg, o.dec_deg, fov),
            why,
        }
    };
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for o in objs.iter().filter(|o| !o.names.is_empty()) {
        let why = if designation(&o.names, "M ") {
            "M"
        } else if designation(&o.names, "C ") {
            "C"
        } else {
            continue;
        };
        if seen.insert(o.names[0].clone()) {
            out.push(mk(o, why));
        }
    }
    let mut pn: Vec<&ObjectRec> = objs
        .iter()
        .filter(|o| {
            o.kind == kind::PLANETARY_NEBULA
                && o.mag.is_some()
                && !o.names.is_empty()
                && !seen.contains(&o.names[0])
        })
        .collect();
    pn.sort_by(|a, b| {
        a.mag
            .unwrap()
            .total_cmp(&b.mag.unwrap())
            .then_with(|| a.names[0].cmp(&b.names[0]))
    });
    for o in pn.into_iter().take(PN_COUNT) {
        if seen.insert(o.names[0].clone()) {
            out.push(mk(o, "PN"));
        }
    }
    out.sort_by(|a, b| a.names[0].cmp(&b.names[0]));
    out
}

// ---------- FITS ----------

#[derive(Debug)]
pub struct Fits {
    pub w: usize,
    pub h: usize,
    /// rows from the bottom (FITS order), physical values
    pub data: Vec<f32>,
    pub crval: (f64, f64),
    pub crpix: (f64, f64),
    pub cd: [[f64; 2]; 2],
}

fn card_value(c: &str) -> Option<&str> {
    let v = c.get(10..)?.split('/').next()?.trim();
    Some(v.trim_matches('\'').trim())
}

pub fn parse_fits(b: &[u8]) -> Res<Fits> {
    let mut cards: std::collections::HashMap<String, String> = Default::default();
    let mut off = 0;
    'blocks: loop {
        let blk = b
            .get(off..off + 2880)
            .ok_or("FITS header is not terminated")?;
        off += 2880;
        for k in 0..36 {
            let c = String::from_utf8_lossy(&blk[k * 80..k * 80 + 80]).to_string();
            let key = c.get(..8).unwrap_or("").trim().to_string();
            if key == "END" {
                break 'blocks;
            }
            if c.get(8..10) == Some("= ") {
                if let Some(v) = card_value(&c) {
                    cards.entry(key).or_insert_with(|| v.to_string());
                }
            }
        }
        if off > 2880 * 20 {
            return Err("FITS header too long".into());
        }
    }
    let num = |k: &str| -> Res<f64> {
        cards
            .get(k)
            .and_then(|v| v.parse::<f64>().ok())
            .ok_or_else(|| format!("FITS card {k} missing"))
    };
    let opt = |k: &str, d: f64| {
        cards
            .get(k)
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(d)
    };
    if num("BITPIX")? != 16.0 || num("NAXIS")? != 2.0 {
        return Err("only 16-bit two-dimensional FITS images are read".into());
    }
    let (w, h) = (num("NAXIS1")? as usize, num("NAXIS2")? as usize);
    if !(16..=8000).contains(&w) || !(16..=8000).contains(&h) {
        return Err(format!("FITS image of {w} x {h} pixels"));
    }
    if !cards
        .get("CTYPE1")
        .is_some_and(|c| c.starts_with("RA---TAN"))
    {
        return Err("the cutout is not a TAN projection".into());
    }
    let (bz, bs) = (opt("BZERO", 0.0), opt("BSCALE", 1.0));
    let raw = b
        .get(off..off + w * h * 2)
        .ok_or("FITS data is truncated")?;
    let data = (0..w * h)
        .map(|i| (bz + bs * i16::from_be_bytes([raw[2 * i], raw[2 * i + 1]]) as f64) as f32)
        .collect();
    Ok(Fits {
        w,
        h,
        data,
        crval: (num("CRVAL1")?, num("CRVAL2")?),
        crpix: (num("CRPIX1")?, num("CRPIX2")?),
        cd: [
            [num("CD1_1")?, num("CD1_2")?],
            [num("CD2_1")?, num("CD2_2")?],
        ],
    })
}

/// Scale (arc-seconds per pixel) and rotation (degrees, see `skyview_core::packfmt::images`) of a `CD` matrix. `None` when the
/// image is mirrored (east to the right), which the format does not carry.
pub fn cd_to_scale_rotation(cd: [[f64; 2]; 2]) -> Option<(f64, f64)> {
    let det = cd[0][0] * cd[1][1] - cd[0][1] * cd[1][0];
    if det >= 0.0 || !det.is_finite() {
        return None;
    }
    let s = (-det).sqrt();
    // CD = s * [[-c, -sn], [-sn, c]]
    let (c, sn) = (
        (cd[1][1] - cd[0][0]) / (2.0 * s),
        -(cd[0][1] + cd[1][0]) / (2.0 * s),
    );
    Some((s * 3600.0, sn.atan2(c).to_degrees()))
}

/// The picture of a cutout: a square crop around the reference pixel, reduced to `SIDE` x `SIDE` by exact area averaging,
/// stretched, grey, 8 bit, top row first; and its WCS.
pub fn render(f: &Fits) -> Res<(Vec<u8>, Wcs)> {
    let (img, wcs) = reduce(f)?;
    Ok((stretch(&img, Stretch::Cutout)?, wcs))
}

/// The cutout for the detail tiles: the same reduction, a gentle stretch from the raw values (see `Stretch::Tile`) so a bright core
/// keeps its structure instead of saturating.
pub fn render_tile(f: &Fits) -> Res<(Vec<u8>, Wcs)> {
    let (img, wcs) = reduce(f)?;
    Ok((stretch(&img, Stretch::Tile)?, wcs))
}

/// The reduced picture: the square crop around the reference pixel, area-averaged to `SIDE` x `SIDE` raw values, rows from the
/// bottom (FITS order), and its WCS.
fn reduce(f: &Fits) -> Res<(Vec<f64>, Wcs)> {
    let (scale_native, rot) =
        cd_to_scale_rotation(f.cd).ok_or("the cutout is mirrored or has a bad CD matrix")?;
    // the reference pixel must be the centre (FITS 1-based: (n + 1) / 2): the format places the centre
    let (cx, cy) = (((f.w + 1) as f64) / 2.0, ((f.h + 1) as f64) / 2.0);
    if (f.crpix.0 - cx).abs() > 1.0 || (f.crpix.1 - cy).abs() > 1.0 {
        return Err(format!(
            "the reference pixel {:?} is not the centre",
            f.crpix
        ));
    }
    let n = f.w.min(f.h);
    let (x0, y0) = ((f.w - n) / 2, (f.h - n) / 2);
    // area average of the n x n crop into SIDE x SIDE (separable box weights)
    let ratio = n as f64 / SIDE as f64;
    let weights = |o: usize| -> Vec<(usize, f64)> {
        let (a, b) = (o as f64 * ratio, (o + 1) as f64 * ratio);
        let (i0, i1) = (a.floor() as usize, (b.ceil() as usize).min(n));
        (i0..i1)
            .map(|i| (i, (b.min(i as f64 + 1.0) - a.max(i as f64)).max(0.0)))
            .collect()
    };
    let wt: Vec<Vec<(usize, f64)>> = (0..SIDE).map(weights).collect();
    let mut tmp = vec![0f64; SIDE * n]; // rows of the crop, reduced across
    for yy in 0..n {
        let row = &f.data[(y0 + yy) * f.w + x0..(y0 + yy) * f.w + x0 + n];
        for (ox, w) in wt.iter().enumerate() {
            let mut acc = 0.0;
            for &(i, wi) in w {
                acc += row[i] as f64 * wi;
            }
            tmp[yy * SIDE + ox] = acc / ratio;
        }
    }
    let mut img = vec![0f64; SIDE * SIDE];
    for (oy, w) in wt.iter().enumerate() {
        for ox in 0..SIDE {
            let mut acc = 0.0;
            for &(i, wi) in w {
                acc += tmp[i * SIDE + ox] * wi;
            }
            img[oy * SIDE + ox] = acc / ratio;
        }
    }
    let wcs = Wcs {
        ra_deg: f.crval.0.rem_euclid(360.0),
        dec_deg: f.crval.1,
        scale_arcsec: scale_native * n as f64 / SIDE as f64,
        rotation_deg: rot,
        width: SIDE as u16,
        height: SIDE as u16,
    };
    wcs.check().map_err(|e| e.to_string())?;
    Ok((img, wcs))
}

enum Stretch {
    /// the cutouts of the pack's old picture file: black at the 1st percentile, white at the 99.8th, a strong soft curve
    Cutout,
    /// the detail tiles: black at the 5th percentile, white at the 99.95th, `asinh(6 x) / asinh(6)`: faint nebulosity stays dim and a
    /// bright core keeps its structure (the strong curve above saturates M 42 and M 31 into one white disc)
    Tile,
}

/// Stretch the raw values to 8 bit grey and flip, so the top row comes first.
fn stretch(img: &[f64], mode: Stretch) -> Res<Vec<u8>> {
    let mut sorted: Vec<f64> = img.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = SIDE * SIDE;
    let (lo, hi) = match mode {
        Stretch::Cutout => (sorted[n / 100], sorted[n * 998 / 1000]),
        Stretch::Tile => (sorted[n / 20], sorted[n * 9995 / 10000]),
    };
    if hi.partial_cmp(&lo) != Some(std::cmp::Ordering::Greater) {
        return Err("a flat cutout".into());
    }
    let k = 12.0;
    let grey: Vec<u8> = img
        .iter()
        .map(|v| {
            let x = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
            let y = match mode {
                Stretch::Cutout => (1.0 + k) * x / (1.0 + k * x),
                Stretch::Tile => (6.0 * x).asinh() / 6.0f64.asinh(),
            };
            (y * 255.0).round() as u8
        })
        .collect();
    // FITS rows run from the bottom: flip, so the top row comes first
    let mut out = vec![0u8; SIDE * SIDE];
    for y in 0..SIDE {
        out[y * SIDE..(y + 1) * SIDE]
            .copy_from_slice(&grey[(SIDE - 1 - y) * SIDE..(SIDE - y) * SIDE]);
    }
    Ok(out)
}

pub fn encode_webp(grey: &[u8], side: usize, quality: f32) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(side * side * 3);
    for g in grey {
        rgb.extend([*g, *g, *g]);
    }
    webp::Encoder::from_rgb(&rgb, side as u32, side as u32)
        .encode(quality)
        .to_vec()
}

/// A cache file is a gzip of the FITS; the list holds the sha256 of the decompressed FITS (the service's own gzip may change).
pub fn gunzip(b: &[u8]) -> Res<Vec<u8>> {
    use std::io::Read;
    let mut o = Vec::new();
    flate2::read::GzDecoder::new(b)
        .take(200 << 20)
        .read_to_end(&mut o)
        .map_err(|e| e.to_string())?;
    Ok(o)
}
pub fn gzip(b: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
    e.write_all(b).expect("write to a Vec");
    e.finish().expect("finish a Vec")
}

/// The `SVIM` bytes for the plan: every target needs a cutout in the cache whose decompressed sha256 is in the list.
/// Returns the bytes, the number of images and the targets the list records as missing.
pub fn build_images(
    targets: &[Target],
    list: &Value,
    file: &dyn Fn(&str) -> Res<Vec<u8>>,
    quality: f32,
) -> Res<(Vec<u8>, usize, Vec<String>)> {
    let entries = list["cutouts"]
        .as_array()
        .ok_or("the cutout list has no \"cutouts\"")?;
    let mut recs = Vec::new();
    let mut missing = Vec::new();
    for t in targets {
        let e = entries
            .iter()
            .find(|e| e["file"] == t.file.as_str())
            .ok_or_else(|| {
                format!(
                    "{}: not in the cutout list (run fetch-images --record)",
                    t.file
                )
            })?;
        if e["url"] != t.url.as_str() {
            return Err(format!(
                "{}: the plan's request changed (run fetch-images --record)",
                t.file
            ));
        }
        if e.get("missing").is_some() {
            missing.push(t.names[0].clone());
            continue;
        }
        let fits = gunzip(&file(&t.file)?)?;
        if e["sha256"] != sha256_hex(&fits).as_str() {
            return Err(format!("{}: sha256 differs from the cutout list", t.file));
        }
        let (grey, wcs) = render(&parse_fits(&fits)?).map_err(|e| format!("{}: {e}", t.file))?;
        recs.push(ImageRec {
            names: t.names.clone(),
            wcs,
            format: format::WEBP,
            band: band::RED,
            data: encode_webp(&grey, SIDE, quality),
        });
    }
    let n = recs.len();
    Ok((images::write(&recs).map_err(|e| e.to_string())?, n, missing))
}
