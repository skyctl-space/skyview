//! Hostile inputs (security review F6, F7): every way the host or a pack hands bytes or text to the core is fed enormous counts,
//! truncated files, NaN and infinity, invalid UTF-8, deeply nested JSON and enormous strings, from fixed seeds (no randomness: a
//! failure is the same failure tomorrow). Each case must not panic, must stay within a memory and a time bound, and must give
//! either an error or a value that obeys the documented ranges.
//!
//! One test function runs all the cases in turn, because the memory bound is measured with a counting allocator for the whole
//! process: two tests in parallel would measure each other.
use skyview_core::comets::{parse_comets, MAX_COMETS, MAX_COMETS_JSON};
use skyview_core::coords::{parse_dec, parse_degrees, parse_ra, parse_ra_with, BareUnit};
use skyview_core::limits::*;
use skyview_core::pack::{BinPack, Pack, Rng, StarRec};
use skyview_core::packfmt::manifest::{FileEntry, Manifest};
use skyview_core::packfmt::{sha256_hex, PackReader};
use skyview_core::satellites::{parse_satellites, MAX_SATELLITES, MAX_SATELLITES_JSON};
use skyview_core::userobjects::parse_user_objects;
use skyview_core::{Layers, ListState, Theme};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let now = LIVE.fetch_add(l.size(), Relaxed) + l.size();
        PEAK.fetch_max(now, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        if new > l.size() {
            let now = LIVE.fetch_add(new - l.size(), Relaxed) + new - l.size();
            PEAK.fetch_max(now, Relaxed);
        } else {
            LIVE.fetch_sub(l.size() - new, Relaxed);
        }
        unsafe { System.realloc(p, l, new) }
    }
}
#[global_allocator]
static A: Counting = Counting;

/// Memory over what was live before, in bytes: the most any one hostile case may hold at once.
const MEMORY_BOUND: usize = 192 << 20;
/// A case that takes longer is a time bomb (a debug build on a slow runner is far below it).
const TIME_BOUND: Duration = Duration::from_secs(10);

fn bounded<R>(what: &str, f: impl FnOnce() -> R) -> R {
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);
    let t = Instant::now();
    let r = f();
    let (took, used) = (t.elapsed(), PEAK.load(Relaxed).saturating_sub(base));
    assert!(took < TIME_BOUND, "{what}: took {took:?}");
    assert!(
        used < MEMORY_BOUND,
        "{what}: held {} MiB at once",
        used >> 20
    );
    r
}

/// Up to `max` bytes of noise, made valid UTF-8 the way the wasm boundary does it (lossily).
fn lossy(rng: &mut Rng, max: usize) -> String {
    let n = (rng.next_u32() as usize) % max;
    let b: Vec<u8> = (0..n).map(|_| rng.next_u32() as u8).collect();
    String::from_utf8_lossy(&b).into_owned()
}

fn star(id: u32, ra: f32, dec: f32, mag: f32) -> Vec<u8> {
    let mut o = id.to_le_bytes().to_vec();
    for v in [ra, dec, mag] {
        o.extend(v.to_le_bytes());
    }
    o.push(3);
    o
}
fn svp1(stars: &[Vec<u8>], segs: u32) -> Vec<u8> {
    let mut o = b"SVP1".to_vec();
    o.extend((stars.len() as u32).to_le_bytes());
    for s in stars {
        o.extend(s);
    }
    o.extend(segs.to_le_bytes());
    o
}

