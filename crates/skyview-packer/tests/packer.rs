//! The packer is tested with small generated inputs (nothing is downloaded): determinism, fail-closed licences, parsers, and
//! that what it writes is read back by the core reader.
use serde_json::{json, Value};
use skyview_core::packfmt::{objects::ObjectRec, PackReader};
use skyview_packer::*;
use std::collections::HashMap;

fn sources() -> Value {
    json!({
      "pack": { "name": "t", "pack_version": "t1", "generated": "2026-01-01", "notice": "real data", "notice_synthetic": "synthetic stars" },
      "sources": [
        { "id": "synthetic-stars", "name": "s", "kind": "stars", "synthetic": true, "spdx": "CC0-1.0", "license": "CC0", "license_url": "u", "attribution": "a" },
        { "id": "iau-wgsn", "name": "w", "kind": "named-stars", "spdx": "CC-BY-4.0", "license": "CC BY", "license_url": "u", "attribution": "a", "terms_read": "x" },
        { "id": "d3-celestial", "name": "d", "kind": "lines", "spdx": "BSD-3-Clause", "license": "BSD", "license_url": "u", "attribution": "a", "license_file": "licenses/BSD.txt" },
        { "id": "openngc", "name": "o", "kind": "objects", "spdx": "CC-BY-SA-4.0", "license": "SA", "license_url": "u", "attribution": "a", "separate_file": true, "license_file": "licenses/SA.txt" },
        { "id": "lynds-ldn", "name": "l", "kind": "objects", "spdx": "LicenseRef-Terms-Unconfirmed", "license": "unconfirmed", "license_url": "u", "attribution": "Lynds", "terms_read": "t", "separate_file": true, "license_file": "licenses/N.txt" },
        { "id": "rcw", "name": "r", "kind": "objects", "spdx": "LicenseRef-Terms-Unconfirmed", "license": "unconfirmed", "license_url": "u", "attribution": "RCW", "separate_file": true, "license_file": "licenses/N.txt" },
        { "id": "real-cat", "name": "r", "kind": "stars", "spdx": "CC0-1.0", "license": "CC0", "license_url": "u", "attribution": "a" }
      ]
    })
}
fn wgsn() -> String {
    let mut s = String::from("# header\n$ x\n");
    for i in 0..120 {
        s += &format!("{:<18}{:<18}HR {:<9} alf   α     Lyr Aa   _          {:>5.2}  V {:>6}  {:>6} {:>10.6} {:>10.6} 2016-07-20 \n", format!("Star{i}"), format!("Star{i}"), i, 1.0 + i as f64 / 20.0, 1000 + i, 5000 + i, (i * 3) as f64, (i as f64) - 60.0);
    }
    s
}
fn d3(kind: &str) -> String {
    let abbrs: Vec<String> = (0..90)
        .map(|i| {
            format!(
                "{}{}{}",
                (b'A' + (i / 26) as u8) as char,
                (b'a' + (i % 26) as u8) as char,
                'x'
            )
        })
        .collect();
    let feats: Vec<Value> = abbrs
        .iter()
        .enumerate()
        .map(|(i, a)| match kind {
            "names" => json!({"id": a, "properties": {"desig": a, "name": format!("Name {a}")}, "geometry": {"type": "Point", "coordinates": [(i as f64) * 4.0 - 180.0, 10.0]}}),
            "lines" => json!({"id": a, "geometry": {"type": "MultiLineString", "coordinates": [[[(i as f64), 1.0], [(i as f64) + 2.0, 3.0]]]}}),
            _ => json!({"id": a, "geometry": {"type": "Polygon", "coordinates": [[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 0.0]]]}}),
        })
        .collect();
    json!({"type": "FeatureCollection", "features": feats}).to_string()
}
const NGC: &str = "Name;Type;RA;Dec;Const;MajAx;MinAx;PosAng;B-Mag;V-Mag;J-Mag;H-Mag;K-Mag;SurfBr;Hubble;Pax;Pm-RA;Pm-Dec;RadVel;Redshift;Cstar U-Mag;Cstar B-Mag;Cstar V-Mag;M;NGC;IC;Cstar Names;Identifiers;Common names;NED notes;OpenNGC notes;Sources\n\
NGC0224;G;00:42:44.35;+41:16:08.6;And;199.53;70.79;35;4.36;3.44;;;;;SA(s)b;;;;-300;;;;;031;;;;PGC 002557,UGC 00454;Andromeda Galaxy,Great Andromeda Nebula;;;x\n\
NGC6205;GCl;16:41:41.24;+36:27:35.5;Her;20;20;;6.3;5.8;;;;;;;;;;;;;;013;;;;;Hercules Globular Cluster;;;x\n\
IC0001;**;00:08:27.05;+27:43:03.6;Peg;;;;;;;;;;;;;;;;;;;;;;;;;;;x\n\
NGC0001;Dup;00:07:15.84;+27:42:29.1;Peg;;;;;;;;;;;;;;;;;;;;;;;;;;;x\n\
NGC9999;NonEx;;;Peg;;;;;;;;;;;;;;;;;;;;;;;;;;;x\n";

