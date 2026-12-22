//! The pack builder. Everything that decides the bytes is here and pure (inputs are byte slices), so the tests can build a pack
//! from small fixtures and compare two runs. `main.rs` only fetches downloads into a cache folder and calls `build`.
pub mod colour;
pub mod deep;
pub mod gaia;
pub mod hips;
pub mod images;
pub mod regions;
use serde_json::Value;
use skyview_core::pack::Rng;
use skyview_core::packfmt::lines::Constellation;
use skyview_core::packfmt::manifest::{FileEntry, Manifest, Source};
use skyview_core::packfmt::names::StarName;
use skyview_core::packfmt::objects::{self, kind, ObjectRec};
use skyview_core::packfmt::stars::RawStar;
use skyview_core::packfmt::{lines, names, sha256_hex, stars, FORMAT, FORMAT_VERSION};

pub type Res<T> = Result<T, String>;

/// SPDX ids a data source may carry (the same list as scripts/check-licences.mjs).
pub const DATA_ALLOW: [&str; 16] = [
    "CC-BY-SA-3.0-IGO",
    "CC0-1.0",
    "CC-BY-4.0",
    "CC-BY-3.0",
    "CC-BY-SA-4.0",
    "CC-BY-SA-3.0",
    "CC-BY-NC-3.0-IGO",
    "CC-BY-NC-SA-4.0",
    "ODbL-1.0",
    "BSD-3-Clause",
    "BSD-2-Clause",
    "MIT",
    "Apache-2.0",
    "LicenseRef-ESA-public-use",
    "LicenseRef-Public-Domain",
    "LicenseRef-Terms-Unconfirmed",
];
/// Non-commercial licences: allowed only as their own file, with the flag `non_commercial: true` on the source and an explicit
/// `--allow-non-commercial` when building.
pub fn non_commercial(spdx: &str) -> bool {
    spdx.contains("-NC-")
}
fn share_alike(spdx: &str) -> bool {
    spdx.starts_with("CC-BY-SA-") || spdx.contains("-SA-") || spdx.starts_with("ODbL")
}

pub(crate) fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// Fail closed: every source needs an explicit licence id on the allow-list, a licence name, a URL and an attribution;
/// share-alike data must be a separate file with its own licence text.
pub fn validate_sources(doc: &Value) -> Res<()> {
    let list = doc
        .get("sources")
        .and_then(Value::as_array)
        .ok_or("sources.json has no \"sources\" array")?;
    for src in list {
        let id = s(src, "id");
        if id.is_empty() {
            return Err("a source has no id".into());
        }
        for k in ["spdx", "license", "license_url", "attribution"] {
            if s(src, k).is_empty() {
                return Err(format!(
                    "source {id}: \"{k}\" is missing: no explicit licence, no data"
                ));
            }
        }
        if !DATA_ALLOW.contains(&s(src, "spdx")) {
            return Err(format!(
                "source {id}: SPDX {} is not on the allow-list {:?}",
                s(src, "spdx"),
                DATA_ALLOW
            ));
        }
        if non_commercial(s(src, "spdx"))
            && (src.get("non_commercial") != Some(&Value::Bool(true))
                || src.get("separate_file") != Some(&Value::Bool(true))
                || s(src, "license_file").is_empty())
        {
            return Err(format!(
                "source {id}: non-commercial data needs \"non_commercial\": true, \"separate_file\": true and its own license_file"
            ));
        }
        if share_alike(s(src, "spdx"))
            && (src.get("separate_file") != Some(&Value::Bool(true))
                || s(src, "license_file").is_empty())
        {
            return Err(format!(
                "source {id}: share-alike data must be a separate file with its own licence_file"
            ));
        }
    }
    Ok(())
}

pub fn source<'a>(doc: &'a Value, id: &str) -> Res<&'a Value> {
    doc["sources"]
        .as_array()
        .and_then(|l| l.iter().find(|x| s(x, "id") == id))
        .ok_or_else(|| format!("source {id} is not in sources.json"))
}

// ---------- parsers ----------

fn sexa(t: &str) -> Option<f64> {
    let neg = t.trim_start().starts_with('-');
    let mut it = t.trim().trim_start_matches(['+', '-']).split(':');
    let a: f64 = it.next()?.parse().ok()?;
    let b: f64 = it.next().unwrap_or("0").parse().ok()?;
    let c: f64 = it.next().unwrap_or("0").parse().ok()?;
    let v = a + b / 60.0 + c / 3600.0;
    Some(if neg { -v } else { v })
}

fn pretty_id(n: &str) -> String {
    let p = n.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    let (pre, rest) = n.split_at(p);
    if pre.is_empty() || !pre.chars().all(|c| c.is_ascii_alphabetic()) {
        return n.to_string();
    }
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let tail = &rest[digits.len()..];
    if digits.is_empty() || !tail.chars().all(|c| c.is_ascii_alphabetic()) {
        return n.to_string();
    }
    format!(
        "{pre} {}{tail}",
        digits
            .trim_start_matches('0')
            .parse::<u64>()
            .map_or(digits.clone(), |v| v.to_string())
    )
}

fn object_kind(t: &str) -> Option<u8> {
    Some(match t {
        "G" => kind::GALAXY,
        "GPair" | "GTrpl" | "GGroup" => kind::GALAXY_GROUP,
        "GCl" => kind::GLOBULAR,
        "OCl" => kind::OPEN_CLUSTER,
        "Cl+N" => kind::CLUSTER_NEBULA,
        "PN" => kind::PLANETARY_NEBULA,
        "HII" | "EmN" => kind::EMISSION_NEBULA,
        "RfN" => kind::REFLECTION_NEBULA,
        "DrkN" => kind::DARK_NEBULA,
        "Neb" => kind::NEBULA,
        "SNR" => kind::SUPERNOVA_REMNANT,
        "*" | "**" | "*Ass" => kind::STARS,
        "Nova" => kind::NOVA,
        "Other" => kind::OTHER,
        _ => return None, // Dup, NonEx
    })
}

