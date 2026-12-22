//! The pack index (ADR 0017, Option A, docs/pack-index.md): a manifest is trusted only if the index holds its sha256.
use skyview_core::packfmt::index::*;
use skyview_core::packfmt::*;

fn manifest(version: &str, file_bytes: &[u64]) -> Vec<u8> {
    Manifest {
        format: FORMAT.into(),
        format_version: 1,
        pack_version: version.into(),
        generated: "2026-12-16".into(),
        name: "t".into(),
        sources: vec![Source {
            id: "t".into(),
            name: "t".into(),
            spdx: "CC0-1.0".into(),
            license: "CC0".into(),
            attribution: "none".into(),
            ..Default::default()
        }],
        files: file_bytes
            .iter()
            .enumerate()
            .map(|(i, b)| FileEntry {
                path: format!("stars-L{i}.svs"),
                role: "stars".into(),
                sha256: sha256_hex(format!("file {i}").as_bytes()),
                bytes: *b,
                sources: vec!["t".into()],
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
    .to_json()
    .into_bytes()
}

fn index_of(ms: &[&[u8]]) -> PackIndex {
    PackIndex::new(
        ms.iter()
            .map(|m| IndexEntry::for_manifest(m).unwrap())
            .collect(),
    )
}

#[test]
fn a_manifest_the_index_lists_is_accepted_and_reports_its_sizes() {
    let m = manifest("2026.12.1", &[100, 300]);
    let ix = index_of(&[&m]);
    let e = ix.verify_manifest(&m, None, false).unwrap();
    assert_eq!((e.total_bytes, e.max_file_bytes), (400, 300));
    let mut r = PackReader::new();
    assert_eq!(
        r.feed_manifest_checked(&m, &ix, None, false).unwrap().len(),
        2
    );
}

#[test]
fn a_changed_manifest_is_refused() {
    let m = manifest("2026.12.1", &[100, 300]);
    let ix = index_of(&[&m]);
    let s = String::from_utf8(m.clone()).unwrap();
    let h = sha256_hex(b"file 0");
    let changes = [
        (
            "one byte of a file hash",
            s.replacen(&h, &format!("0{}", &h[1..]), 1),
        ),
        ("a path", s.replacen("stars-L0.svs", "stars-L9.svs", 1)),
        ("the pack_version", s.replacen("2026.12.1", "2026.12.2", 1)),
        ("a size", s.replacen("\"bytes\": 100", "\"bytes\": 101", 1)),
        ("a trailing space", format!("{s} ")),
    ];
    for (what, c) in changes {
        assert_ne!(c, s, "{what}: the change did nothing");
        let mut r = PackReader::new();
        let e = r.feed_manifest_checked(c.as_bytes(), &ix, None, false);
        assert!(matches!(e, Err(PackError::Checksum(_))), "{what}: {e:?}");
        assert!(r.manifest().is_none(), "{what}: nothing may be loaded");
    }
    // a good manifest that no index lists
    let other = manifest("2026.12.2", &[1]);
    assert!(ix.verify_manifest(&other, None, false).is_err());
    // an empty index vouches for nothing
    assert!(PackIndex::new(vec![])
        .verify_manifest(&m, None, false)
        .is_err());
}

#[test]
fn an_older_pack_is_refused_unless_asked_for() {
    let old = manifest("2026.2.9", &[10]);
    let new = manifest("2026.12.1", &[10]);
    let ix = index_of(&[&old, &new]);
    // numbers, not text: 2026.2.9 < 2026.12.1
    assert!(ix.verify_manifest(&old, Some("2026.12.1"), false).is_err());
    assert!(ix.verify_manifest(&old, Some("2026.12.1"), true).is_ok());
    assert!(ix.verify_manifest(&new, Some("2026.2.9"), false).is_ok());
    assert!(
        ix.verify_manifest(&new, Some("2026.12.1"), false).is_ok(),
        "the same version again is not older"
    );
    let mut r = PackReader::new();
    assert!(r
        .feed_manifest_checked(&old, &ix, Some("2026.12.1"), false)
        .is_err());
    assert!(r.manifest().is_none());
}

#[test]
fn a_manifest_larger_than_its_index_entry_is_refused() {
    // an index entry written for a small pack, and a manifest with the same version and hash cannot differ; so build the entry by hand
    let m = manifest("2026.12.1", &[100, 300]);
    let mut e = IndexEntry::for_manifest(&m).unwrap();
    e.total_bytes = 399;
    assert!(PackIndex::new(vec![e.clone()])
        .verify_manifest(&m, None, false)
        .is_err());
    e.total_bytes = 400;
    e.max_file_bytes = 299;
    assert!(PackIndex::new(vec![e.clone()])
        .verify_manifest(&m, None, false)
        .is_err());
    // an entry that names another version or pack format than the manifest says
    e.max_file_bytes = 300;
    e.pack_version = "2026.12.9".into();
    assert!(PackIndex::new(vec![e.clone()])
        .verify_manifest(&m, None, false)
        .is_err());
    e.pack_version = "2026.12.1".into();
    e.pack_format_version = 2;
    assert!(PackIndex::new(vec![e])
        .verify_manifest(&m, None, false)
        .is_err());
}

#[test]
fn a_bad_index_is_refused_and_a_good_one_round_trips() {
    let m = manifest("2026.12.1", &[100]);
    let ix = index_of(&[&m]);
    let text = ix.to_json();
    assert_eq!(PackIndex::parse(text.as_bytes()).unwrap(), ix);
    assert_eq!(PackIndex::parse(text.as_bytes()).unwrap().to_json(), text);
    for bad in [
        text.replace("skyview-pack-index", "skyview-pack"),
        text.replace("\"format_version\": 1", "\"format_version\": 2"), // a signed index is a later version: refuse, never ignore
        text.replace("2026.12.1", "2026.12"),
        text.replace("2026.12.1", "2026.12.x"),
        text.replacen(&ix.packs[0].manifest_sha256, "abc", 1),
        text.replace("\"max_file_bytes\": 100", "\"max_file_bytes\": 101"),
        "{}".into(),
        "not json".into(),
    ] {
        assert!(PackIndex::parse(bad.as_bytes()).is_err(), "{bad}");
    }
    assert!(PackIndex::parse(&vec![b' '; MAX_INDEX_BYTES + 1]).is_err());
    let mut dup = ix.clone();
    dup.packs.push(dup.packs[0].clone());
    assert!(PackIndex::parse(dup.to_json().as_bytes()).is_err());
}

#[test]
fn versions_compare_as_numbers() {
    let v = |s| PackVersion::parse(s).unwrap();
    assert!(v("2026.2.9") < v("2026.12.1"));
    assert!(v("2026.12.1") < v("2026.12.10"));
    assert!(v("2026.12.1") < v("2027.1.0"));
    for bad in [
        "",
        "2026",
        "2026.12",
        "2026.12.1.4",
        "2026.-1.0",
        "a.b.c",
        "2026..1",
        "99999999.1.1",
        " 2026.1.1",
    ] {
        assert!(PackVersion::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_tampered_pack_file_is_refused_after_a_vouched_manifest() {
    // the manifest is the index's; a file that is not what the manifest says (one byte, or the right length with other bytes) is refused
    let m = manifest("2026.12.1", &[6]); // "file 0" is 6 bytes
    let ix = index_of(&[&m]);
    let mut r = PackReader::new();
    r.feed_manifest_checked(&m, &ix, None, false).unwrap();
    for bad in [&b"file 1"[..], b"file", b"file 00", b""] {
        assert!(
            matches!(
                r.feed_file("stars-L0.svs", bad),
                Err(PackError::Checksum(_))
            ),
            "{bad:?}"
        );
        assert!(!r.is_loaded("stars-L0.svs"));
    }
    // a file the manifest does not name is refused too
    assert!(r.feed_file("stars-L7.svs", b"file 0").is_err());
}
