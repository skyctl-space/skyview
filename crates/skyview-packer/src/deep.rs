//! The deep star pack (docs/deep-stars.md, issue 68): the stars of magnitude 9 to 12 that the base pack leaves out, for the narrow
//! fields (under about 3 degrees), as an archive of its own with its own manifest. The sky it covers is the ecliptic band and a disc
//! around every framing target; the sources are the pinned Hipparcos and Tycho-2 files (ESA, CC BY-NC 3.0 IGO) and nothing else.
//! Nothing here changes the base pack: `build` in `lib.rs` is untouched.
use crate::{gunzip, s, source, src_entry, text, Res, TYCHO2_PARTS};
use serde_json::Value;
use skyview_core::packfmt::manifest::{FileEntry, Manifest};
use skyview_core::packfmt::sha256_hex;
use skyview_core::packfmt::stars::{self, RawStar};
use skyview_core::packfmt::{FORMAT, FORMAT_VERSION};
use std::collections::HashSet;

/// The faint end of the base pack and the deep pack's own limit (Tycho-2 is about 99% complete to V = 11 and thins out after 12).
pub const DEEP_MAG_LO: f64 = 9.0;
pub const DEEP_MAG_HI: f64 = 12.0;
/// Half the width of the ecliptic band (ecliptic latitude), degrees.
pub const ECLIPTIC_HALF_WIDTH_DEG: f64 = 5.0;
/// Radius of the disc around each framing target, degrees.
pub const TARGET_RADIUS_DEG: f64 = 2.0;
/// Tycho-2 stars of the deep pack are numbered from here. The base pack's own Tycho-2 stars end below 650,000; star ids must stay
/// below `BODY_ID_BASE` (1,000,000), which leaves 350,000 for the deep pack.
pub const DEEP_ID_BASE: u32 = 650_000;
const OBLIQUITY_DEG: f64 = 23.439_291_1;
/// (mag_lo, mag_hi, HEALPix order, layer): the same bands as the base pack's optional layers.
const BANDS: [(f64, f64, u8, u8); 3] = [(9.0, 10.0, 3, 2), (10.0, 11.0, 4, 3), (11.0, 12.0, 5, 4)];

fn unit(ra_deg: f64, dec_deg: f64) -> [f64; 3] {
    let (a, d) = (ra_deg.to_radians(), dec_deg.to_radians());
    [d.cos() * a.cos(), d.cos() * a.sin(), d.sin()]
}

/// Is a position inside the deep pack's sky: within `ECLIPTIC_HALF_WIDTH_DEG` of the ecliptic, or within `TARGET_RADIUS_DEG` of a
/// target (`targets` are unit vectors from `unit`).
pub fn in_deep_sky(ra_deg: f64, dec_deg: f64, targets: &[[f64; 3]]) -> bool {
    let p = unit(ra_deg, dec_deg);
    let e = OBLIQUITY_DEG.to_radians();
    // the ecliptic pole in equatorial coordinates is (0, -sin e, cos e); sin(latitude) = p . pole
    let sin_b = -p[1] * e.sin() + p[2] * e.cos();
    if sin_b.abs() < ECLIPTIC_HALF_WIDTH_DEG.to_radians().sin() {
        return true;
    }
    let c = TARGET_RADIUS_DEG.to_radians().cos();
    targets
        .iter()
        .any(|t| p[0] * t[0] + p[1] * t[1] + p[2] * t[2] >= c)
}

/// The stars of the deep pack: Hipparcos and Tycho-2 stars with `DEEP_MAG_LO <= V < DEEP_MAG_HI` inside the deep sky. A Hipparcos
/// star keeps its HIP number; a Tycho-2 star without one is numbered from `DEEP_ID_BASE` in the order of the files. (The base
/// pack reads Hipparcos only to V = 9 and drops every Tycho-2 star that has a Hipparcos number, so a Hipparcos star between 9
/// and 12.4 is in no base layer: it is here.)
pub fn deep_stars(
    hip_txt: &str,
    tycho_parts: &mut dyn FnMut(usize) -> Res<String>,
    targets_radec: &[(f64, f64)],
) -> Res<Vec<RawStar>> {
    let targets: Vec<[f64; 3]> = targets_radec.iter().map(|t| unit(t.0, t.1)).collect();
    let keep = |x: &RawStar| x.mag >= DEEP_MAG_LO && in_deep_sky(x.ra_deg, x.dec_deg, &targets);
    let (hip, seen): (Vec<RawStar>, HashSet<u32>) = crate::parse_hip(hip_txt, DEEP_MAG_HI)?;
    let mut out: Vec<RawStar> = hip.into_iter().filter(keep).collect();
    let mut next = DEEP_ID_BASE;
    for k in 0..TYCHO2_PARTS {
        let mut part = Vec::new();
        crate::parse_tycho2(&tycho_parts(k)?, DEEP_MAG_HI, &seen, 0, &mut part);
        for mut x in part.into_iter().filter(keep) {
            x.id = next;
            if x.id >= skyview_core::BODY_ID_BASE {
                return Err(format!(
                    "the deep pack has more than {} Tycho-2 stars: it would use the ids of the bodies; narrow the sky",
                    skyview_core::BODY_ID_BASE - DEEP_ID_BASE
                ));
            }
            next += 1;
            out.push(x);
        }
    }
    Ok(out)
}