fn the_svp1_reader() {
    // counts that cannot be true: no allocation up front for them, an error back
    for n in [u32::MAX, 0x7FFF_FFFF, 0x0F00_0000, 1 << 24] {
        let mut b = b"SVP1".to_vec();
        b.extend(n.to_le_bytes());
        b.extend([0u8; 16]);
        assert!(bounded("svp1 count", || BinPack::parse(&b)).is_err());
    }
    // a segment count that cannot be true
    for m in [u32::MAX, 0x2000_0000] {
        let b = svp1(&[star(1, 1.0, 1.0, 5.0)], m);
        assert!(bounded("svp1 segments", || BinPack::parse(&b)).is_err());
    }
    // NaN and infinity in any of the three numbers (a NaN magnitude used to panic the star sort)
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for k in 0..3 {
            let mut v = [10.0f32, 20.0, 5.0];
            v[k] = bad;
            let b = svp1(&[star(1, 1.0, 1.0, 5.0), star(2, v[0], v[1], v[2])], 0);
            assert!(
                bounded("svp1 nan", || BinPack::parse(&b)).is_err(),
                "{bad} at {k}"
            );
        }
    }
    // every truncation of a valid pack is an error or a complete pack, never a panic
    let valid = svp1(
        &(0..40)
            .map(|i| star(i, i as f32, 0.5 * i as f32 - 10.0, i as f32 / 4.0))
            .collect::<Vec<_>>(),
        0,
    );
    assert!(BinPack::parse(&valid).is_ok());
    for cut in 0..valid.len() {
        let _ = bounded("svp1 cut", || BinPack::parse(&valid[..cut]));
    }
    // seeded noise after the magic, and byte flips of a valid pack: whatever parses must also load into a scene
    let mut r = Rng::new(0x5EED_0001);
    for i in 0..400 {
        let mut b = valid.clone();
        if i % 2 == 0 {
            let n = (r.next_u32() % 300) as usize;
            b.truncate(8);
            b.extend((0..n).map(|_| r.next_u32() as u8));
        } else {
            for _ in 0..(1 + r.next_u32() % 8) {
                let at = (r.next_u32() as usize) % b.len();
                b[at] ^= 1 << (r.next_u32() % 8);
            }
        }
        if let Ok(p) = bounded("svp1 noise", || BinPack::parse(&b)) {
            let s: Vec<StarRec> = p.stars();
            assert!(s
                .iter()
                .all(|x| x.ra.is_finite() && x.dec.is_finite() && x.mag.is_finite()));
            let _ = skyview_core::Scene::from_pack(&p);
        }
    }
}

fn the_pack_reader() {
    // a manifest above its cap is refused unread
    let big = vec![b' '; (skyview_core::packfmt::manifest::MAX_MANIFEST_BYTES) + 1];
    assert!(bounded("manifest cap", || PackReader::new().feed_manifest(&big)).is_err());
    // deep nesting and noise as a manifest
    let deep = format!("{}{}", "[".repeat(200_000), "]".repeat(200_000));
    assert!(bounded("manifest deep", || PackReader::new()
        .feed_manifest(deep.as_bytes()))
    .is_err());
    let mut r = Rng::new(0x5EED_0002);
    for _ in 0..200 {
        let n = (r.next_u32() % 400) as usize;
        let b: Vec<u8> = (0..n).map(|_| r.next_u32() as u8).collect();
        let _ = bounded("manifest noise", || PackReader::new().feed_manifest(&b));
    }
    // a hostile file that the manifest vouches for (the hash is right, so the parser runs on it): each role, noise after the magic
    for (role, magic) in [
        ("stars", b"SVST"),
        ("objects", b"SVOB"),
        ("names", b"SVNM"),
        ("lines", b"SVLN"),
        ("images", b"SVIM"),
        ("tiles", b"SVTL"),
    ] {
        for round in 0..60 {
            let mut body = magic.to_vec();
            body.extend([1, 0, 0, 0]);
            let n = (r.next_u32() % 200) as usize;
            body.extend((0..n).map(|_| {
                if round % 3 == 0 {
                    0xFF
                } else {
                    r.next_u32() as u8
                }
            }));
            let m = Manifest {
                format: "skyview-pack".into(),
                format_version: 1,
                pack_version: "0".into(),
                generated: "2026-12-16".into(),
                files: vec![FileEntry {
                    path: "f.bin".into(),
                    role: role.into(),
                    sha256: sha256_hex(&body),
                    bytes: body.len() as u64,
                    ..Default::default()
                }],
                ..Default::default()
            };
            let mut rd = PackReader::new();
            if rd.feed_manifest(m.to_json().as_bytes()).is_ok() {
                let _ = bounded("reader hostile file", || rd.feed_file("f.bin", &body));
            }
        }
    }
}

