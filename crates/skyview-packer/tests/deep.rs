//! The deep star pack: which stars, which sky, the id space, the manifest, and that the core reader takes it as an add-on.
use serde_json::{json, Value};
use skyview_core::packfmt::PackReader;
use skyview_packer::deep::*;
use skyview_packer::*;
use std::collections::HashMap;

fn row(len: usize, parts: &[(usize, &str)]) -> String {
    let mut b = vec![b' '; len];
    for (c, t) in parts {
        b[*c - 1..*c - 1 + t.len()].copy_from_slice(t.as_bytes());
    }
    String::from_utf8(b).unwrap()
}
fn hip_row(n: u32, v: &str, ra: &str, de: &str) -> String {
    row(
        300,
        &[
            (1, "H"),
            (9, &format!("{n:>6}")),
            (42, v),
            (52, ra),
            (65, de),
            (88, "     0.00"),
            (97, "     0.00"),
            (246, " 0.500"),
        ],
    )
}
fn tyc_row(ra: &str, de: &str, bt: &str, vt: &str, hip: &str) -> String {
    row(
        210,
        &[
            (1, "0001 00001 1"),
            (14, " "),
            (16, ra),
            (29, de),
            (111, bt),
            (124, vt),
            (143, hip),
        ],
    )
}
fn sources() -> Value {
    let src = |id: &str| {
        json!({"id": id, "name": id, "kind": "stars", "spdx": "CC-BY-NC-3.0-IGO", "license": "l", "license_url": "u",
        "license_file": "licenses/LICENSE-DATA-stars-ESA.txt", "separate_file": true, "non_commercial": true, "attribution": "Credit: ESA"})
    };
    json!({"pack": {"name": "t", "pack_version": "t1", "generated": "2026-01-01", "notice": "n"},
           "sources": [src("esa-hipparcos"), src("esa-tycho2")]})
}
/// RA of the vernal point on the ecliptic: (0, 0) is ON the ecliptic; (90, 0) is 23.4 degrees from it.
fn files() -> HashMap<String, Vec<u8>> {
    let hip = [
        hip_row(1, "  5.00", "   0.50000000", "   0.50000000"), // bright: base pack
        hip_row(2, " 10.50", "   1.00000000", "   0.00000000"), // faint HIP star on the ecliptic: deep
        hip_row(3, " 10.50", "  90.00000000", "  10.00000000"), // faint, far from the ecliptic and the target: out
        hip_row(4, " 10.50", "  91.00000000", "   0.50000000"), // faint, 0.5 degrees from the target: in
        hip_row(5, " 13.00", "   1.00000000", "   0.00000000"), // too faint
    ]
    .join("\n");
    let tyc = [
        tyc_row(
            "   2.00000000",
            "   0.00000000",
            "11.500",
            "11.000",
            "      ",
        ), // in
        tyc_row(
            "   3.00000000",
            "   0.00000000",
            "13.500",
            "12.600",
            "      ",
        ), // too faint
        tyc_row(
            "   4.00000000",
            "   0.00000000",
            " 8.000",
            " 8.000",
            "      ",
        ), // base pack
        tyc_row(
            "   1.00000000",
            "   0.00000000",
            "10.500",
            "10.500",
            "     2",
        ), // twin of HIP 2
        tyc_row(
            "  90.00000000",
            "  60.00000000",
            "11.500",
            "11.000",
            "      ",
        ), // out of the sky
    ]
    .join("\n");
    let mut m = HashMap::new();
    m.insert("hip_main.dat".to_string(), hip.into_bytes());
    for k in 0..TYCHO2_PARTS {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        use std::io::Write;
        gz.write_all(if k == 0 { tyc.as_bytes() } else { b"" })
            .unwrap();
        m.insert(format!("tyc2.dat.{k:02}.gz"), gz.finish().unwrap());
    }
    m
}
fn build(allow: bool) -> Res<Vec<(String, Vec<u8>)>> {
    let f = files();
    build_deep(
        &sources(),
        &move |n: &str| f.get(n).cloned().ok_or(format!("no {n}")),
        &[(90.5, 0.5)],
        allow,
    )
}