// real lines of the CDS tables (a few facts, as the ReadMes lay them out)
const LDN: &str = "\
1622  5 52.0     2  0 204.53 -11.67    .122 6 107 1616  351
1630  5 43.0   - 1  0 206.15 -15.08   5.980 4 104 1624  342  33
   1 16 26.0   -16  0    .18 +21.82    .054 3  49    8  452
     21 40.0    57 30  99.71 +03.69   0.000 0   0 1113  667
";
const RCW: &str = "  1  225.0  -00.6  07 08.  -11 57  150 150  m  NGC2327; HS111,113,114;G2,3     *
 38  268.0  -01.0  08 57.5 -47 16   40  40  m  G22,23,24                       R
 53  287.4  -00.6  10 43.0 -59 25  120 120  b  NGC3372; IC2599; G33             R
";
fn gz(b: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(b).unwrap();
    e.finish().unwrap()
}

fn build_with(star: Option<(String, String)>) -> Res<Vec<(String, Vec<u8>)>> {
    let files: HashMap<&str, Vec<u8>> = HashMap::from([
        ("IAU-CSN.txt", wgsn().into_bytes()),
        ("d3-constellations.json", d3("names").into_bytes()),
        ("d3-constellations.lines.json", d3("lines").into_bytes()),
        ("d3-constellations.bounds.json", d3("bounds").into_bytes()),
        ("OpenNGC-NGC.csv", NGC.as_bytes().to_vec()),
        (
            "OpenNGC-addendum.csv",
            NGC.lines().next().unwrap().as_bytes().to_vec(),
        ),
        ("OpenNGC-CC-BY-SA-4.0.txt", b"sa".to_vec()),
        ("VizieR-VII7A-ldn.dat", LDN.as_bytes().to_vec()),
        ("VizieR-VII216-rcw.dat.gz", gz(RCW.as_bytes())),
        ("d3-LICENSE", b"bsd".to_vec()),
    ]);
    let doc = sources();
    let f = move |n: &str| files.get(n).cloned().ok_or(format!("no {n}"));
    build(&Inputs {
        sources: &doc,
        file: &f,
        star_catalogue: star,
        synthetic_count: 3000,
        esa_stars: false,
        allow_non_commercial: false,
        images: None,
        tiles: None,
    })
}