fn user_objects_json() {
    let one = |i: usize| format!(r#"{{"id":"user:o{i}","name":"n","ra_deg":10,"dec_deg":-10}}"#);
    // over the byte cap: refused BEFORE it is parsed, so even text that is not JSON gets the size answer
    let over = "x".repeat(MAX_OBJECTS_JSON + 1);
    let e = bounded("objects over cap", || parse_user_objects(&over)).unwrap_err();
    assert!(e.contains("at most"), "{e}");
    // too many objects inside the byte cap
    let many = format!("[{}]", (0..20_001).map(one).collect::<Vec<_>>().join(","));
    assert!(many.len() < MAX_OBJECTS_JSON);
    assert!(bounded("objects many", || parse_user_objects(&many))
        .unwrap_err()
        .contains("at most"));
    // the most it may hold
    let ok = format!("[{}]", (0..20_000).map(one).collect::<Vec<_>>().join(","));
    assert_eq!(
        bounded("objects max", || parse_user_objects(&ok))
            .unwrap()
            .len(),
        20_000
    );
    // deep nesting: serde_json refuses past its depth limit, no stack overflow
    for depth in [200, 5_000, 300_000] {
        let deep = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(bounded("objects deep", || parse_user_objects(&deep)).is_err());
        let inner = format!(r#"[{{"id":"user:a","name":{deep},"ra_deg":1,"dec_deg":1}}]"#);
        assert!(bounded("objects deep field", || parse_user_objects(&inner)).is_err());
    }
    // one enormous string in each text field
    let huge = "A".repeat(3 << 20);
    for field in ["id", "name", "kind", "note"] {
        let mut o = serde_json::json!({"id":"user:a","name":"n","ra_deg":1,"dec_deg":1});
        o[field] = huge.clone().into();
        let j = format!("[{o}]");
        assert!(
            bounded("objects huge string", || parse_user_objects(&j)).is_err(),
            "{field}"
        );
    }
    // numbers that are not numbers (JSON has no NaN; a huge exponent is an error or out of range)
    for v in [
        "NaN",
        "Infinity",
        "-Infinity",
        "1e999",
        "-1e999",
        "1e308",
        "null",
        "\"12\"",
        "[1]",
        "true",
        "0x10",
    ] {
        for field in ["ra_deg", "dec_deg", "size_arcmin", "mag"] {
            let mut j = String::from(r#"[{"id":"user:a","name":"n","ra_deg":1,"dec_deg":1,"#);
            j = j.replace(&format!("\"{field}\":1,"), "");
            j.push_str(&format!("\"{field}\":{v}}}]"));
            if let Ok(list) = bounded("objects number", || parse_user_objects(&j)) {
                for o in list {
                    assert!(o.ra_deg.is_finite() && (0.0..360.0).contains(&o.ra_deg));
                    assert!(o.dec_deg.is_finite() && (-90.0..=90.0).contains(&o.dec_deg));
                    assert!(o
                        .size_arcmin
                        .is_none_or(|s| s.is_finite() && (0.0..=600.0).contains(&s)));
                    assert!(o
                        .mag
                        .is_none_or(|m| m.is_finite() && (-30.0..=60.0).contains(&m)));
                }
            }
        }
    }
    // seeded mutations of a valid text, with invalid UTF-8 made valid the way the wasm boundary does (lossily)
    let valid = format!("[{},{}]", one(1), one(2));
    let mut r = Rng::new(0x5EED_0003);
    for _ in 0..1500 {
        let mut b = valid.clone().into_bytes();
        for _ in 0..(1 + r.next_u32() % 6) {
            let at = (r.next_u32() as usize) % b.len();
            match r.next_u32() % 3 {
                0 => b[at] = r.next_u32() as u8,
                1 => {
                    b.remove(at);
                }
                _ => b.insert(at, r.next_u32() as u8),
            }
        }
        let s = String::from_utf8_lossy(&b).into_owned();
        if let Ok(list) = bounded("objects mutated", || parse_user_objects(&s)) {
            assert!(list
                .iter()
                .all(|o| o.id.starts_with("user:") && (0.0..360.0).contains(&o.ra_deg)));
        }
    }
    let noise = lossy(&mut r, 100_000);
    assert!(bounded("objects noise", || parse_user_objects(&noise)).is_err());
}

fn list_json() {
    let over = " ".repeat(MAX_LIST_JSON + 1);
    assert!(bounded("list over cap", || ListState::parse(&over))
        .unwrap_err()
        .contains("at most"));
    let ids = |n: usize, len: usize| {
        let id = format!("dso:{}", "N".repeat(len));
        format!(r#"{{"ids":[{}]}}"#, vec![format!("\"{id}\""); n].join(","))
    };
    assert_eq!(
        bounded("list max", || ListState::parse(&ids(5_000, 20)))
            .unwrap()
            .ids
            .len(),
        5_000
    );
    assert!(bounded("list 5001", || ListState::parse(&ids(5_001, 5))).is_err());
    assert!(bounded("list long id", || ListState::parse(&ids(2, 200_000))).is_err());
    for depth in [200, 300_000] {
        let deep = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let j = format!(r#"{{"ids":{deep}}}"#);
        assert!(bounded("list deep", || ListState::parse(&j)).is_err());
    }
    // wrong types are skipped or ignored, never a panic; next is only ever a small index
    for j in [
        r#"{"ids":[1,null,{"a":1},["x"],"user:a"],"next":-1,"path":"yes"}"#,
        r#"{"ids":"user:a"}"#,
        r#"{"next":1e999}"#,
        r#"{"next":18446744073709551615}"#,
        r#"[]"#,
        r#"null"#,
    ] {
        let _ = bounded("list types", || ListState::parse(j));
    }
    let mut r = Rng::new(0x5EED_0004);
    for _ in 0..800 {
        let s = lossy(&mut r, 200);
        let _ = bounded("list noise", || ListState::parse(&s));
    }
}

fn other_json() {
    let over = format!("{{\"a\":\"{}\"}}", "x".repeat(MAX_SMALL_JSON));
    assert!(bounded("theme over cap", || Theme::from_json(&over))
        .unwrap_err()
        .contains("at most"));
    assert!(bounded("layers over cap", || Layers::from_json(&over))
        .unwrap_err()
        .contains("at most"));
    let mut l = skyview_core::landscape::LandscapeParams::default();
    assert!(bounded("landscape over cap", || l.merge_json(&over))
        .unwrap_err()
        .contains("at most"));
    let deep = format!("{}{}", "{\"a\":".repeat(30_000), "1");
    let deep = format!("{deep}{}", "}".repeat(30_000));
    let _ = bounded("theme deep", || Theme::from_json(&deep));
    let _ = bounded("layers deep", || Layers::from_json(&deep));
    let mut r = Rng::new(0x5EED_0005);
    for _ in 0..300 {
        let s = lossy(&mut r, 300);
        let _ = bounded("theme noise", || Theme::from_json(&s));
        let _ = bounded("layers noise", || Layers::from_json(&s));
        let _ = bounded("landscape noise", || l.merge_json(&s));
    }
}

fn coordinates() {
    let check = |s: &str| {
        bounded("coords", || {
            if let Ok(v) = parse_ra(s) {
                assert!(v.is_finite() && (0.0..360.0).contains(&v), "{s:?} -> {v}");
            }
            if let Ok(v) = parse_ra_with(s, BareUnit::Hours) {
                assert!(v.is_finite() && (0.0..360.0).contains(&v), "{s:?} -> {v}");
            }
            if let Ok(v) = parse_ra_with(s, BareUnit::Degrees) {
                assert!(v.is_finite() && (0.0..360.0).contains(&v), "{s:?} -> {v}");
            }
            if let Ok(v) = parse_dec(s) {
                assert!(v.is_finite() && (-90.0..=90.0).contains(&v), "{s:?} -> {v}");
            }
            if let Ok(v) = parse_degrees(s) {
                assert!(
                    v.is_finite() && (-360.0..=360.0).contains(&v),
                    "{s:?} -> {v}"
                );
            }
        });
    };
    for s in [
        "nan",
        "NaN",
        "inf",
        "-inf",
        "Infinity",
        "1e999",
        "1e-999",
        "0x7fffffff",
        "+",
        "-",
        "−",
        ".",
        ",",
        "..",
        "1..2",
        "٣٤",
        "１２",
        "9999999999999999999999999999",
        "0.000000000000000000000000000001",
        "24h",
        "24h00m00s",
        "-0",
        "+0h",
        "360",
        "360.0000001",
        "90d",
        "-90d0m1s",
        "5h 60m",
        "5h 59m 60s",
        "5 6 7 8 9",
        "5h5h",
        "°",
        "\u{0}",
        "\u{feff}5",
        "5\u{200b}h",
    ] {
        check(s);
    }
    // enormous strings: refused for their length, in constant time
    for s in [
        "9".repeat(10 << 20),
        "5h ".repeat(1 << 20),
        "\u{2212}".repeat(1 << 20),
        " ".repeat(5 << 20) + "5",
    ] {
        check(&s);
    }
    // 64 characters is the longest text there is, at the edge
    for n in [60, 63, 64, 65, 66] {
        check(&"1".repeat(n));
        check(&format!("{}.5", "1".repeat(n)));
    }
    let mut r = Rng::new(0x5EED_0006);
    let alphabet: Vec<char> = "0123456789hHmMsSdD:.,+-\u{2212}\u{b0}\u{2032}\u{2033}' \"nNeEiIfF"
        .chars()
        .collect();
    for _ in 0..4000 {
        let n = (r.next_u32() % 70) as usize;
        let s: String = (0..n)
            .map(|_| alphabet[(r.next_u32() as usize) % alphabet.len()])
            .collect();
        check(&s);
    }
    for _ in 0..500 {
        let s = lossy(&mut r, 100);
        check(&s);
    }
}

fn sat_one(i: usize) -> String {
    format!(
        r#"{{"OBJECT_NAME":"S{i}","NORAD_CAT_ID":{},"EPOCH":"2026-12-15T12:00:00.000","MEAN_MOTION":15.5,"ECCENTRICITY":0.0005,"INCLINATION":51.6,"RA_OF_ASC_NODE":100.0,"ARG_OF_PERICENTER":50.0,"MEAN_ANOMALY":10.0,"BSTAR":0.0001}}"#,
        i + 1
    )
}
fn comet_one(i: usize) -> String {
    format!(
        r#"{{"designation":"C/{i}","epoch_jd":2461000.5,"perihelion_jd":2461010.5,"q_au":1.2,"e":0.98,"incl_deg":40,"node_deg":10,"peri_deg":20,"h_mag":8}}"#
    )
}

/// The two element inputs: caps before parsing, the number of objects bounded before they are built, nesting, huge strings, numbers
/// that are not numbers, seeded mutations; never a panic, and whatever is accepted obeys the documented ranges.
fn satellites_and_comets_json() {
    // over the byte cap: refused before it is parsed
    let e = bounded("sats over cap", || {
        parse_satellites(&"x".repeat(MAX_SATELLITES_JSON + 1))
    })
    .unwrap_err();
    assert!(e.contains("satellites") && e.contains("2097152"), "{e}");
    let e = bounded("comets over cap", || {
        parse_comets(&"x".repeat(MAX_COMETS_JSON + 1))
    })
    .unwrap_err();
    assert!(e.contains("comets") && e.contains("1048576"), "{e}");
    // too many inside the byte cap (and a short text of empty objects must not build a million of them)
    let many = format!(
        "[{}]",
        (0..MAX_SATELLITES + 1)
            .map(sat_one)
            .collect::<Vec<_>>()
            .join(",")
    );
    assert!(many.len() < MAX_SATELLITES_JSON);
    assert!(bounded("sats many", || parse_satellites(&many))
        .unwrap_err()
        .contains("at most"));
    let empties = format!("[{}]", vec!["{}"; 600_000].join(","));
    assert!(empties.len() < MAX_SATELLITES_JSON);
    assert!(bounded("sats empties", || parse_satellites(&empties))
        .unwrap_err()
        .contains("at most"));
    let empties = format!("[{}]", vec!["{}"; 400_000].join(","));
    assert!(bounded("comets empties", || parse_comets(&empties))
        .unwrap_err()
        .contains("at most"));
    let many = format!(
        "[{}]",
        (0..MAX_COMETS + 1)
            .map(comet_one)
            .collect::<Vec<_>>()
            .join(",")
    );
    assert!(many.len() < MAX_COMETS_JSON);
    assert!(bounded("comets many", || parse_comets(&many))
        .unwrap_err()
        .contains("at most"));
    // the most each may hold
    let ok = format!(
        "[{}]",
        (0..MAX_SATELLITES)
            .map(sat_one)
            .collect::<Vec<_>>()
            .join(",")
    );
    assert_eq!(
        bounded("sats max", || parse_satellites(&ok))
            .unwrap()
            .0
            .len(),
        MAX_SATELLITES
    );
    let ok = format!(
        "[{}]",
        (0..MAX_COMETS).map(comet_one).collect::<Vec<_>>().join(",")
    );
    assert_eq!(
        bounded("comets max", || parse_comets(&ok)).unwrap().0.len(),
        MAX_COMETS
    );
    // deep nesting, at the top and inside a field
    for depth in [200, 5_000, 300_000] {
        let deep = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(bounded("sats deep", || parse_satellites(&deep)).is_err());
        assert!(bounded("comets deep", || parse_comets(&deep)).is_err());
        let inner = format!(r#"[{{"OBJECT_NAME":{deep},"NORAD_CAT_ID":1}}]"#);
        assert!(bounded("sats deep field", || parse_satellites(&inner)).is_err());
    }
    // one enormous string in each text field
    let huge = "A".repeat(1 << 20);
    for field in ["OBJECT_NAME", "EPOCH"] {
        let mut o: serde_json::Value = serde_json::from_str(&sat_one(1)).unwrap();
        o[field] = huge.clone().into();
        assert!(
            bounded("sats huge string", || parse_satellites(&format!("[{o}]"))).is_err(),
            "{field}"
        );
    }
    for field in ["designation", "name"] {
        let mut o: serde_json::Value = serde_json::from_str(&comet_one(1)).unwrap();
        o[field] = huge.clone().into();
        assert!(
            bounded("comets huge string", || parse_comets(&format!("[{o}]"))).is_err(),
            "{field}"
        );
    }
    // numbers that are not numbers or not in range, in every numeric field: an error, or a value inside the documented ranges
    let bads = [
        "NaN",
        "Infinity",
        "-Infinity",
        "1e999",
        "-1e999",
        "1e308",
        "-1e308",
        "null",
        "\"12\"",
        "[1]",
        "true",
        "-1",
        "1e-320",
        "0",
    ];
    for field in [
        "NORAD_CAT_ID",
        "MEAN_MOTION",
        "ECCENTRICITY",
        "INCLINATION",
        "RA_OF_ASC_NODE",
        "ARG_OF_PERICENTER",
        "MEAN_ANOMALY",
        "BSTAR",
    ] {
        for v in bads {
            let j: serde_json::Value = serde_json::from_str(&sat_one(1)).unwrap();
            let text = serde_json::to_string(&j).unwrap().replace(
                &format!("\"{field}\":{}", j[field]),
                &format!("\"{field}\":{v}"),
            );
            if let Ok((list, _)) = bounded("sats number", || parse_satellites(&format!("[{text}]")))
            {
                for s in list {
                    assert!(s.epoch_jd.is_finite());
                    let el = s.prop.elements();
                    assert!(
                        (0.0..1.0).contains(&el.ecco) && el.no_kozai > 0.0 && el.bstar.abs() <= 1.0,
                        "{field}={v}"
                    );
                    // and a propagation of what was accepted never panics and is finite or an error
                    for t in [0.0, 1e3, -1e3, 1e9] {
                        if let Ok((r, vel)) = s.prop.propagate(t) {
                            assert!(r.iter().chain(vel.iter()).all(|c| c.is_finite()));
                        }
                    }
                }
            }
        }
    }
    for field in [
        "epoch_jd",
        "perihelion_jd",
        "q_au",
        "e",
        "incl_deg",
        "node_deg",
        "peri_deg",
        "h_mag",
        "k",
    ] {
        for v in bads {
            let j: serde_json::Value = serde_json::from_str(&comet_one(1)).unwrap();
            let text = serde_json::to_string(&j).unwrap();
            let cut = text
                .find(&format!("\"{field}\":"))
                .map(|i| i + field.len() + 3);
            let text = match cut {
                Some(i) => {
                    let end = text[i..].find([',', '}']).unwrap() + i;
                    format!("{}{v}{}", &text[..i], &text[end..])
                }
                None => text.replace('}', &format!(",\"{field}\":{v}}}")),
            };
            if let Ok((list, _)) = bounded("comets number", || parse_comets(&format!("[{text}]"))) {
                for c in list {
                    assert!(
                        c.q_au > 0.0
                            && c.e >= 0.0
                            && c.e <= 1.0 + 1e-8
                            && c.h_mag.is_finite()
                            && c.k.is_finite(),
                        "{field}={v}"
                    );
                    for jd in [2461000.0, 2_000_000.0, 3_000_000.0] {
                        if let Some(s) = c.state(jd) {
                            assert!(
                                s.ra_deg.is_finite() && s.dec_deg.is_finite() && s.mag.is_finite()
                            );
                        }
                    }
                }
            }
        }
    }
    // seeded mutations of a valid text
    let (vs, vc) = (
        format!("[{},{}]", sat_one(1), sat_one(2)),
        format!("[{},{}]", comet_one(1), comet_one(2)),
    );
    let mut r = Rng::new(0x5EED_0007);
    for (which, valid) in [(0, vs), (1, vc)] {
        for _ in 0..1500 {
            let mut b = valid.clone().into_bytes();
            for _ in 0..(1 + r.next_u32() % 6) {
                let at = (r.next_u32() as usize) % b.len();
                match r.next_u32() % 3 {
                    0 => b[at] = r.next_u32() as u8,
                    1 => {
                        b.remove(at);
                    }
                    _ => b.insert(at, r.next_u32() as u8),
                }
                if b.is_empty() {
                    b.push(b'[');
                }
            }
            let text = String::from_utf8_lossy(&b).into_owned();
            if which == 0 {
                let _ = parse_satellites(&text);
            } else {
                let _ = parse_comets(&text);
            }
        }
    }
    for _ in 0..500 {
        let s = lossy(&mut r, 200);
        let _ = parse_satellites(&s);
        let _ = parse_comets(&s);
    }
}

#[test]
fn hostile_inputs_never_panic_and_stay_bounded() {
    satellites_and_comets_json();
    the_svp1_reader();
    the_pack_reader();
    user_objects_json();
    list_json();
    other_json();
    coordinates();
}

#[test]
fn the_finite_check_names_the_input_and_the_caps_are_what_the_docs_say() {
    assert!(check_finite("x", &[1.0, -2.0, 0.0]).is_ok());
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(check_finite("set_mount", &[1.0, bad])
            .unwrap_err()
            .contains("set_mount"));
    }
    assert_eq!(
        (MAX_OBJECTS_JSON, MAX_LIST_JSON, MAX_SMALL_JSON),
        (4 << 20, 512 << 10, 64 << 10)
    );
    assert_eq!(MAX_WIDTH_CACHE, 4096);
}

#[test]
fn an_oversized_json_is_refused_before_parsing() {
    // not JSON at all: if it were parsed first the answer would be a syntax error, not the size
    let e = parse_user_objects(&"{".repeat(MAX_OBJECTS_JSON + 1)).unwrap_err();
    assert!(e.contains("user objects") && e.contains("4194304"), "{e}");
    let e = ListState::parse(&"{".repeat(MAX_LIST_JSON + 1)).unwrap_err();
    assert!(e.contains("list") && e.contains("524288"), "{e}");
    let e = Theme::from_json(&"{".repeat(MAX_SMALL_JSON + 1)).unwrap_err();
    assert!(e.contains("theme") && e.contains("65536"), "{e}");
    // and exactly at the cap it is parsed (and found wrong for another reason)
    let at = format!("[{}]", " ".repeat(MAX_OBJECTS_JSON - 2));
    assert_eq!(parse_user_objects(&at).unwrap().len(), 0);
}

#[test]
fn no_setter_accepts_a_non_finite_number() {
    // the core half: a pack with a number that is not a number is refused whole, so no sort or projection ever sees one
    let nan = svp1(&[star(1, 1.0, 1.0, f32::NAN)], 0);
    assert!(BinPack::parse(&nan).is_err());
    // the wasm setters (set_view, set_fov_rect, set_mount, set_site, set_epoch_jd, set_mag_limit, resize ...) call `check_finite`;
    // tests/e2e/hostile-input.spec.ts drives each of them with NaN and infinity through the real module
    assert!(check_finite("set_view", &[f64::NAN, 0.0, 1.0]).is_err());
}
