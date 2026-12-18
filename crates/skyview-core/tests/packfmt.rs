//! Pack format tests: HEALPix, round trips, determinism, tile caps, the reader interface, and fuzz/property tests with
//! malformed input (never a panic, never a coordinate out of range).
use proptest::prelude::*;
use skyview_core::pack::{Pack, Rng};
use skyview_core::packfmt::healpix::*;
use skyview_core::packfmt::lines::{self, Constellation};
use skyview_core::packfmt::manifest::{safe_path, FileEntry, Manifest, Source};
use skyview_core::packfmt::objects::{self, kind, ObjectRec};
use skyview_core::packfmt::stars::{self, RawStar};
use skyview_core::packfmt::*;

fn random_stars(n: usize, seed: u32) -> Vec<RawStar> {
    let mut r = Rng::new(seed);
    (0..n)
        .map(|i| RawStar {
            id: 1000 + i as u32,
            ra_deg: r.f64() * 360.0,
            dec_deg: (r.f64() * 2.0 - 1.0).asin().to_degrees(),
            mag: -1.0 + r.f64() * 10.0,
            bv: if r.f64() < 0.9 {
                Some(-0.3 + r.f64() * 2.0)
            } else {
                None
            },
        })
        .collect()
}
fn in_range(ra: f64, dec: f64) -> bool {
    ra.is_finite() && dec.is_finite() && (0.0..360.0).contains(&ra) && (-90.0..=90.0).contains(&dec)
}

// ---------- HEALPix ----------
#[test]
fn healpix_centres_map_back_to_their_tile_and_tiles_are_distinct() {
    for order in 0..=5u8 {
        let n = npix(order);
        assert_eq!(n, 12 * 4u32.pow(order as u32));
        for p in 0..n {
            let (ra, dec) = pix2ang_nest(order, p);
            assert!(in_range(ra, dec), "order {order} pix {p}: {ra} {dec}");
            assert_eq!(ang2pix_nest(order, ra, dec), p, "order {order} pix {p}");
        }
    }
}
#[test]
fn healpix_tiles_have_equal_area() {
    // uniform random points on the sphere fall into the 192 tiles of order 2 in equal numbers (within sampling noise)
    let order = 2;
    let n = npix(order) as usize;
    let mut counts = vec![0u32; n];
    let mut r = Rng::new(5);
    let total = 192 * 2000;
    for _ in 0..total {
        let (ra, dec) = (r.f64() * 360.0, (r.f64() * 2.0 - 1.0).asin().to_degrees());
        counts[ang2pix_nest(order, ra, dec) as usize] += 1;
    }
    let mean = total as f64 / n as f64;
    for (i, c) in counts.iter().enumerate() {
        assert!(
            (*c as f64 - mean).abs() < 5.0 * mean.sqrt(),
            "tile {i}: {c} vs {mean}"
        );
    }
}
#[test]
fn healpix_poles_and_wrap() {
    assert!(ang2pix_nest(2, 10.0, 90.0) < 4 * 16);
    assert!(ang2pix_nest(2, 10.0, -90.0) >= 8 * 16);
    assert_eq!(ang2pix_nest(3, 0.0, 10.0), ang2pix_nest(3, 360.0, 10.0));
    assert_eq!(ang2pix_nest(3, f64::NAN, 10.0), 0);
}
proptest! {
    #[test]
    fn healpix_never_panics_and_stays_in_range(ra in any::<f64>(), dec in any::<f64>(), order in 0u8..20) {
        let p = ang2pix_nest(order, ra, dec);
        prop_assert!(p < npix(order.min(MAX_ORDER)));
        let (r2, d2) = pix2ang_nest(order, p);
        prop_assert!(in_range(r2, d2));
    }
}

// ---------- quantisation ----------
proptest! {
    #[test]
    fn angles_quantise_within_range_and_precision(ra in -1.0e6f64..1.0e6, dec in -200.0f64..200.0) {
        let (r, d) = (ra_from_q(ra_to_q(ra)), dec_from_q(dec_to_q(dec)));
        prop_assert!(in_range(r, d));
        let dr = (r - ra.rem_euclid(360.0)).abs();
        prop_assert!(dr.min(360.0 - dr) < 1e-6);
        prop_assert!((d - dec.clamp(-90.0, 90.0)).abs() < 1e-6);
    }
    #[test]
    fn any_u32_decodes_in_range(q in any::<u32>()) {
        prop_assert!(in_range(ra_from_q(q), dec_from_q(q)));
    }
}

