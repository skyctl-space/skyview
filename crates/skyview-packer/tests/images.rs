//! The image stage on synthetic data (no download, no DSS pixel is in the repository): the plan, the FITS reader, the WCS from the
//! CD matrix, the orientation of the picture, determinism and the quality trade-off.
use serde_json::json;
use skyview_core::packfmt::images::{self as fmt, Wcs};
use skyview_core::packfmt::objects::{kind, ObjectRec};
use skyview_core::packfmt::sha256_hex;
use skyview_packer::images::*;

fn obj(names: &[&str], k: u8, mag: Option<f64>, major: Option<f64>) -> ObjectRec {
    ObjectRec {
        ra_deg: 10.0,
        dec_deg: 20.0,
        mag,
        major_arcmin: major,
        minor_arcmin: None,
        pa_deg: None,
        kind: k,
        constellation: None,
        opacity: None,
        names: names.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn the_plan_takes_messier_caldwell_and_the_brightest_planetary_nebulae() {
    let mut v = vec![
        obj(&["NGC 6205", "M 13"], kind::GLOBULAR, Some(5.8), Some(16.5)),
        obj(
            &["NGC 7000", "C 20"],
            kind::EMISSION_NEBULA,
            Some(4.0),
            Some(120.0),
        ),
        obj(
            &["NGC 6543", "C 6"],
            kind::PLANETARY_NEBULA,
            Some(9.0),
            Some(0.9),
        ),
        obj(&["NGC 1", "PGC 5"], kind::GALAXY, Some(13.0), Some(1.0)),
        obj(&["NGC 40"], kind::PLANETARY_NEBULA, None, Some(1.0)), // no magnitude: not chosen
        obj(&["M 40"], kind::STARS, None, None),
    ];
    for i in 0..40 {
        v.push(obj(
            &[&format!("NGC {}", 3000 + i)],
            kind::PLANETARY_NEBULA,
            Some(10.0 + i as f64 * 0.1),
            Some(0.5),
        ));
    }
    let t = plan(&v);
    let names: Vec<&str> = t.iter().map(|t| t.names[0].as_str()).collect();
    assert!(
        names.contains(&"NGC 6205")
            && names.contains(&"NGC 7000")
            && names.contains(&"NGC 6543")
            && names.contains(&"M 40")
    );
    assert!(!names.contains(&"NGC 1") && !names.contains(&"NGC 40"));
    let pn = t.iter().filter(|t| t.why == "PN").count();
    assert_eq!(
        pn, PN_COUNT,
        "the 30 brightest planetary nebulae that are not M or C"
    );
    assert!(
        names.contains(&"NGC 3000") && !names.contains(&"NGC 3039"),
        "brightest first"
    );
    assert_eq!(t.len(), 4 + PN_COUNT);
    assert!(
        t.windows(2).all(|w| w[0].names[0] < w[1].names[0]),
        "sorted by primary name"
    );
    assert_eq!(t, plan(&v), "deterministic");
}

#[test]
fn the_cutout_field_is_twice_the_major_axis_between_six_and_sixty_arcminutes() {
    assert_eq!(field_arcmin(Some(16.5)), 33.0);
    assert_eq!(field_arcmin(Some(0.9)), 6.0);
    assert_eq!(field_arcmin(Some(177.8)), 60.0);
    assert_eq!(field_arcmin(None), 6.0);
    let u = request_url(250.4235, 36.4613, 33.0);
    assert!(u.starts_with("https://archive.stsci.edu/cgi-bin/dss_search?v=poss2ukstu_red&r=250.42350&d=+36.46130&e=J2000&h=33.0&w=33.0&f=fits"));
}

/// A FITS file made in the test: `n` x `m` pixels, 16 bit, a noisy background with a bright blob at the pixel (dx, dy) from the
/// centre (dy up), a TAN WCS with the given rotation.
fn fits(
    n: usize,
    m: usize,
    scale_arcsec: f64,
    rot_deg: f64,
    dot: (f64, f64),
    mirrored: bool,
) -> Vec<u8> {
    let s = scale_arcsec / 3600.0;
    let (sr, cr) = rot_deg.to_radians().sin_cos();
    let sx = if mirrored { 1.0 } else { -1.0 };
    let cd = [[sx * s * cr, -s * sr], [sx * s * sr, s * cr]];
    // cd = s * [[-c, -sn], [-sn, c]] for the normal case: check the signs against the format's definition
    let cd = if mirrored {
        cd
    } else {
        [[-s * cr, -s * sr], [-s * sr, s * cr]]
    };
    let mut h = String::new();
    let mut card = |k: &str, v: &str| {
        h.push_str(
            &format!("{:<8}= {:>20} /", k, v)
                .chars()
                .chain(std::iter::repeat(' '))
                .take(80)
                .collect::<String>(),
        )
    };
    card("SIMPLE", "T");
    card("BITPIX", "16");
    card("NAXIS", "2");
    card("NAXIS1", &n.to_string());
    card("NAXIS2", &m.to_string());
    card("CTYPE1", "'RA---TAN'");
    card("CRPIX1", &format!("{}", (n + 1) as f64 / 2.0));
    card("CRVAL1", "250.0");
    card("CRPIX2", &format!("{}", (m + 1) as f64 / 2.0));
    card("CRVAL2", "36.0");
    card("CD1_1", &format!("{:e}", cd[0][0]));
    card("CD1_2", &format!("{:e}", cd[0][1]));
    card("CD2_1", &format!("{:e}", cd[1][0]));
    card("CD2_2", &format!("{:e}", cd[1][1]));
    h.push_str(&format!("{:<80}", "END"));
    while !h.len().is_multiple_of(2880) {
        h.push(' ');
    }
    let mut out = h.into_bytes();
    let (cx, cy) = (n as f64 / 2.0, m as f64 / 2.0);
    let mut seed = 12345u32;
    for y in 0..m {
        // FITS row 0 is the bottom
        for x in 0..n {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let mut v = 3000.0 + ((seed >> 20) % 200) as f64;
            let (px, py) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy); // y up
            let d2 = (px - dot.0).powi(2) + (py - dot.1).powi(2);
            v += 20000.0 * (-d2 / 288.0).exp();
            out.extend((v as i16).to_be_bytes());
        }
    }
    while !out.len().is_multiple_of(2880) {
        out.push(0);
    }
    out
}

#[test]
fn the_fits_reader_and_the_wcs_follow_the_header() {
    let b = fits(500, 502, 1.0, 1.35, (0.0, 0.0), false);
    let f = parse_fits(&b).unwrap();
    assert_eq!((f.w, f.h), (500, 502));
    let (s, r) = cd_to_scale_rotation(f.cd).unwrap();
    assert!((s - 1.0).abs() < 1e-9 && (r - 1.35).abs() < 1e-9, "{s} {r}");
    assert!(
        cd_to_scale_rotation([[1.0, 0.0], [0.0, 1.0]]).is_none(),
        "east to the right is not carried"
    );
    assert!(parse_fits(&fits(100, 100, 1.0, 0.0, (0.0, 0.0), true)).is_ok());
    assert!(
        render(&parse_fits(&fits(300, 300, 1.0, 0.0, (0.0, 0.0), true)).unwrap()).is_err(),
        "a mirrored cutout is refused"
    );
    // damaged input is an error
    assert!(parse_fits(&b[..2000]).is_err());
    assert!(parse_fits(&b[..b.len() / 2]).is_err());
    assert!(parse_fits(b"not a fits file").is_err());
    let mut bad = b.clone();
    bad[..8].copy_from_slice(b"XXXXXXXX");
    let _ = parse_fits(&bad); // must not panic
}

/// The blob sits 40 native pixels right of and 25 above the centre. After the render, the sky position the WCS gives for the
/// brightest pixel is the sky position of that dot, whatever the rotation.
#[test]
fn the_picture_is_placed_and_oriented_by_its_wcs() {
    for rot in [0.0, 1.35, -37.0, 90.0, 179.0] {
        let b = fits(512, 512, 2.0, rot, (40.0, 25.0), false);
        let f = parse_fits(&b).unwrap();
        let (grey, wcs) = render(&f).unwrap();
        assert_eq!((wcs.width, wcs.height), (256, 256));
        assert!(
            (wcs.scale_arcsec - 4.0).abs() < 1e-6,
            "512 px at 2 arc-seconds shown in 256 px is 4 arc-seconds a pixel"
        );
        assert!((wcs.rotation_deg - rot).abs() < 1e-6);
        // the centroid of the bright blob (the top of the stretch is flat)
        let (mut sx, mut sy, mut sn) = (0.0, 0.0, 0.0);
        for (i, v) in grey.iter().enumerate().filter(|(_, v)| **v > 240) {
            let _ = v;
            sx += (i % 256) as f64 + 0.5;
            sy += (i / 256) as f64 + 0.5;
            sn += 1.0;
        }
        assert!(sn > 20.0, "the blob is there");
        let (px, py) = (sx / sn, sy / sn);
        // where the dot should be, from the format's own WCS definition, applied to the NATIVE pixel grid
        let native = Wcs {
            scale_arcsec: 2.0,
            width: 512,
            height: 512,
            ..wcs
        };
        let (ra, dec) = native.pixel_to_sky(256.0 + 40.0, 256.0 - 25.0);
        let (ex, ey) = wcs.sky_to_pixel(ra, dec).unwrap();
        assert!(
            (px - ex).abs() < 1.5 && (py - ey).abs() < 1.5,
            "rot {rot}: brightest pixel ({px},{py}), expected ({ex},{ey})"
        );
    }
}

#[test]
fn the_files_are_deterministic_and_smaller_at_lower_quality() {
    let b = fits(600, 600, 1.0, 1.0, (10.0, -5.0), false);
    let gz = gzip(&b);
    assert_eq!(gunzip(&gz).unwrap(), b);
    assert_eq!(gz, gzip(&b), "our own gzip is deterministic");
    let objs = vec![obj(
        &["NGC 6205", "M 13"],
        kind::GLOBULAR,
        Some(5.8),
        Some(10.0),
    )];
    let t = plan(&objs);
    let list = json!({"survey": SURVEY, "cutouts": [{"file": t[0].file, "name": "NGC 6205", "url": t[0].url, "sha256": sha256_hex(&b)}]});
    let file = |_: &str| Ok::<Vec<u8>, String>(gz.clone());
    let build = |q: f32| build_images(&t, &list, &file, q).unwrap();
    let (a1, n, missing) = build(75.0);
    assert_eq!((n, missing.len()), (1, 0));
    assert_eq!(a1, build(75.0).0, "two runs, the same bytes");
    let sizes: Vec<usize> = [30.0f32, 60.0, 75.0, 90.0]
        .iter()
        .map(|q| build(*q).0.len())
        .collect();
    assert!(sizes.windows(2).all(|w| w[0] < w[1]), "{sizes:?}");
    // and the file reads back
    let back = fmt::parse(&a1).unwrap();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].names[0], "NGC 6205");
    assert_eq!(back[0].wcs.width, 256);
    // a wrong hash, an unknown file and a changed request are refused
    let bad = json!({"survey": SURVEY, "cutouts": [{"file": t[0].file, "name": "x", "url": t[0].url, "sha256": "00"}]});
    assert!(build_images(&t, &bad, &file, 75.0).is_err());
    assert!(build_images(&t, &json!({"cutouts": []}), &file, 75.0).is_err());
    let moved = json!({"cutouts": [{"file": t[0].file, "name": "x", "url": "https://example.org/", "sha256": sha256_hex(&b)}]});
    assert!(build_images(&t, &moved, &file, 75.0).is_err());
    // a target recorded as missing is skipped and named
    let miss = json!({"cutouts": [{"file": t[0].file, "name": "x", "url": t[0].url, "missing": "no plate"}]});
    let (_, n, m) = build_images(&t, &miss, &file, 75.0).unwrap();
    assert_eq!((n, m), (0, vec!["NGC 6205".to_string()]));
}