#[test]
fn two_builds_give_the_same_bytes_and_the_reader_loads_them() {
    let (a, b) = (build_with(None).unwrap(), build_with(None).unwrap());
    assert_eq!(a, b);
    let map: HashMap<String, Vec<u8>> = a.into_iter().collect();
    let r = PackReader::load_with(
        &|p| {
            map.get(p)
                .cloned()
                .ok_or(skyview_core::packfmt::PackError::Invalid(p.into()))
        },
        true,
    )
    .unwrap();
    let sky = r.sky();
    assert!(sky.stars.len() > 3000, "synthetic plus named stars");
    assert_eq!(
        sky.objects.len(),
        3 + 3 + 3,
        "Dup and NonEx are dropped; 3 LDN (one has no number) and 3 RCW"
    );
    assert_eq!(sky.constellations.len(), 90);
    assert_eq!(sky.names.len(), 120);
    let m = r.manifest().unwrap();
    assert!(m.notice.contains("synthetic"));
    assert!(m
        .files
        .iter()
        .filter(|f| f.role == "stars" && f.path != "stars-named.svs")
        .all(|f| f.synthetic));
    let obj = m.files.iter().find(|f| f.path == "objects.svo").unwrap();
    assert_eq!(obj.spdx, "CC-BY-SA-4.0");
    assert_eq!(
        obj.sources,
        vec!["openngc"],
        "the share-alike file names only its own source"
    );
}
#[test]
fn the_nebula_file_has_its_own_licence_and_sources() {
    let map: HashMap<String, Vec<u8>> = build_with(None).unwrap().into_iter().collect();
    let m = PackReader::load_with(
        &|p| {
            map.get(p)
                .cloned()
                .ok_or(skyview_core::packfmt::PackError::Invalid(p.into()))
        },
        true,
    )
    .unwrap()
    .manifest()
    .unwrap()
    .clone();
    let f = m
        .files
        .iter()
        .find(|f| f.path == "objects-nebulae.svo")
        .unwrap();
    assert_eq!(
        (f.role.as_str(), f.spdx.as_str()),
        ("objects", "LicenseRef-Terms-Unconfirmed")
    );
    assert_eq!(f.sources, vec!["lynds-ldn", "rcw"]);
    assert!(m
        .files
        .iter()
        .any(|f| f.path == "licenses/N.txt" && f.role == "license"));
}
#[test]
fn b1950_positions_move_to_j2000() {
    // the origin of B1950 is at J2000 0.6407, +0.2784 degrees (the rotation's first column)
    let (ra, dec) = b1950_to_j2000(0.0, 0.0);
    assert!(
        (ra - 0.6407).abs() < 0.001 && (dec - 0.2784).abs() < 0.001,
        "{ra} {dec}"
    );
    // the Crab Nebula, B1950 05h31m30s +21d59' (rounded to the minute): J2000 05h34m32s +22d01', within that rounding
    let (ra, dec) = b1950_to_j2000(82.875, 21.0 + 59.0 / 60.0);
    assert!(
        (ra / 15.0 - (5.0 + 34.0 / 60.0 + 32.0 / 3600.0)).abs() < 10.0 / 3600.0,
        "{ra}"
    );
    assert!(
        (dec - (22.0 + 52.0 / 3600.0)).abs() < 10.0 / 3600.0,
        "{dec}"
    );
}
#[test]
fn lynds_dark_nebulae_read_area_opacity_and_barnard_numbers() {
    let taken: std::collections::HashSet<String> = ["B 33".to_string()].into();
    let o = parse_ldn(LDN, &taken).unwrap();
    assert_eq!(o.len(), 3, "the record with no LDN number is left out");
    let l = o.iter().find(|x| x.names[0] == "LDN 1622").unwrap();
    assert_eq!((l.kind, l.opacity, l.mag), (9, Some(6), None));
    // area 0.122 square degrees: a circle of 0.394 degrees across
    assert!(
        (l.major_arcmin.unwrap() - 23.6).abs() < 0.1
            && l.major_arcmin == l.minor_arcmin
            && l.pa_deg.is_none()
    );
    // B1950 05h52m +02d00' is about J2000 05h54.6m +02d00'
    assert!(
        (l.ra_deg / 15.0 - (5.0 + 54.6 / 60.0)).abs() < 0.02 && (l.dec_deg - 2.0).abs() < 0.1,
        "{} {}",
        l.ra_deg,
        l.dec_deg
    );
    let h = o.iter().find(|x| x.names[0] == "LDN 1630").unwrap();
    assert!(
        !h.names.contains(&"B 33".to_string()),
        "a name another object has is not repeated: B 33 stays the Horsehead"
    );
    assert!(parse_ldn(LDN, &Default::default())
        .unwrap()
        .iter()
        .find(|x| x.names[0] == "LDN 1630")
        .unwrap()
        .names
        .contains(&"B 33".to_string()));
    let south = o.iter().find(|x| x.names[0] == "LDN 1").unwrap();
    assert!(south.dec_deg < -15.0, "the declination sign is read");
}
#[test]
fn rcw_regions_read_axes_and_cross_references() {
    let o = parse_rcw(RCW).unwrap();
    assert_eq!(o.len(), 3);
    let r = o.iter().find(|x| x.names[0] == "RCW 38").unwrap();
    assert_eq!(
        (r.kind, r.major_arcmin, r.minor_arcmin, r.mag),
        (7, Some(40.0), Some(40.0), None)
    );
    assert_eq!(r.names, vec!["RCW 38", "Gum 22", "Gum 23", "Gum 24"]);
    // B1950 08h57.5m -47d16' is about J2000 08h59.0m -47d28'
    assert!(
        (r.ra_deg / 15.0 - (8.0 + 59.0 / 60.0)).abs() < 0.03 && (r.dec_deg + 47.45).abs() < 0.1,
        "{} {}",
        r.ra_deg,
        r.dec_deg
    );
    let c = o.iter().find(|x| x.names[0] == "RCW 53").unwrap();
    assert!(c.names.contains(&"NGC 3372".to_string()) && c.names.contains(&"IC 2599".to_string()));
    assert!(
        !c.names.iter().any(|n| n.starts_with("HS")),
        "survey codes are dropped"
    );
}
#[test]
fn the_double_cluster_is_caldwell_14_on_all_three() {
    let mk = |n: &str| ObjectRec {
        ra_deg: 0.0,
        dec_deg: 0.0,
        mag: Some(4.0),
        major_arcmin: None,
        minor_arcmin: None,
        pa_deg: None,
        kind: 4,
        constellation: None,
        opacity: None,
        names: vec![n.into()],
    };
    let mut v = vec![mk("NGC 869"), mk("NGC 884"), mk("C 14"), mk("NGC 224")];
    add_caldwell_aliases(&mut v);
    assert_eq!(v[0].names, vec!["NGC 869", "C 14"]);
    assert_eq!(v[1].names, vec!["NGC 884", "C 14"]);
    assert_eq!(v[3].names, vec!["NGC 224"]);
}
#[test]
fn objects_get_their_ids_and_names() {
    let o = parse_openngc(NGC).unwrap();
    let m31 = o.iter().find(|x| x.names[0] == "NGC 224").unwrap();
    assert!(
        m31.names.contains(&"M 31".to_string())
            && m31.names.contains(&"Andromeda Galaxy".to_string())
            && m31.names.contains(&"PGC 002557".to_string())
    );
    assert_eq!(m31.constellation, Some("And"));
    assert!((m31.ra_deg - 10.6848).abs() < 1e-3 && (m31.dec_deg - 41.2691).abs() < 1e-3);
    assert_eq!(m31.mag, Some(3.44), "V magnitude first");
    assert!(o.iter().any(|x| x.names[0] == "IC 1"));
}
#[test]
fn a_source_without_a_licence_stops_the_build() {
    let mut d = sources();
    d["sources"][1]["spdx"] = "".into();
    assert!(validate_sources(&d).unwrap_err().contains("spdx"));
    let mut d = sources();
    d["sources"][1]["spdx"] = "CC-BY-NC-4.0".into();
    assert!(validate_sources(&d).unwrap_err().contains("allow-list"));
    // non-commercial data needs its flag, its own file and its own licence text
    d["sources"][1]["spdx"] = "CC-BY-NC-3.0-IGO".into();
    assert!(validate_sources(&d).unwrap_err().contains("non-commercial"));
    let mut d = sources();
    d["sources"][3]["separate_file"] = false.into();
    assert!(validate_sources(&d).unwrap_err().contains("share-alike"));
    let mut d = sources();
    d["sources"][0]["license_url"] = "".into();
    assert!(validate_sources(&d).is_err());
}
#[test]
fn a_real_star_catalogue_drops_in_and_the_synthetic_field_goes() {
    let csv =
        "id,ra_deg,dec_deg,mag,bv\n1,10.0,20.0,3.5,0.4\n2,11.0,21.0,8.0,\n3,12.0,22.0,9.5,1.1\n";
    let files = build_with(Some(("real-cat".into(), csv.into()))).unwrap();
    let map: HashMap<String, Vec<u8>> = files.into_iter().collect();
    assert!(
        map.contains_key("stars-L2.svs"),
        "a deeper layer appears when there are stars for it"
    );
    let m = skyview_core::packfmt::Manifest::parse(&map["manifest.json"]).unwrap();
    assert!(!m.files.iter().any(|f| f.synthetic));
    assert!(m.notice.is_empty());
    assert!(!map.contains_key("licenses/CC0-1.0-synthetic-stars.txt"));
    // the catalogue's source must exist, be a star source, and be real
    assert!(build_with(Some(("synthetic-stars".into(), csv.into()))).is_err());
    assert!(build_with(Some(("nope".into(), csv.into()))).is_err());
    assert!(build_with(Some(("real-cat".into(), "id,wrong\n".into()))).is_err());
}
#[test]
fn wgsn_ids_use_the_hipparcos_number() {
    let (st, nm) = parse_wgsn(&wgsn()).unwrap();
    assert_eq!(st.len(), 120);
    assert_eq!(st[0].id, 1000);
    assert_eq!(nm[0].name, "Star0");
    assert!(parse_wgsn("# nothing\n").is_err());
}

