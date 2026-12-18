//! The DSS2 colour pack (ADR 0016, addendum): a folder of WebP tiles copied from the CDS master (never from a mirror), one request at a
//! time, each tile converted to WebP as it arrives (the JPEG is not kept), in the directory layout of a partial HiPS that is marked
//! `unclonable`. A separate pack with its own licence text and manifest; the code stays MIT and no tile is in the repository.
use crate::Res;
use skyview_core::healpix;
use std::collections::BTreeSet;

pub const SURVEY_URL: &str = "https://alasky.cds.unistra.fr/DSS/DSSColor";
pub const TILE_W: u32 = 512;
/// The whole sky down to this order (512-pixel tiles: 51 arcsec a pixel).
pub const BASE_ORDER: u32 = 3;
/// Tiles around the framing targets down to this order (13 arcsec a pixel).
pub const DETAIL_ORDER: u32 = 5;
pub const WEBP_QUALITY: f32 = 85.0;
pub const LICENSE_FILE: &str = "LICENSE-DATA-sky-DSS2-colour.txt";
pub const CREDIT: &str = "Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS";

/// Every tile of the pack as (order, npix): all of the orders `0..=base`, then, for each circle `(ra_deg, dec_deg, radius_deg)`, the
/// tiles of the orders above that touch it, with the parents of each so a coarser picture is always under a finer one.
pub fn tiles(base: u32, detail: u32, circles: &[(f64, f64, f64)]) -> BTreeSet<(u32, u32)> {
    let mut set: BTreeSet<(u32, u32)> = (0..=base)
        .flat_map(|o| (0..healpix::npix(o) as u32).map(move |n| (o, n)))
        .collect();
    for &(ra, dec, radius) in circles {
        for o in base + 1..=detail {
            for p in crate::regions::tiles_in(o, ra, dec, radius) {
                for up in 0..o - base {
                    set.insert((o - up, p >> (2 * up)));
                }
            }
        }
    }
    set
}

/// The path of a tile inside the pack (and under the survey's address, with `ext` "jpg"): the HiPS layout.
pub fn path(order: u32, npix: u32, ext: &str) -> String {
    format!(
        "Norder{order}/Dir{}/Npix{npix}.{ext}",
        (npix / 10_000) * 10_000
    )
}

/// The CDS JPEG (512 square, RGB) re-encoded as WebP. Nothing is resampled.
pub fn convert(jpeg: &[u8], quality: f32) -> Res<Vec<u8>> {
    let px = crate::hips::decode(jpeg)?;
    Ok(crate::hips::encode(&px, TILE_W as usize, quality))
}

/// The pack's `properties`, in the words of the HiPS standard: a partial copy that must not be copied again, with the master's
/// release date unchanged.
pub fn properties(order: u32) -> String {
    format!(
        "creator_did          = ivo://CDS/P/DSS2/color\n\
         obs_title            = DSS colored\n\
         obs_copyright        = {CREDIT}\n\
         obs_copyright_url    = http://archive.stsci.edu/dss/copyright.html\n\
         hips_copyright       = CNRS/Unistra\n\
         hips_license         = ODbL-1.0\n\
         hips_doi             = 10.26093/cds/aladin/ht9n-7r\n\
         hips_release_date    = 2019-05-07T10:55Z\n\
         hips_status          = public partial unclonable\n\
         hips_version         = 1.4\n\
         hips_frame           = equatorial\n\
         hips_order_min       = 0\n\
         hips_order           = {order}\n\
         hips_tile_width      = 512\n\
         hips_tile_format     = webp\n\
         dataproduct_type     = image\n\
         dataproduct_subtype  = color\n"
    )
}

/// `manifest.json`: what a host needs to serve the survey, and the licence and credit to show with it. `above` lists the tiles of
/// the orders finer than `base_order` (the orders up to it are whole).
pub fn manifest(set: &BTreeSet<(u32, u32)>, base: u32, bytes: u64, quality: f32) -> String {
    let order_max = set.iter().map(|t| t.0).max().unwrap_or(0);
    let mut above = serde_json::Map::new();
    for o in base + 1..=order_max {
        let l: Vec<u32> = set.iter().filter(|t| t.0 == o).map(|t| t.1).collect();
        above.insert(o.to_string(), l.into());
    }
    let v = serde_json::json!({
        "format": "skyview-colour-tiles",
        "version": 1,
        "survey": "CDS DSS2 colour (P/DSS2/color)",
        "source": SURVEY_URL,
        "tile_w": TILE_W,
        "tile_format": "webp",
        "webp_quality": quality,
        "order_min": 0,
        "base_order": base,
        "order_max": order_max,
        "above_base": above,
        "tiles": set.len(),
        "tile_bytes": bytes,
        "spdx": "CC-BY-NC-SA-4.0",
        "also_stated": "ODbL-1.0 (hips_license of the CDS survey)",
        "non_commercial": true,
        "credit": CREDIT,
        "license_file": LICENSE_FILE,
    });
    let mut s = serde_json::to_string(&v).unwrap_or_default();
    s.push('\n');
    s
}