// ---------- stars ----------
#[test]
fn star_file_round_trips_and_is_deterministic() {
    let s = random_stars(3000, 1);
    let a = stars::write(&s, 2, 0, -2.0, 9.0);
    let mut shuffled = s.clone();
    shuffled.reverse();
    assert_eq!(
        a,
        stars::write(&shuffled, 2, 0, -2.0, 9.0),
        "input order must not matter"
    );
    let f = stars::parse(&a).unwrap();
    assert_eq!(f.stars.len(), 3000);
    assert_eq!(f.header.order, 2);
    let mut by_id: std::collections::HashMap<u32, &RawStar> = std::collections::HashMap::new();
    for x in &s {
        by_id.insert(x.id, x);
    }
    for g in &f.stars {
        let o = by_id[&g.id];
        assert!((g.ra_deg - o.ra_deg).abs() < 1e-6 || (g.ra_deg - o.ra_deg).abs() > 359.999);
        assert!((g.dec_deg - o.dec_deg).abs() < 1e-6);
        assert!((g.mag - o.mag).abs() < 6e-4);
        assert_eq!(g.bv.is_some(), o.bv.is_some());
        if let (Some(a), Some(b)) = (g.bv, o.bv) {
            assert!((a - b).abs() < 6e-3);
        }
    }
    assert!(f.stars.windows(1).all(|_| true));
}
#[test]
fn tiles_in_cap_never_miss_a_star() {
    let s = random_stars(4000, 2);
    let bytes = stars::write(&s, 2, 0, -2.0, 9.0);
    let (h, dir) = stars::parse_prefix(&bytes).unwrap();
    let all = stars::parse(&bytes).unwrap();
    let mut r = Rng::new(9);
    for _ in 0..200 {
        let (ra, dec) = (r.f64() * 360.0, (r.f64() * 2.0 - 1.0).asin().to_degrees());
        let rad = 1.0 + r.f64() * 40.0;
        let tiles = stars::tiles_in_cap(&h, &dir, ra, dec, rad);
        let mut seen = 0;
        for (i, _) in dir.iter().enumerate() {
            if tiles.contains(&(i as u32)) {
                let (a, b) = stars::tile_range(&h, &dir, i).unwrap();
                seen += stars::parse_tile(&bytes[a..b]).unwrap().len();
            }
        }
        let inside = all
            .stars
            .iter()
            .filter(|x| stars::sep_deg(ra, dec, x.ra_deg, x.dec_deg) <= rad)
            .count();
        let covered = all
            .stars
            .iter()
            .filter(|x| stars::sep_deg(ra, dec, x.ra_deg, x.dec_deg) <= rad)
            .filter(|x| {
                let t = ang2pix_nest(2, x.ra_deg, x.dec_deg);
                tiles.contains(&t)
            })
            .count();
        assert_eq!(
            inside, covered,
            "a star inside the cap is in a returned tile"
        );
        assert!(seen >= inside);
    }
}
#[test]
fn tile_range_matches_the_directory() {
    let s = random_stars(500, 3);
    let bytes = stars::write(&s, 1, 0, -2.0, 9.0);
    let (h, dir) = stars::parse_prefix(&bytes[..stars::prefix_len(1)]).unwrap();
    let total: usize = (0..dir.len())
        .map(|i| {
            let (a, b) = stars::tile_range(&h, &dir, i).unwrap();
            (b - a) / stars::RECORD_LEN
        })
        .sum();
    assert_eq!(total, 500);
}