/// a fixed-width row from (start column 1-based, text) pairs
fn row(len: usize, parts: &[(usize, &str)]) -> String {
    let mut b = vec![b' '; len];
    for (c, t) in parts {
        b[*c - 1..*c - 1 + t.len()].copy_from_slice(t.as_bytes());
    }
    String::from_utf8(b).unwrap()
}
fn hip_row(n: u32, v: &str, ra: &str, de: &str, pmra: &str, pmde: &str, bv: &str) -> String {
    row(
        300,
        &[
            (1, "H"),
            (9, &format!("{n:>6}")),
            (42, v),
            (52, ra),
            (65, de),
            (88, pmra),
            (97, pmde),
            (246, bv),
        ],
    )
}
fn tyc_row(id: &str, flag: &str, ra: &str, de: &str, bt: &str, vt: &str, hip: &str) -> String {
    row(
        210,
        &[
            (1, id),
            (14, flag),
            (16, ra),
            (29, de),
            (111, bt),
            (124, vt),
            (143, hip),
        ],
    )
}

#[test]
fn hipparcos_rows_are_read_and_moved_to_j2000() {
    // made-up rows in the catalogue's column layout
    let t = [
        hip_row(
            1,
            " 5.00",
            "  10.00000000",
            "  20.00000000",
            "  3600.00",
            "  7200.00",
            " 0.500",
        ),
        hip_row(
            2,
            " 9.50",
            "  11.00000000",
            "  21.00000000",
            "     0.00",
            "     0.00",
            " 1.000",
        ),
        hip_row(
            3,
            "     ",
            "  12.00000000",
            "  22.00000000",
            "     0.00",
            "     0.00",
            "      ",
        ),
    ]
    .join("\n");
    let (v, seen) = parse_hip(&t, 9.0).unwrap();
    assert_eq!(v.len(), 1, "the one star brighter than 9 with a magnitude");
    assert!(
        seen.contains(&2) && seen.contains(&3),
        "every row is remembered, to drop its Tycho twin"
    );
    // 3.6 arcsec/yr of 8.75 years in RA (scaled by 1/cos dec) and 7.2 arcsec/yr in Dec
    assert!((v[0].dec_deg - (20.0 + 7.2 * 8.75 / 3600.0)).abs() < 1e-9);
    assert!(
        v[0].ra_deg > 10.0 + 3.6 * 8.75 / 3600.0,
        "divided by cos(dec)"
    );
    assert_eq!(v[0].bv, Some(0.5));
    assert!(parse_hip("nothing\n", 9.0).is_err());
}