/// OpenNGC `;`-separated CSV (NGC.csv or addendum.csv) to objects.
pub fn parse_openngc(csv: &str) -> Res<Vec<ObjectRec>> {
    let mut lines = csv.lines();
    let head: Vec<&str> = lines
        .next()
        .ok_or("empty OpenNGC file")?
        .split(';')
        .collect();
    let col = |n: &str| {
        head.iter()
            .position(|h| *h == n)
            .ok_or_else(|| format!("OpenNGC column {n} missing"))
    };
    let (cn, ct, cra, cde, cc, cmaj, cmin, cpa, cb, cv, cm, cngc, cic, cid, ccom) = (
        col("Name")?,
        col("Type")?,
        col("RA")?,
        col("Dec")?,
        col("Const")?,
        col("MajAx")?,
        col("MinAx")?,
        col("PosAng")?,
        col("B-Mag")?,
        col("V-Mag")?,
        col("M")?,
        col("NGC")?,
        col("IC")?,
        col("Identifiers")?,
        col("Common names")?,
    );
    let mut out = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split(';').collect();
        if f.len() < head.len() - 1 {
            continue;
        }
        let g = |i: usize| f.get(i).copied().unwrap_or("").trim();
        let Some(k) = object_kind(g(ct)) else {
            continue;
        };
        let (Some(ra_h), Some(dec)) = (sexa(g(cra)), sexa(g(cde))) else {
            continue;
        };
        let num = |i: usize| {
            g(i).parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
        };
        let mag = g(cv)
            .parse::<f64>()
            .ok()
            .or_else(|| g(cb).parse::<f64>().ok())
            .filter(|m| m.is_finite() && (-5.0..30.0).contains(m));
        let mut names: Vec<String> = vec![pretty_id(g(cn))];
        if let Ok(m) = g(cm).parse::<u32>() {
            names.push(format!("M {m}"));
        }
        if let Ok(n) = g(cngc).parse::<u32>() {
            names.push(format!("NGC {n}"));
        }
        if let Ok(n) = g(cic).parse::<u32>() {
            names.push(format!("IC {n}"));
        }
        for id in g(cid).split(',').map(str::trim) {
            // Caldwell: OpenNGC writes "C 006"
            if let Some(n) = id
                .strip_prefix("C ")
                .and_then(|r| r.trim().parse::<u32>().ok())
            {
                names.push(format!("C {n}"));
                continue;
            }
            if [
                "PGC ", "UGC ", "Mel ", "Cr ", "Sh2-", "Arp ", "LBN ", "LDN ", "Cl ", "Abell ",
                "Barnard ",
            ]
            .iter()
            .any(|p| id.starts_with(p))
            {
                names.push(id.to_string());
            }
        }
        for n in g(ccom).split(',').map(str::trim).filter(|n| !n.is_empty()) {
            names.push(n.to_string());
        }
        let mut seen = std::collections::HashSet::new();
        names.retain(|n| seen.insert(n.clone()));
        let con = g(cc);
        out.push(ObjectRec {
            ra_deg: ra_h * 15.0,
            dec_deg: dec,
            mag,
            major_arcmin: num(cmaj),
            minor_arcmin: num(cmin),
            pa_deg: g(cpa)
                .parse::<f64>()
                .ok()
                .filter(|p| (0.0..=360.0).contains(p)),
            kind: k,
            constellation: objects::CONSTELLATIONS
                .iter()
                .find(|c| c.eq_ignore_ascii_case(con))
                .copied(),
            opacity: None,
            names,
        });
    }
    Ok(out)
}

// ---------- Lynds' dark nebulae, the RCW emission regions, the Caldwell cross-references ----------

/// Precesses a B1950 position (FK4, no E-terms, no proper motion) to J2000: the 3 x 3 position matrix of the Astronomical Almanac
/// (Aoki et al. 1983, as in Explanatory Supplement 1992, eq. 3.591-4). Good to a few arc-seconds, far below these catalogues' own accuracy.
pub fn b1950_to_j2000(ra_deg: f64, dec_deg: f64) -> (f64, f64) {
    const M: [[f64; 3]; 3] = [
        [
            0.999_925_679_495_687_7,
            -0.011_181_483_220_466_2,
            -0.004_859_003_815_359_2,
        ],
        [
            0.011_181_483_239_171_7,
            0.999_937_484_893_313_5,
            -0.000_027_162_594_714_2,
        ],
        [
            0.004_859_003_772_314_3,
            -0.000_027_170_293_744_0,
            0.999_988_194_602_374_2,
        ],
    ];
    let (a, d) = (ra_deg.to_radians(), dec_deg.to_radians());
    let v = [d.cos() * a.cos(), d.cos() * a.sin(), d.sin()];
    let w: Vec<f64> = M
        .iter()
        .map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
        .collect();
    let ra = w[1].atan2(w[0]).to_degrees().rem_euclid(360.0);
    (ra, w[2].clamp(-1.0, 1.0).asin().to_degrees())
}

/// Columns of a fixed-width line (1-based, inclusive, as the CDS ReadMe writes them); characters, not bytes.
fn cols(l: &str, from: usize, to: usize) -> String {
    l.chars()
        .skip(from - 1)
        .take(to + 1 - from)
        .collect::<String>()
        .trim()
        .to_string()
}