// ---------- objects, lines, names ----------
fn sample_objects() -> Vec<ObjectRec> {
    vec![
        ObjectRec {
            ra_deg: 250.42,
            dec_deg: 36.46,
            mag: Some(5.8),
            major_arcmin: Some(20.0),
            minor_arcmin: Some(20.0),
            pa_deg: None,
            kind: kind::GLOBULAR,
            constellation: Some("Her"),
            opacity: None,
            names: vec![
                "NGC 6205".into(),
                "M 13".into(),
                "Hercules Globular Cluster".into(),
            ],
        },
        ObjectRec {
            ra_deg: 10.68,
            dec_deg: 41.27,
            mag: Some(3.4),
            major_arcmin: Some(190.0),
            minor_arcmin: Some(60.0),
            pa_deg: Some(35.0),
            kind: kind::GALAXY,
            constellation: Some("And"),
            opacity: None,
            names: vec!["NGC 224".into(), "M 31".into(), "Andromeda Galaxy".into()],
        },
        ObjectRec {
            ra_deg: 1.0,
            dec_deg: -1.0,
            mag: None,
            major_arcmin: None,
            minor_arcmin: None,
            pa_deg: None,
            kind: kind::OTHER,
            constellation: None,
            opacity: None,
            names: vec!["IC 1".into()],
        },
    ]
}
#[test]
fn a_dark_nebulas_opacity_round_trips_and_an_out_of_range_one_is_dropped() {
    let mk = |q: Option<u8>| ObjectRec {
        ra_deg: 88.0,
        dec_deg: 2.0,
        mag: None,
        major_arcmin: Some(23.6),
        minor_arcmin: Some(23.6),
        pa_deg: None,
        kind: kind::DARK_NEBULA,
        constellation: None,
        opacity: q,
        names: vec!["LDN 1622".into()],
    };
    for (put, got) in [
        (Some(6), Some(6)),
        (Some(1), Some(1)),
        (None, None),
        (Some(0), None),
        (Some(9), None),
    ] {
        let o = objects::parse(&objects::write(&[mk(put)])).unwrap();
        assert_eq!(
            (o[0].opacity, o[0].kind),
            (got, kind::DARK_NEBULA),
            "{put:?}"
        );
    }
    // the second reserved field stays zero and the record length is unchanged: an older reader that skips both still reads the file
    assert_eq!(
        objects::write(&[mk(Some(3))]).len(),
        16 + objects::RECORD_LEN + "LDN 1622".len()
    );
}
#[test]
fn objects_round_trip_sorted_by_magnitude() {
    let b = objects::write(&sample_objects());
    assert_eq!(
        b,
        objects::write(&sample_objects().into_iter().rev().collect::<Vec<_>>())
    );
    let o = objects::parse(&b).unwrap();
    assert_eq!(o.len(), 3);
    assert_eq!(o[0].names[1], "M 31");
    assert_eq!(o[0].constellation, Some("And"));
    assert_eq!(o[0].pa_deg, Some(35.0));
    assert!((o[0].major_arcmin.unwrap() - 190.0).abs() < 0.06);
    assert_eq!(o[1].names[0], "NGC 6205");
    assert_eq!(o[2].mag, None);
    assert_eq!(objects::constellation_index("her"), 39);
}
fn sample_lines() -> Vec<Constellation> {
    vec![Constellation {
        abbr: "Ori".into(),
        name: "Orion".into(),
        label: (83.0, 0.0),
        lines: vec![
            vec![(88.8, 7.4), (83.0, -0.3)],
            vec![(78.6, -8.2), (81.3, 6.3), (88.8, 7.4)],
        ],
        bounds: vec![vec![
            (70.0, 22.0),
            (95.0, 22.0),
            (95.0, -11.0),
            (70.0, -11.0),
        ]],
    }]
}
#[test]
fn lines_round_trip() {
    let b = lines::write(&sample_lines());
    let c = lines::parse(&b).unwrap();
    assert_eq!(c[0].abbr, "Ori");
    assert_eq!(c[0].lines.len(), 2);
    assert_eq!(c[0].bounds[0].len(), 4);
    assert!((c[0].lines[0][0].0 - 88.8).abs() < 1e-6);
}

