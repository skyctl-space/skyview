//! SGP4 against the published verification set (tests/data/sgp4-verification.txt: rows of the Vallado, Crawford, Hujsak and Kelso
//! verification of Spacetrack Report #3, AIAA 2006-6753; the first case, 88888, is the report's own). The near-Earth cases only: a
//! deep-space element set is refused by this model, and a test says so.
use skyview_core::satellites::jd_from_civil;
use skyview_core::sgp4::{Elements, Failure, Refused, Sgp4};
use std::collections::HashMap;

fn num(s: &str) -> f64 {
    s.trim().parse().unwrap()
}
/// a TLE's `13844-3` style number
fn exp_field(s: &str) -> f64 {
    let s = s.trim();
    let (m, e) = s.split_at(s.len() - 2);
    let sign = if m.starts_with('-') { -1.0 } else { 1.0 };
    let digits = m.trim_start_matches(['-', '+', ' ']);
    sign * format!("0.{digits}").parse::<f64>().unwrap() * 10f64.powi(e.parse().unwrap())
}
fn elements(l1: &str, l2: &str) -> Elements {
    let yy: i64 = l1[18..20].trim().parse().unwrap();
    let year = if yy < 57 { 2000 + yy } else { 1900 + yy };
    let day = num(&l1[20..32]);
    let jan1 = jd_from_civil(year, 1, 1, 0, 0, 0.0).unwrap();
    Elements {
        epoch_jd: jan1 + day - 1.0,
        bstar: exp_field(&l1[53..61]),
        inclo: num(&l2[8..16]).to_radians(),
        nodeo: num(&l2[17..25]).to_radians(),
        ecco: format!("0.{}", l2[26..33].trim()).parse().unwrap(),
        argpo: num(&l2[34..42]).to_radians(),
        mo: num(&l2[43..51]).to_radians(),
        no_kozai: num(&l2[52..63]) * 2.0 * std::f64::consts::PI / 1440.0,
    }
}

#[test]
fn near_earth_cases_of_the_published_set_match_to_a_metre() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/sgp4-verification.txt"
    ))
    .unwrap();
    let mut els: HashMap<u32, Elements> = HashMap::new();
    let (mut pending, mut rows) = (None::<String>, vec![]);
    for l in text.lines().filter(|l| !l.starts_with('#')) {
        if l.starts_with("1 ") {
            pending = Some(l.to_string());
        } else if l.starts_with("2 ") {
            let l1 = pending.take().unwrap();
            let id: u32 = l1[2..7].trim().parse().unwrap();
            els.insert(id, elements(&l1, l));
        } else if let Some(r) = l.strip_prefix("V ") {
            let p: Vec<&str> = r.split_whitespace().collect();
            rows.push((
                p[0].parse::<u32>().unwrap(),
                p[1..]
                    .iter()
                    .map(|x| x.parse::<f64>().unwrap())
                    .collect::<Vec<_>>(),
            ));
        }
    }
    assert!(rows.len() >= 20);
    for (id, v) in rows {
        let sat = Sgp4::new(&els[&id]).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let (r, vel) = sat
            .propagate(v[0])
            .unwrap_or_else(|e| panic!("{id} at {}: {e:?}", v[0]));
        for k in 0..3 {
            assert!(
                (r[k] - v[1 + k]).abs() < 1e-3,
                "{id} t={} position {k}: {} against {}",
                v[0],
                r[k],
                v[1 + k]
            );
            assert!(
                (vel[k] - v[4 + k]).abs() < 1e-5,
                "{id} t={} velocity {k}: {} against {}",
                v[0],
                vel[k],
                v[4 + k]
            );
        }
    }
}

#[test]
fn a_deep_space_orbit_is_refused_with_its_reason_and_nonsense_is_invalid() {
    // the verification set's 24 hour GEO satellite 24208 (a period of 24 hours)
    let geo = elements(
        "1 24208U 96044A   06177.04061740 -.00000094  00000-0  10000-3 0  1600",
        "2 24208   3.8536  80.0121 0026640 311.0977  48.3000  1.00778054 36119",
    );
    assert_eq!(Sgp4::new(&geo).unwrap_err(), Refused::DeepSpace);
    let mut bad = geo.clone();
    bad.ecco = 1.2;
    assert_eq!(Sgp4::new(&bad).unwrap_err(), Refused::Invalid);
    bad = geo.clone();
    bad.no_kozai = f64::NAN;
    assert_eq!(Sgp4::new(&bad).unwrap_err(), Refused::Invalid);
    bad = geo;
    bad.no_kozai = -1.0;
    assert_eq!(Sgp4::new(&bad).unwrap_err(), Refused::Invalid);
}

#[test]
fn a_decaying_orbit_ends_in_a_failure_not_a_panic() {
    // the verification set's 22312 decays: its published output ends at 54.2 minutes
    let el = elements(
        "1 22312U 93002D   06094.46235912  .99999999  81888-5  49949-3 0  3953",
        "2 22312  62.1486  77.4698 0308723 267.9229  88.7392 15.95744531 98783",
    );
    let sat = Sgp4::new(&el).unwrap();
    for t in [0.0, 54.0, 100.0, 1440.0, 100_000.0, -100_000.0] {
        match sat.propagate(t) {
            Ok((r, v)) => assert!(r.iter().chain(v.iter()).all(|c| c.is_finite())),
            Err(Failure::Decayed | Failure::Eccentricity | Failure::SemiLatusRectum) => {}
        }
    }
    assert!(
        sat.propagate(100_000.0).is_err(),
        "far past the epoch an orbit with this drag is gone"
    );
}