#[test]
fn only_the_deep_sky_and_the_deep_magnitudes_are_kept() {
    let out: HashMap<_, _> = build(true).unwrap().into_iter().collect();
    let m: Value = serde_json::from_slice(&out["manifest.json"]).unwrap();
    let count: u64 = m["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["count"].as_u64())
        .sum();
    assert_eq!(count, 3, "HIP 2, HIP 4 and one Tycho-2 star: {m}");
    assert!(m["files"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["role"] == "license" || f["optional"] == true));
    // star ids: HIP numbers stay, Tycho-2 stars are numbered from DEEP_ID_BASE
    let r = PackReader::load_with(
        &|p: &str| {
            out.get(p)
                .cloned()
                .ok_or(skyview_core::packfmt::PackError::Invalid(p.into()))
        },
        true,
    );
    // a lone deep pack has no base manifest to load into: it still reads as a pack of its own
    let r = r.unwrap();
    let mut ids: Vec<u32> = r.sky().stars.iter().map(|s| s.id).collect();
    ids.sort();
    assert_eq!(ids, vec![2, 4, DEEP_ID_BASE]);
}

#[test]
fn the_ecliptic_band_and_the_target_discs() {
    let t = [[1.0, 0.0, 0.0]]; // RA 0, Dec 0
                               // at RA 90 the ecliptic is at Dec +23.44: 4 degrees either side is in, 7 is out
    assert!(in_deep_sky(90.0, 23.44 + 4.0, &[]));
    assert!(in_deep_sky(90.0, 23.44 - 4.0, &[]));
    assert!(!in_deep_sky(90.0, 23.44 + 7.0, &[]));
    assert!(!in_deep_sky(90.0, 0.0, &[]));
    // a target 1.9 degrees away is in, 2.1 is out (RA 0 Dec 10 is 10 degrees from the vernal point: out)
    assert!(
        in_deep_sky(0.0, 4.9, &[]),
        "on the vernal point the band is the same as the disc"
    );
    assert!(in_deep_sky(1.0, 1.0, &t) && !in_deep_sky(10.0, 20.0, &t));
    let far = [[0.0, 1.0, 0.0]]; // RA 90, Dec 0
    assert!(in_deep_sky(90.0, 1.9, &far));
    assert!(!in_deep_sky(90.0, 2.1, &far));
}

#[test]
fn it_is_deterministic_and_refuses_without_the_flag() {
    assert_eq!(build(true).unwrap(), build(true).unwrap());
    assert!(build(false).is_err());
}

#[test]
fn the_reader_takes_the_deep_pack_as_an_add_on_without_dropping_the_base() {
    use skyview_core::packfmt::manifest::Manifest;
    let out: HashMap<String, Vec<u8>> = build(true).unwrap().into_iter().collect();
    // a base pack of one star file, made by hand
    let base_stars = skyview_core::packfmt::stars::write(
        &[skyview_core::packfmt::stars::RawStar {
            id: 7,
            ra_deg: 10.0,
            dec_deg: 10.0,
            mag: 3.0,
            bv: None,
        }],
        1,
        0,
        -2.0,
        6.5,
    );
    let mut bm = Manifest::parse(&out["manifest.json"]).unwrap();
    bm.files.clear();
    bm.files.push(skyview_core::packfmt::manifest::FileEntry {
        path: "stars-L0.svs".into(),
        role: "stars".into(),
        sha256: skyview_core::packfmt::sha256_hex(&base_stars),
        bytes: base_stars.len() as u64,
        sources: vec!["esa-hipparcos".into()],
        ..Default::default()
    });
    let mut r = PackReader::new();
    r.feed_manifest(bm.to_json().as_bytes()).unwrap();
    r.feed_file("stars-L0.svs", &base_stars).unwrap();
    assert!(r.feed_manifest_add(b"{}").is_err());
    assert!(
        PackReader::new()
            .feed_manifest_add(&out["manifest.json"])
            .is_err(),
        "no base yet"
    );
    // the add-on lists the same ESA sources as the base: shared, not refused
    let req = r.feed_manifest_add(&out["manifest.json"]).unwrap();
    assert!(
        req.iter().any(|q| q.path == "stars-L2.svs")
            && req.iter().all(|q| q.path != "stars-L0.svs")
    );
    for q in &req {
        r.feed_file(&q.path, &out[&q.path]).unwrap();
    }
    assert_eq!(r.sky().stars.len(), 1 + 3, "the base star is still there");
    // fed again: the same files under the same paths are kept once, nothing new to fetch
    assert!(r
        .feed_manifest_add(&out["manifest.json"])
        .unwrap()
        .is_empty());
    // a known path with other bytes is refused
    let mut other = Manifest::parse(&out["manifest.json"]).unwrap();
    other.files[0].sha256 = "0".repeat(64);
    assert!(r.feed_manifest_add(other.to_json().as_bytes()).is_err());
}