// ---------- manifest and the reader interface ----------
fn build_pack() -> (Vec<(String, Vec<u8>)>, Vec<u8>) {
    let files: Vec<(String, &str, Vec<u8>, bool)> = vec![
        (
            "stars-0.svs".into(),
            "stars",
            stars::write(&random_stars(800, 4), 1, 0, -2.0, 6.5),
            false,
        ),
        (
            "stars-1.svs".into(),
            "stars",
            stars::write(
                &random_stars(900, 5)
                    .into_iter()
                    .map(|mut s| {
                        s.id += 100_000;
                        s
                    })
                    .collect::<Vec<_>>(),
                1,
                1,
                6.5,
                9.0,
            ),
            true,
        ),
        (
            "objects.svo".into(),
            "objects",
            objects::write(&sample_objects()),
            false,
        ),
        (
            "lines.svl".into(),
            "lines",
            lines::write(&sample_lines()),
            false,
        ),
    ];
    let m = Manifest {
        format: FORMAT.into(),
        format_version: 1,
        pack_version: "test".into(),
        generated: "2026-12-16".into(),
        notice: String::new(),
        name: "test".into(),
        star_id_scheme: "HIP".into(),
        sources: vec![Source {
            id: "t".into(),
            name: "test".into(),
            spdx: "CC0-1.0".into(),
            license: "CC0".into(),
            attribution: "none".into(),
            ..Default::default()
        }],
        files: files
            .iter()
            .map(|(p, r, b, opt)| FileEntry {
                path: p.clone(),
                role: r.to_string(),
                sha256: sha256_hex(b),
                bytes: b.len() as u64,
                sources: vec!["t".into()],
                optional: *opt,
                ..Default::default()
            })
            .collect(),
    };
    let mut all: Vec<(String, Vec<u8>)> = files.into_iter().map(|(p, _, b, _)| (p, b)).collect();
    let mj = m.to_json().into_bytes();
    all.push(("manifest.json".into(), mj.clone()));
    (all, mj)
}
#[test]
fn the_reader_loads_a_pack_through_the_host_interface() {
    let (files, _) = build_pack();
    let fetch = |p: &str| {
        files
            .iter()
            .find(|f| f.0 == p)
            .map(|f| f.1.clone())
            .ok_or(PackError::Invalid("404".into()))
    };
    let base = PackReader::load_with(&fetch, false).unwrap();
    assert_eq!(base.sky().stars.len(), 800);
    assert_eq!(
        base.missing().len(),
        1,
        "the optional layer is not loaded yet"
    );
    let all = PackReader::load_with(&fetch, true).unwrap();
    assert_eq!(all.sky().stars.len(), 1700);
    assert_eq!(all.sky().objects.len(), 3);
    assert_eq!(all.sky().constellations.len(), 1);
    assert_eq!(all.sky().stars().len(), 1700, "usable as a Pack");
}
#[test]
fn the_reader_refuses_wrong_bytes_and_unknown_files() {
    let (files, mj) = build_pack();
    let mut r = PackReader::new();
    r.feed_manifest(&mj).unwrap();
    let mut bad = files[0].1.clone();
    bad[40] ^= 1;
    assert!(matches!(
        r.feed_file(&files[0].0, &bad),
        Err(PackError::Checksum(_))
    ));
    assert!(r.feed_file("nope.bin", &files[0].1).is_err());
    assert!(r.sky().stars.is_empty(), "a refused file changes nothing");
    assert!(r.feed_file(&files[0].0, &files[0].1).is_ok());
    assert!(
        PackReader::new().feed_file("a", b"").is_err(),
        "no manifest yet"
    );
}
#[test]
fn manifest_rules() {
    assert!(
        safe_path("a/b.svs")
            && !safe_path("../x")
            && !safe_path("/x")
            && !safe_path("a\\b")
            && !safe_path("a//b")
            && !safe_path("")
            && !safe_path("c:x")
    );
    let (_, mj) = build_pack();
    let s = String::from_utf8(mj).unwrap();
    assert!(Manifest::parse(
        s.replace("\"format_version\": 1", "\"format_version\": 2")
            .as_bytes()
    )
    .is_err());
    assert!(Manifest::parse(s.replace("stars-0.svs", "../stars-0.svs").as_bytes()).is_err());
    assert!(Manifest::parse(s.replace("\"skyview-pack\"", "\"other\"").as_bytes()).is_err());
    let mut v: serde_json::Value = serde_json::from_str(&s).unwrap();
    v["files"][0]["sources"] = serde_json::json!(["zzz"]);
    assert!(
        Manifest::parse(v.to_string().as_bytes()).is_err(),
        "a file naming an unknown source"
    );
    assert!(Manifest::parse(b"{}").is_err());
    assert!(Manifest::parse(&[0xff; 100]).is_err());
}