fn b1950_position(
    ra_h: &str,
    ra_m: &str,
    sign: &str,
    de_d: &str,
    de_m: &str,
) -> Option<(f64, f64)> {
    let ra = (ra_h.parse::<f64>().ok()? + ra_m.parse::<f64>().ok()? / 60.0) * 15.0;
    let dec = de_d.parse::<f64>().ok()? + de_m.parse::<f64>().ok()? / 60.0;
    let dec = if sign == "-" { -dec } else { dec };
    ((0.0..360.0).contains(&ra) && (-90.0..=90.0).contains(&dec)).then(|| b1950_to_j2000(ra, dec))
}

/// Lynds' Catalogue of Dark Nebulae (CDS VII/7A, file `ldn`): the 1,791 numbered records. The position is B1950 (moved to J2000 here); the
/// size is the cloud's AREA, stored as the diameter of the circle of that area (no shape, no angle: the catalogue has none); the opacity class
/// 1 (lightest) to 6 (darkest) is kept; the Barnard numbers become names ("B 33"). A record with no LDN number is left out (nothing to call it).
/// A Barnard name that another object already has is not repeated here: a cross-reference is not an identity, and "B 33" stays the Horsehead.
pub fn parse_ldn(txt: &str, taken: &std::collections::HashSet<String>) -> Res<Vec<ObjectRec>> {
    let mut out = Vec::new();
    for l in txt.lines().filter(|l| !l.trim().is_empty()) {
        if l.chars().count() < 45 {
            return Err(format!("LDN: a line is too short: {l:?}"));
        }
        let Ok(n) = cols(l, 1, 4).parse::<u32>() else {
            continue;
        };
        let Some((ra, dec)) = b1950_position(
            &cols(l, 6, 7),
            &cols(l, 9, 12),
            &cols(l, 16, 16),
            &cols(l, 17, 18),
            &cols(l, 20, 21),
        ) else {
            return Err(format!("LDN {n}: no position"));
        };
        let area: f64 = cols(l, 37, 43)
            .parse()
            .map_err(|_| format!("LDN {n}: no area"))?;
        let opacity: u8 = cols(l, 45, 45).parse().unwrap_or(0);
        let d = (area > 0.0).then(|| 2.0 * (area / std::f64::consts::PI).sqrt() * 60.0);
        let mut names = vec![format!("LDN {n}")];
        // up to 8 Barnard numbers in fields of 4 characters ("  33", " 33A")
        let raw: Vec<char> = l.chars().skip(60).take(32).collect();
        for c in raw.chunks(4) {
            let b: String = c.iter().collect::<String>().trim().to_string();
            if b.is_empty() {
                continue;
            }
            let name = format!("B {b}");
            if !taken.contains(&name) && !names.contains(&name) {
                names.push(name);
            }
        }
        out.push(ObjectRec {
            ra_deg: ra,
            dec_deg: dec,
            mag: None,
            major_arcmin: d,
            minor_arcmin: d,
            pa_deg: None,
            kind: kind::DARK_NEBULA,
            constellation: None,
            opacity: (1..=6).contains(&opacity).then_some(opacity),
            names,
        });
    }
    Ok(out)
}