/// Build the deep pack's files: `manifest.json`, `stars-L2.svs`, `stars-L3.svs`, `stars-L4.svs` and the licence text.
/// `file` gives a download by the name in sources.json; `targets` are the framing targets (RA, Dec in degrees).
pub fn build_deep(
    sources: &Value,
    file: &dyn Fn(&str) -> Res<Vec<u8>>,
    targets: &[(f64, f64)],
    allow_non_commercial: bool,
) -> Res<Vec<(String, Vec<u8>)>> {
    crate::validate_sources(sources)?;
    for id in ["esa-hipparcos", "esa-tycho2"] {
        let sv = source(sources, id)?;
        if crate::non_commercial(s(sv, "spdx")) && !allow_non_commercial {
            return Err(format!(
                "source {id} is non-commercial ({}): build it only with --allow-non-commercial",
                s(sv, "spdx")
            ));
        }
    }
    let hip = text(file("hip_main.dat")?)?;
    let mut tyc = |k: usize| -> Res<String> { gunzip(&file(&format!("tyc2.dat.{k:02}.gz"))?) };
    let field = deep_stars(&hip, &mut tyc, targets)?;
    if field.len() < 10 && targets.len() > 10 {
        return Err("the deep pack has almost no stars: the files are incomplete?".into());
    }
    let esa = source(sources, "esa-hipparcos")?;
    let (mut out, mut entries): (Vec<(String, Vec<u8>)>, Vec<FileEntry>) = (Vec::new(), Vec::new());
    for (lo, hi, order, layer) in BANDS {
        let band: Vec<RawStar> = field
            .iter()
            .filter(|x| x.mag >= lo && x.mag < hi)
            .cloned()
            .collect();
        let bytes = stars::write(&band, order, layer, lo, hi);
        let path = format!("stars-L{layer}.svs");
        entries.push(FileEntry {
            path: path.clone(),
            role: "stars".into(),
            sha256: sha256_hex(&bytes),
            bytes: bytes.len() as u64,
            sources: vec!["esa-hipparcos".into(), "esa-tycho2".into()],
            spdx: s(esa, "spdx").into(),
            layer: Some(layer),
            mag_lo: Some(lo),
            mag_hi: Some(hi),
            order: Some(order),
            count: Some(band.len() as u64),
            optional: true,
            synthetic: false,
        });
        out.push((path, bytes));
    }
    let lic = include_str!("../../../tools/pack/licenses/LICENSE-DATA-stars-ESA.txt")
        .as_bytes()
        .to_vec();
    entries.push(FileEntry {
        path: s(esa, "license_file").into(),
        role: "license".into(),
        sha256: sha256_hex(&lic),
        bytes: lic.len() as u64,
        sources: vec!["esa-hipparcos".into(), "esa-tycho2".into()],
        spdx: "CC-BY-NC-3.0-IGO".into(),
        ..Default::default()
    });
    out.push((s(esa, "license_file").into(), lic));
    let pack = &sources["pack"];
    let m = Manifest {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        pack_version: s(pack, "pack_version").into(),
        generated: s(pack, "generated").into(),
        name: "skyview deep star pack".into(),
        star_id_scheme: "HIP".into(),
        notice: format!(
            "Deep stars (V 9 to 12) from Hipparcos and Tycho-2 (ESA, CC BY-NC 3.0 IGO, non-commercial), only within {} degrees of the ecliptic and {} degrees of each framing target.",
            ECLIPTIC_HALF_WIDTH_DEG, TARGET_RADIUS_DEG
        ),
        sources: ["esa-hipparcos", "esa-tycho2"]
            .iter()
            .map(|id| source(sources, id).map(src_entry))
            .collect::<Res<_>>()?,
        files: entries,
    };
    out.push(("manifest.json".into(), m.to_json().into_bytes()));
    Ok(out)
}