// ---------- fuzz: arbitrary and mutated bytes ----------
fn check_all(b: &[u8]) {
    if let Ok(f) = stars::parse(b) {
        for s in &f.stars {
            assert!(in_range(s.ra_deg, s.dec_deg) && s.mag.is_finite());
        }
    }
    let _ = stars::parse_prefix(b);
    let _ = stars::parse_tile(b);
    if let Ok(o) = objects::parse(b) {
        for x in &o {
            assert!(in_range(x.ra_deg, x.dec_deg));
            assert!(x.names.iter().all(|n| !n.is_empty()));
        }
    }
    if let Ok(c) = lines::parse(b) {
        for k in &c {
            assert!(in_range(k.label.0, k.label.1));
            for l in k.lines.iter().chain(&k.bounds) {
                assert!(l.iter().all(|p| in_range(p.0, p.1)));
            }
        }
    }
    let _ = names::parse(b);
    let _ = Manifest::parse(b);
    let mut r = PackReader::new();
    let _ = r.feed_manifest(b);
}
use skyview_core::packfmt::names;
proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]
    #[test]
    fn arbitrary_bytes_never_panic(b in proptest::collection::vec(any::<u8>(), 0..600)) { check_all(&b); }

    #[test]
    fn arbitrary_bytes_after_a_valid_header_never_panic(tail in proptest::collection::vec(any::<u8>(), 0..400), which in 0usize..4) {
        let magic: &[u8; 4] = [b"SVST", b"SVOB", b"SVLN", b"SVNM"][which];
        let mut b = magic.to_vec();
        b.extend([1, 0, 0, 0]);
        b.extend(tail);
        check_all(&b);
    }

    #[test]
    fn mutated_valid_files_never_panic(seed in any::<u32>(), flips in proptest::collection::vec((any::<usize>(), any::<u8>()), 1..12), cut in any::<usize>(), which in 0usize..3) {
        let base = match which {
            0 => stars::write(&random_stars(60, seed), 1, 0, -2.0, 9.0),
            1 => objects::write(&sample_objects()),
            _ => lines::write(&sample_lines()),
        };
        let mut b = base.clone();
        for (i, v) in flips { let n = b.len(); b[i % n] ^= v; }
        check_all(&b);
        b.truncate(cut % (base.len() + 1));
        check_all(&b);
    }
}
#[test]
fn huge_counts_do_not_allocate() {
    // header claims 4 billion records in a 40-byte file
    let mut b = b"SVST".to_vec();
    b.extend([1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
    b.extend(u32::MAX.to_le_bytes());
    b.extend(192u32.to_le_bytes());
    b.extend([0u8; 8]);
    assert!(stars::parse(&b).is_err());
    let mut o = b"SVOB".to_vec();
    o.extend([1, 0, 0, 0]);
    o.extend(u32::MAX.to_le_bytes());
    o.extend(u32::MAX.to_le_bytes());
    assert!(objects::parse(&o).is_err());
    let mut n = b"SVNM".to_vec();
    n.extend([1, 0, 0, 0]);
    n.extend(u32::MAX.to_le_bytes());
    n.extend([0u8; 4]);
    assert!(names::parse(&n).is_err());
}
#[test]
fn names_round_trip_and_clean() {
    use names::StarName;
    let b = names::write(&[
        StarName {
            star_id: 91262,
            kind: 0,
            name: "Vega".into(),
        },
        StarName {
            star_id: 5,
            kind: 0,
            name: "A\u{7}B".into(),
        },
    ]);
    let v = names::parse(&b).unwrap();
    assert_eq!(v[1].name, "Vega");
    assert_eq!(v[0].name, "AB", "control characters are dropped");
}