/// Rodgers, Campbell and Whiteoak's H-alpha emission regions of the southern Milky Way (CDS VII/216, file `rcw.dat`). Position B1950 (moved
/// to J2000), the two axes in arc-minutes, no angle, no magnitude. The cross-identifications ("NGC2327; HS111,113; G2,3") become names where
/// they are NGC, IC, Gum ("Gum 22") or Sharpless-style catalogues; the other survey codes (HS, BBW, E) are dropped.
pub fn parse_rcw(txt: &str) -> Res<Vec<ObjectRec>> {
    let mut out = Vec::new();
    for l in txt.lines().filter(|l| !l.trim().is_empty()) {
        if l.chars().count() < 42 {
            return Err(format!("RCW: a line is too short: {l:?}"));
        }
        let Ok(n) = cols(l, 1, 3).parse::<u32>() else {
            continue;
        };
        let Some((ra, dec)) = b1950_position(
            &cols(l, 20, 21),
            &cols(l, 23, 26),
            &cols(l, 28, 28),
            &cols(l, 29, 30),
            &cols(l, 32, 33),
        ) else {
            return Err(format!("RCW {n}: no position"));
        };
        let axis = |a, b| cols(l, a, b).parse::<f64>().ok().filter(|v| *v > 0.0);
        let (maj, min) = (axis(36, 38), axis(40, 42));
        let mut names = vec![format!("RCW {n}")];
        for id in cols(l, 48, 79).split(';').map(str::trim) {
            let id = id.trim_end_matches('*').trim();
            if let Some(num) = id
                .strip_prefix("NGC")
                .filter(|r| r.trim().chars().all(|c| c.is_ascii_digit()) && !r.trim().is_empty())
            {
                names.push(format!("NGC {}", num.trim()));
            } else if let Some(num) = id
                .strip_prefix("IC")
                .filter(|r| r.trim().chars().all(|c| c.is_ascii_digit()) && !r.trim().is_empty())
            {
                names.push(format!("IC {}", num.trim()));
            } else if let Some(g) = id
                .strip_prefix('G')
                .filter(|r| r.chars().next().is_some_and(|c| c.is_ascii_digit()))
            {
                // "G22,23,24": Gum numbers, comma separated
                for num in g
                    .split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
                {
                    names.push(format!("Gum {num}"));
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        names.retain(|n| seen.insert(n.clone()));
        out.push(ObjectRec {
            ra_deg: ra,
            dec_deg: dec,
            mag: None,
            major_arcmin: maj.or(min),
            minor_arcmin: min.or(maj),
            pa_deg: None,
            kind: kind::EMISSION_NEBULA,
            constellation: None,
            opacity: None,
            names,
        });
    }
    Ok(out)
}

/// The Double Cluster is Caldwell 14. OpenNGC lists it as its own object ("C 14", `*Ass`) and gives the two clusters NGC 869 and NGC 884 no
/// Caldwell number; here they gain "C 14" (and the long name) as a cross-reference, so a search for "C 14" finds all three and the Caldwell
/// object ranks first (it is the primary designation).
pub fn add_caldwell_aliases(objs: &mut [ObjectRec]) {
    for o in objs.iter_mut() {
        if matches!(
            o.names.first().map(String::as_str),
            Some("NGC 869" | "NGC 884")
        ) && !o.names.iter().any(|n| n == "C 14")
        {
            o.names.push("C 14".into());
        }
    }
}

/// IAU-CSN.txt to (named stars, names). Ids are the Hipparcos number when the file gives one, else 500000 + row.
pub fn parse_wgsn(txt: &str) -> Res<(Vec<RawStar>, Vec<StarName>)> {
    let (mut st, mut nm) = (Vec::new(), Vec::new());
    for (row, l) in txt
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#') && !l.starts_with('$'))
        .enumerate()
    {
        if l.chars().count() < 40 {
            continue;
        }
        let chars: Vec<char> = l.chars().collect();
        let diac: String = chars
            .get(18..36)
            .map(|c| c.iter().collect::<String>())
            .unwrap_or_default()
            .trim()
            .to_string();
        let ascii: String = chars[..18.min(chars.len())]
            .iter()
            .collect::<String>()
            .trim()
            .to_string();
        let name = if diac.is_empty() { ascii } else { diac };
        let mut tok: Vec<&str> = l.split_whitespace().collect();
        while tok.last() == Some(&"*") {
            tok.pop();
        }
        if tok.len() < 12 {
            continue;
        }
        let n = tok.len();
        let (dec, ra, hip, mag) = (
            tok[n - 2].parse::<f64>(),
            tok[n - 3].parse::<f64>(),
            tok[n - 5],
            tok[n - 7].parse::<f64>(),
        );
        let (Ok(dec), Ok(ra)) = (dec, ra) else {
            continue;
        };
        if !(-90.0..=90.0).contains(&dec) || !(0.0..360.0).contains(&ra) {
            continue;
        }
        let id = hip
            .parse::<u32>()
            .ok()
            .filter(|h| *h > 0 && *h < 400_000)
            .unwrap_or(500_000 + row as u32);
        let mag = mag
            .ok()
            .filter(|m| (-5.0..20.0).contains(m))
            .unwrap_or(99.0);
        if mag > 15.0 || name.is_empty() {
            continue;
        }
        st.push(RawStar {
            id,
            ra_deg: ra,
            dec_deg: dec,
            mag,
            bv: None,
        });
        nm.push(StarName {
            star_id: id,
            kind: 0,
            name,
        });
    }
    if st.len() < 100 {
        return Err(format!(
            "IAU-CSN gave only {} stars: the file format changed?",
            st.len()
        ));
    }
    Ok((st, nm))
}

fn ring_to_deg(c: &Value) -> Vec<(f64, f64)> {
    c.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| Some((p.get(0)?.as_f64()?.rem_euclid(360.0), p.get(1)?.as_f64()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// d3-celestial's three GeoJSON files to constellations.
pub fn parse_d3(names_json: &str, lines_json: &str, bounds_json: &str) -> Res<Vec<Constellation>> {
    let j = |t: &str| serde_json::from_str::<Value>(t).map_err(|e| e.to_string());
    let (nv, lv, bv) = (j(names_json)?, j(lines_json)?, j(bounds_json)?);
    let feats = |v: &Value| v["features"].as_array().cloned().unwrap_or_default();
    let mut out: Vec<Constellation> = Vec::new();
    for f in feats(&nv) {
        let abbr = f["properties"]["desig"].as_str().unwrap_or("").to_string();
        let name = f["properties"]["name"].as_str().unwrap_or("").to_string();
        let (Some(lon), Some(lat)) = (
            f["geometry"]["coordinates"][0].as_f64(),
            f["geometry"]["coordinates"][1].as_f64(),
        ) else {
            continue;
        };
        if abbr.len() != 3 || out.iter().any(|c| c.abbr == abbr) {
            continue;
        }
        out.push(Constellation {
            abbr,
            name,
            label: (lon.rem_euclid(360.0), lat),
            lines: vec![],
            bounds: vec![],
        });
    }
    for f in feats(&lv) {
        let id = f["id"].as_str().unwrap_or("");
        if let Some(c) = out.iter_mut().find(|c| c.abbr == id) {
            for l in f["geometry"]["coordinates"]
                .as_array()
                .cloned()
                .unwrap_or_default()
            {
                let p = ring_to_deg(&l);
                if p.len() >= 2 {
                    c.lines.push(p);
                }
            }
        }
    }
    for f in feats(&bv) {
        let id = f["id"].as_str().unwrap_or("");
        if let Some(c) = out.iter_mut().find(|c| c.abbr == id) {
            for r in f["geometry"]["coordinates"]
                .as_array()
                .cloned()
                .unwrap_or_default()
            {
                let mut p = ring_to_deg(&r);
                if p.len() > 1 && p.first() == p.last() {
                    p.pop();
                }
                if p.len() >= 3 {
                    c.bounds.push(p);
                }
            }
        }
    }
    if out.len() < 80 {
        return Err(format!(
            "only {} constellations: the d3-celestial format changed?",
            out.len()
        ));
    }
    Ok(out)
}

/// A catalogue file for the star stage: CSV `id,ra_deg,dec_deg,mag,bv` with a header line; `bv` may be empty.
pub fn parse_star_csv(csv: &str) -> Res<Vec<RawStar>> {
    let mut it = csv.lines();
    if it.next().map(|h| h.trim()) != Some("id,ra_deg,dec_deg,mag,bv") {
        return Err("star catalogue header must be: id,ra_deg,dec_deg,mag,bv".into());
    }
    let mut v = Vec::new();
    for (i, l) in it.enumerate() {
        let f: Vec<&str> = l.split(',').collect();
        if f.len() != 5 {
            return Err(format!("star catalogue line {}: 5 fields expected", i + 2));
        }
        let p = |k: usize| {
            f[k].trim()
                .parse::<f64>()
                .map_err(|e| format!("line {}: {e}", i + 2))
        };
        v.push(RawStar {
            id: f[0]
                .trim()
                .parse::<u32>()
                .map_err(|e| format!("line {}: {e}", i + 2))?,
            ra_deg: p(1)?,
            dec_deg: p(2)?,
            mag: p(3)?,
            bv: f[4].trim().parse().ok(),
        });
    }
    Ok(v)
}

fn col(l: &[u8], from: usize, to: usize) -> &str {
    std::str::from_utf8(l.get(from.min(l.len())..to.min(l.len())).unwrap_or(&[]))
        .unwrap_or("")
        .trim()
}

/// Hipparcos (CDS I/239, hip_main.dat): stars brighter than `mag_max` (Johnson V), positions brought from J1991.25 to J2000 with
/// the proper motion. Returns the stars and the number of every HIP row seen (to drop their Tycho-2 twins).
pub fn parse_hip(txt: &str, mag_max: f64) -> Res<(Vec<RawStar>, std::collections::HashSet<u32>)> {
    let (mut v, mut seen, mut rows) = (Vec::new(), std::collections::HashSet::new(), 0usize);
    for l in txt.lines() {
        let b = l.as_bytes();
        if b.len() < 252 || b[0] != b'H' {
            continue;
        }
        let Ok(hip) = col(b, 8, 14).parse::<u32>() else {
            continue;
        };
        rows += 1;
        seen.insert(hip);
        let f = |a, z| col(b, a, z).parse::<f64>().ok();
        let (Some(ra), Some(dec)) = (f(51, 63), f(63 + 1, 76)) else {
            continue;
        };
        let mag = f(41, 46).or_else(|| f(274, 281));
        let Some(mag) = mag.filter(|m| *m < mag_max) else {
            continue;
        };
        let (pmra, pmde) = (f(87, 95).unwrap_or(0.0), f(96, 104).unwrap_or(0.0));
        let dt = 8.75; // J2000.0 - J1991.25
        let dec2 = (dec + pmde * dt / 3.6e6).clamp(-90.0, 90.0);
        let ra2 = (ra + pmra * dt / 3.6e6 / dec.to_radians().cos().max(1e-6)).rem_euclid(360.0);
        v.push(RawStar {
            id: hip,
            ra_deg: ra2,
            dec_deg: dec2,
            mag,
            bv: f(245, 251),
        });
    }
    if rows == 0 {
        return Err("hip_main.dat: no rows: the format changed?".into());
    }
    Ok((v, seen))
}

/// Tycho-2 (CDS I/259, tyc2.dat, concatenated parts): stars brighter than `mag_max` that have no Hipparcos twin. V is made from
/// the Tycho BT and VT with the standard relation V = VT - 0.090 (BT - VT), B-V = 0.850 (BT - VT). Ids are `base` + the running index in `out` (pass an empty vector).
pub fn parse_tycho2(
    txt: &str,
    mag_max: f64,
    hip_seen: &std::collections::HashSet<u32>,
    base: u32,
    out: &mut Vec<RawStar>,
) {
    for l in txt.lines() {
        let b = l.as_bytes();
        if b.len() < 150 || b[13] == b'X' {
            continue;
        }
        let f = |a, z| col(b, a, z).parse::<f64>().ok();
        let Some(vt) = f(123, 129) else { continue };
        // a quick reject before the rest of the row is read: VT is within ~0.1 of V at these magnitudes
        if vt >= mag_max + 0.5 {
            continue;
        }
        if col(b, 142, 148)
            .parse::<u32>()
            .is_ok_and(|h| hip_seen.contains(&h))
        {
            continue;
        }
        let (Some(ra), Some(dec)) = (f(15, 27), f(28, 40)) else {
            continue;
        };
        let (mag, bv) = match f(110, 116) {
            Some(bt) => (vt - 0.090 * (bt - vt), Some(0.850 * (bt - vt))),
            None => (vt, None),
        };
        if mag >= mag_max {
            continue;
        }
        out.push(RawStar {
            id: base + out.len() as u32,
            ra_deg: ra,
            dec_deg: dec,
            mag,
            bv,
        });
    }
}

/// A seeded placeholder star field with a realistic magnitude distribution (about 3 times more stars per magnitude).
pub fn synthetic_stars(n: usize, seed: u32, mag_max: f64) -> Vec<RawStar> {
    let mut r = Rng::new(seed);
    let (mmin, span) = (-1.0f64, 10f64.powf(0.5 * (mag_max + 1.0)) - 1.0);
    (0..n)
        .map(|i| {
            let ra = r.f64() * 360.0;
            let dec = (r.f64() * 2.0 - 1.0).asin().to_degrees();
            let mag = mmin + 2.0 * (1.0 + r.f64() * span).log10();
            let bv = -0.25 + 1.95 * r.f64().powf(1.4);
            RawStar {
                id: 200_000 + i as u32,
                ra_deg: ra,
                dec_deg: dec,
                mag: mag.min(mag_max - 1e-3),
                bv: Some(bv),
            }
        })
        .collect()
}

// ---------- the build ----------

pub struct Inputs<'a> {
    pub sources: &'a Value,
    /// download bytes by the file name given in sources.json
    pub file: &'a dyn Fn(&str) -> Res<Vec<u8>>,
    /// a real star catalogue: (source id, CSV text); None builds the synthetic placeholder field
    pub star_catalogue: Option<(String, String)>,
    pub synthetic_count: usize,
    /// build the star field from the ESA catalogues (Hipparcos + Tycho-2) in the downloads; they are non-commercial data
    pub esa_stars: bool,
    /// the explicit flag a non-commercial source needs (`--allow-non-commercial`)
    pub allow_non_commercial: bool,
    /// the DSS cutout list (`tools/pack/dss2-red-cutouts.json`) and the WebP quality: builds the image file too
    pub images: Option<(&'a Value, f32)>,
    /// the all-sky tile files (ADR 0016), made by `build-tiles`: loaded after the first frame, each with the sources it is made from
    pub tiles: Option<&'a [TileOut]>,
}

/// One tile file of the pack and where its pictures come from.
pub struct TileOut {
    pub path: String,
    pub bytes: Vec<u8>,
    pub count: usize,
    /// source ids in sources.json (each with its own licence file)
    pub sources: Vec<&'static str>,
    pub spdx: &'static str,
}

/// Names of the Tycho-2 download parts.
pub const TYCHO2_PARTS: usize = 20;
/// Tycho-2 stars without a Hipparcos number get ids from here (below the body ids at 1,000,000).
pub const TYCHO_ID_BASE: u32 = 600_000;
pub const BASE_MAG: f64 = 9.0;

pub(crate) fn gunzip(b: &[u8]) -> Res<String> {
    use std::io::Read;
    let mut t = String::new();
    flate2::read::GzDecoder::new(b)
        .read_to_string(&mut t)
        .map_err(|e| format!("gunzip: {e}"))?;
    Ok(t)
}

const BANDS: [(f64, f64, u8, u8); 5] = [
    (-30.0, 6.5, 1, 0),
    (6.5, 9.0, 2, 1),
    (9.0, 10.0, 3, 2),
    (10.0, 11.0, 4, 3),
    (11.0, 12.0, 5, 4),
];

pub(crate) fn text(b: Vec<u8>) -> Res<String> {
    String::from_utf8(b).map_err(|e| e.to_string())
}

pub(crate) fn src_entry(v: &Value) -> Source {
    Source {
        id: s(v, "id").into(),
        name: s(v, "name").into(),
        url: s(v, "url").into(),
        spdx: s(v, "spdx").into(),
        license: s(v, "license").into(),
        license_url: s(v, "license_url").into(),
        attribution: s(v, "attribution").into(),
        retrieved: s(v, "retrieved").into(),
        non_commercial: non_commercial(s(v, "spdx")),
    }
}

/// Build the whole pack: returns (path, bytes) pairs, `manifest.json` last. Deterministic.
pub fn build(inp: &Inputs) -> Res<Vec<(String, Vec<u8>)>> {
    validate_sources(inp.sources)?;
    let pack = &inp.sources["pack"];
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut entries: Vec<FileEntry> = Vec::new();
    let mut used: Vec<String> = Vec::new();
    let add = |out: &mut Vec<(String, Vec<u8>)>,
               entries: &mut Vec<FileEntry>,
               path: &str,
               role: &str,
               bytes: Vec<u8>,
               srcs: &[&str],
               spdx: &str,
               f: &dyn Fn(&mut FileEntry)| {
        let mut e = FileEntry {
            path: path.into(),
            role: role.into(),
            sha256: sha256_hex(&bytes),
            bytes: bytes.len() as u64,
            sources: srcs.iter().map(|x| x.to_string()).collect(),
            spdx: spdx.into(),
            ..Default::default()
        };
        f(&mut e);
        entries.push(e);
        out.push((path.into(), bytes));
    };
    // 1. the star field: the ESA catalogues, a real catalogue (explicit licence required) or the synthetic placeholder
    let mut star_ids: Vec<&str> = Vec::new();
    let (field, field_src, synthetic) = if inp.esa_stars {
        for id in ["esa-hipparcos", "esa-tycho2"] {
            let sv = source(inp.sources, id)?;
            if non_commercial(s(sv, "spdx")) && !inp.allow_non_commercial {
                return Err(format!(
                    "source {id} is non-commercial ({}): build it only with --allow-non-commercial",
                    s(sv, "spdx")
                ));
            }
            star_ids.push(id);
        }
        let (mut field, seen) = parse_hip(&text((inp.file)("hip_main.dat")?)?, BASE_MAG)?;
        let mut tyc = Vec::new();
        for k in 0..TYCHO2_PARTS {
            parse_tycho2(
                &gunzip(&(inp.file)(&format!("tyc2.dat.{k:02}.gz"))?)?,
                BASE_MAG,
                &seen,
                TYCHO_ID_BASE,
                &mut tyc,
            );
        }
        if TYCHO_ID_BASE as usize + tyc.len() >= 1_000_000 {
            return Err("too many Tycho-2 stars for the id range".into());
        }
        field.extend(tyc);
        field.sort_by_key(|x| x.id);
        if field.len() < 100_000 {
            return Err(format!(
                "only {} stars from the ESA catalogues: the files are incomplete?",
                field.len()
            ));
        }
        (field, "esa-hipparcos".to_string(), false)
    } else {
        match &inp.star_catalogue {
            Some((id, csv)) => {
                let sv = source(inp.sources, id)?;
                if s(sv, "kind") != "stars" || sv.get("synthetic") == Some(&Value::Bool(true)) {
                    return Err(format!("source {id} is not a real star catalogue"));
                }
                if non_commercial(s(sv, "spdx")) && !inp.allow_non_commercial {
                    return Err(format!(
                        "source {id} is non-commercial: build it only with --allow-non-commercial"
                    ));
                }
                star_ids.push(id);
                (parse_star_csv(csv)?, id.clone(), false)
            }
            None => (
                synthetic_stars(inp.synthetic_count, 20_261_216, 9.0),
                "synthetic-stars".to_string(),
                true,
            ),
        }
    };
    let star_src_list: Vec<String> = if inp.esa_stars {
        vec!["esa-hipparcos".into(), "esa-tycho2".into()]
    } else {
        vec![field_src.clone()]
    };
    for id in &star_src_list {
        used.push(id.clone());
    }
    let fsrc = source(inp.sources, &field_src)?;
    let any_nc = star_src_list
        .iter()
        .any(|id| source(inp.sources, id).is_ok_and(|x| non_commercial(s(x, "spdx"))));
    for (lo, hi, order, layer) in BANDS {
        let band: Vec<RawStar> = field
            .iter()
            .filter(|x| x.mag >= lo && x.mag < hi)
            .cloned()
            .collect();
        if band.is_empty() && layer > 1 {
            continue;
        }
        let bytes = stars::write(&band, order, layer, lo.max(-2.0), hi);
        let (cnt, lo2) = (band.len() as u64, lo.max(-2.0));
        add(
            &mut out,
            &mut entries,
            &format!("stars-L{layer}.svs"),
            "stars",
            bytes,
            &star_src_list.iter().map(String::as_str).collect::<Vec<_>>(),
            s(fsrc, "spdx"),
            &|e| {
                e.layer = Some(layer);
                e.mag_lo = Some(lo2);
                e.mag_hi = Some(hi);
                e.order = Some(order);
                e.count = Some(cnt);
                e.optional = layer > 1;
                e.synthetic = synthetic;
            },
        );
    }
    // 2. the IAU named stars and their names
    let wgsn = source(inp.sources, "iau-wgsn")?;
    let (named, nm) = parse_wgsn(&text((inp.file)("IAU-CSN.txt")?)?)?;
    // a named star that the field already holds (same HIP number) is not drawn twice; its name stays
    let have: std::collections::HashSet<u32> = field.iter().map(|x| x.id).collect();
    let named: Vec<RawStar> = named
        .into_iter()
        .filter(|x| !have.contains(&x.id))
        .collect();
    used.push("iau-wgsn".into());
    let cnt = named.len() as u64;
    add(
        &mut out,
        &mut entries,
        "stars-named.svs",
        "stars",
        stars::write(&named, 1, 10, -2.0, 15.0),
        &["iau-wgsn"],
        s(wgsn, "spdx"),
        &|e| {
            e.layer = Some(10);
            e.mag_lo = Some(-2.0);
            e.mag_hi = Some(15.0);
            e.order = Some(1);
            e.count = Some(cnt);
        },
    );
    add(
        &mut out,
        &mut entries,
        "names.svn",
        "names",
        names::write(&nm),
        &["iau-wgsn"],
        s(wgsn, "spdx"),
        &|e| e.count = Some(nm.len() as u64),
    );
    // 3. constellations
    let d3 = source(inp.sources, "d3-celestial")?;
    let cons = parse_d3(
        &text((inp.file)("d3-constellations.json")?)?,
        &text((inp.file)("d3-constellations.lines.json")?)?,
        &text((inp.file)("d3-constellations.bounds.json")?)?,
    )?;
    used.push("d3-celestial".into());
    add(
        &mut out,
        &mut entries,
        "lines.svl",
        "lines",
        lines::write(&cons),
        &["d3-celestial"],
        s(d3, "spdx"),
        &|e| e.count = Some(cons.len() as u64),
    );
    // 4. deep-sky objects, a file of their own
    let ngc = source(inp.sources, "openngc")?;
    let mut objs = parse_openngc(&text((inp.file)("OpenNGC-NGC.csv")?)?)?;
    objs.extend(parse_openngc(&text((inp.file)("OpenNGC-addendum.csv")?)?)?);
    used.push("openngc".into());
    // the framing targets (4b) are the OpenNGC objects as they are: the cross-references added below do not change that set
    let ngc_only = objs.clone();
    add_caldwell_aliases(&mut objs);
    add(
        &mut out,
        &mut entries,
        "objects.svo",
        "objects",
        objects::write(&objs),
        &["openngc"],
        s(ngc, "spdx"),
        &|e| e.count = Some(objs.len() as u64),
    );
    // 4a. Lynds' dark nebulae and the RCW emission regions: a file of their own (their terms are not OpenNGC's, ADR 0075's lesson)
    let (ldn_src, rcw_src) = (
        source(inp.sources, "lynds-ldn")?,
        source(inp.sources, "rcw")?,
    );
    let taken: std::collections::HashSet<String> =
        objs.iter().flat_map(|o| o.names.iter().cloned()).collect();
    let mut neb = parse_ldn(&text((inp.file)("VizieR-VII7A-ldn.dat")?)?, &taken)?;
    let gz = (inp.file)("VizieR-VII216-rcw.dat.gz")?;
    neb.extend(parse_rcw(&text(images::gunzip(&gz)?)?)?);
    used.push("lynds-ldn".into());
    used.push("rcw".into());
    add(
        &mut out,
        &mut entries,
        "objects-nebulae.svo",
        "objects",
        objects::write(&neb),
        &["lynds-ldn", "rcw"],
        s(ldn_src, "spdx"),
        &|e| e.count = Some(neb.len() as u64),
    );
    add(
        &mut out,
        &mut entries,
        s(ldn_src, "license_file"),
        "license",
        format!(
            "Lynds' Catalogue of Dark Nebulae and the RCW catalogue of H-alpha emission regions: terms not confirmed.\n\n{}\n\n{}\n\n{}\n",
            s(ldn_src, "attribution"),
            s(rcw_src, "attribution"),
            s(ldn_src, "terms_read")
        )
        .into_bytes(),
        &["lynds-ldn", "rcw"],
        s(ldn_src, "spdx"),
        &|_| {},
    );
    // 4b. the sky pictures (DSS2 red cutouts), a file of their own
    let mut image_notice = false;
    if let Some((list, quality)) = inp.images {
        let dss = source(inp.sources, "dss2-red")?;
        if non_commercial(s(dss, "spdx")) && !inp.allow_non_commercial {
            return Err(format!(
                "source dss2-red is non-commercial ({}): build it only with --allow-non-commercial",
                s(dss, "spdx")
            ));
        }
        let targets = images::plan(&ngc_only);
        let (bytes, n, missing) = images::build_images(&targets, list, inp.file, quality)?;
        if !missing.is_empty() {
            eprintln!(
                "note: no DSS cutout for {} objects: {}",
                missing.len(),
                missing.join(", ")
            );
        }
        used.push("dss2-red".into());
        add(
            &mut out,
            &mut entries,
            "images-dss2-red.svi",
            "images",
            bytes,
            &["dss2-red"],
            s(dss, "spdx"),
            &|e| {
                e.count = Some(n as u64);
                e.optional = true;
            },
        );
        add(
            &mut out,
            &mut entries,
            s(dss, "license_file"),
            "license",
            include_str!("../../../tools/pack/licenses/LICENSE-DATA-images-DSS2.txt")
                .as_bytes()
                .to_vec(),
            &["dss2-red"],
            s(dss, "spdx"),
            &|_| {},
        );
        image_notice = true;
    }
    // 4c. the all-sky tiles: Gaia colour map and, in the finest tiles, DSS2 cutouts; files of their own, loaded after the first frame
    if let Some(tl) = inp.tiles {
        let mut ids: Vec<&str> = Vec::new();
        for t in tl {
            for id in &t.sources {
                if !ids.contains(id) {
                    ids.push(id);
                }
            }
        }
        for id in &ids {
            let src = source(inp.sources, id)?;
            if non_commercial(s(src, "spdx")) && !inp.allow_non_commercial {
                return Err(format!(
                    "source {id} is non-commercial ({}): build it only with --allow-non-commercial",
                    s(src, "spdx")
                ));
            }
        }
        for t in tl {
            let src: Vec<&str> = t.sources.to_vec();
            let n = t.count;
            add(
                &mut out,
                &mut entries,
                &t.path,
                "tiles",
                t.bytes.clone(),
                &src,
                t.spdx,
                &|e| {
                    e.count = Some(n as u64);
                    e.optional = true;
                },
            );
        }
        for id in &ids {
            if used.iter().all(|u| u != id) {
                used.push((*id).into());
            }
            let src = source(inp.sources, id)?;
            let text: &str = match *id {
                "gaia-sky-dr4" => {
                    include_str!("../../../tools/pack/licenses/LICENSE-DATA-sky-gaia.txt")
                }
                "dss2-red" => {
                    include_str!("../../../tools/pack/licenses/LICENSE-DATA-images-DSS2.txt")
                }
                other => return Err(format!("no licence text for tile source {other}")),
            };
            if entries.iter().all(|e| e.path != s(src, "license_file")) {
                add(
                    &mut out,
                    &mut entries,
                    s(src, "license_file"),
                    "license",
                    text.as_bytes().to_vec(),
                    &[id],
                    s(src, "spdx"),
                    &|_| {},
                );
            }
        }
        image_notice = true;
    }
    // 5. licence texts next to the files
    let lic = |f: &str| (inp.file)(f);
    add(
        &mut out,
        &mut entries,
        s(ngc, "license_file"),
        "license",
        lic("OpenNGC-CC-BY-SA-4.0.txt")?,
        &["openngc"],
        "CC-BY-SA-4.0",
        &|_| {},
    );
    add(
        &mut out,
        &mut entries,
        s(d3, "license_file"),
        "license",
        lic("d3-LICENSE")?,
        &["d3-celestial"],
        "BSD-3-Clause",
        &|_| {},
    );
    let iau = format!("IAU Catalog of Star Names (WGSN), https://www.iau.org/public/themes/naming_stars/\nLicence: Creative Commons Attribution (CC BY), as stated by the IAU in the file header.\n\n{}\n", s(wgsn, "terms_read"));
    add(
        &mut out,
        &mut entries,
        "licenses/CC-BY-IAU-WGSN.txt",
        "license",
        iau.into_bytes(),
        &["iau-wgsn"],
        "CC-BY-4.0",
        &|_| {},
    );
    if inp.esa_stars {
        let esa = source(inp.sources, "esa-hipparcos")?;
        add(
            &mut out,
            &mut entries,
            s(esa, "license_file"),
            "license",
            include_str!("../../../tools/pack/licenses/LICENSE-DATA-stars-ESA.txt")
                .as_bytes()
                .to_vec(),
            &["esa-hipparcos", "esa-tycho2"],
            "CC-BY-NC-3.0-IGO",
            &|_| {},
        );
    }
    if synthetic {
        add(&mut out, &mut entries, "licenses/CC0-1.0-synthetic-stars.txt", "license", b"The synthetic star field is generated by skyview-packer from a fixed seed. It contains no third-party data and is dedicated to the public domain (CC0 1.0). It is NOT a real sky.\n".to_vec(), &["synthetic-stars"], "CC0-1.0", &|_| {});
    }
    let mut srcs: Vec<Source> = used
        .iter()
        .map(|id| source(inp.sources, id).map(src_entry))
        .collect::<Res<_>>()?;
    srcs.dedup_by(|a, b| a.id == b.id);
    let m = Manifest {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        pack_version: s(pack, "pack_version").into(),
        generated: s(pack, "generated").into(),
        name: s(pack, "name").into(),
        star_id_scheme: "HIP".into(),
        notice: if synthetic {
            s(pack, "notice_synthetic").into()
        } else if any_nc && image_notice {
            format!("{} {}", s(pack, "notice"), s(pack, "notice_images"))
        } else if any_nc {
            s(pack, "notice").into()
        } else {
            String::new()
        },
        sources: srcs,
        files: entries,
    };
    out.push(("manifest.json".into(), m.to_json().into_bytes()));
    Ok(out)
}