#[test]
fn tycho2_rows_drop_hipparcos_twins_and_get_v_from_bt_and_vt() {
    let t = [
        tyc_row(
            "0001 00001 1",
            " ",
            "  10.00000000",
            "  20.00000000",
            " 9.500",
            " 8.500",
            "      ",
        ),
        tyc_row(
            "0001 00002 1",
            " ",
            "  11.00000000",
            "  21.00000000",
            " 9.500",
            " 8.500",
            "     2",
        ),
        tyc_row(
            "0001 00003 1",
            "X",
            "  12.00000000",
            "  22.00000000",
            " 9.500",
            " 8.500",
            "      ",
        ),
        tyc_row(
            "0001 00004 1",
            " ",
            "  13.00000000",
            "  23.00000000",
            "12.000",
            "11.000",
            "      ",
        ),
    ]
    .join("\n");
    let mut out = Vec::new();
    parse_tycho2(
        &t,
        9.0,
        &[2u32].into_iter().collect(),
        TYCHO_ID_BASE,
        &mut out,
    );
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].id, TYCHO_ID_BASE);
    assert!((out[0].mag - (8.5 - 0.090 * 1.0)).abs() < 1e-9);
    assert!((out[0].bv.unwrap() - 0.85).abs() < 1e-9);
}

#[test]
fn a_non_commercial_star_source_is_built_only_with_its_flag() {
    let mut doc = sources();
    let nc = json!({ "id": "nc-cat", "name": "n", "kind": "stars", "spdx": "CC-BY-NC-3.0-IGO", "license": "NC", "license_url": "u", "attribution": "Credit: X",
        "non_commercial": true, "separate_file": true, "license_file": "licenses/nc.txt" });
    doc["sources"].as_array_mut().unwrap().push(nc);
    validate_sources(&doc).unwrap();
    let f = |_: &str| -> Res<Vec<u8>> { Ok(Vec::new()) };
    let csv = "id,ra_deg,dec_deg,mag,bv\n1,10.0,20.0,3.5,0.4\n".to_string();
    let inp = |allow| Inputs {
        sources: &doc,
        file: &f,
        star_catalogue: Some(("nc-cat".into(), csv.clone())),
        synthetic_count: 0,
        esa_stars: false,
        allow_non_commercial: allow,
        images: None,
        tiles: None,
    };
    assert!(build(&inp(false))
        .unwrap_err()
        .contains("--allow-non-commercial"));
}
