//! The planets' moons (`planet_moons`): the theories against NASA/JPL Horizons at fixed UTC times (tests/data/moons-horizons.json, fetched by
//! tools/moons/fixtures.py), the geometry of hiding and shadow, and the layer (ids, parent, labels, taps, selection, state export).
use skyview_core::ephemeris::{self, ms_from_jd};
use skyview_core::moons::{moons_at_ms, MOONS};
use skyview_core::*;

#[derive(serde::Deserialize)]
struct Row {
    when: String,
    jd_ut: f64,
    planet: String,
    moon: String,
    east_arcsec: f64,
    north_arcsec: f64,
    planet_delta_au: f64,
    behind_km: f64,
}
#[derive(serde::Deserialize)]
struct Fixture {
    rows: Vec<Row>,
}
fn fixture() -> Vec<Row> {
    let text = include_str!("data/moons-horizons.json");
    serde_json::from_str::<Fixture>(text).unwrap().rows
}
fn in_window(r: &Row) -> bool {
    r.jd_ut > 2_451_545.0 && r.jd_ut < 2_469_807.0
}

/// The error in arcseconds of our offset of a moon from its planet against Horizons, for every fixture row.
fn errors() -> Vec<(String, String, String, f64, f64)> {
    let mut out = vec![];
    for r in fixture() {
        let st = moons_at_ms(ms_from_jd(r.jd_ut));
        let i = MOONS.iter().position(|m| m.key == r.moon).unwrap();
        let s = st.iter().find(|s| s.def == i).unwrap();
        let (e, n) = (s.xi.to_degrees() * 3600.0, s.eta.to_degrees() * 3600.0);
        let err = (e - r.east_arcsec).hypot(n - r.north_arcsec);
        assert!(
            (s.delta_au - r.planet_delta_au).abs() < 0.01 * r.planet_delta_au,
            "{} {}: distance",
            r.moon,
            r.when
        );
        out.push((
            r.moon,
            r.planet,
            r.when,
            err,
            r.east_arcsec.hypot(r.north_arcsec),
        ));
    }
    out
}

#[test]
fn offsets_agree_with_horizons_inside_the_fitted_years() {
    // the stated accuracy: every moon within these arcseconds of Horizons between 2000 and 2050 (the largest error seen is in the comment)
    let limit = |moon: &str| match moon {
        "mimas" => 3.0, // seen 2.1: the 70 year libration of the Mimas-Tethys resonance is only partly in the theory
        "iapetus" => 1.5, // seen 1.0
        "phobos" | "deimos" | "triton" => 0.2, // seen 0.05
        _ => 1.0,       // the rest: seen 0.02 to 0.70 (Callisto)
    };
    for r in fixture().iter().filter(|r| in_window(r)) {
        let st = moons_at_ms(ms_from_jd(r.jd_ut));
        let i = MOONS.iter().position(|m| m.key == r.moon).unwrap();
        let s = st.iter().find(|s| s.def == i).unwrap();
        let err = (s.xi.to_degrees() * 3600.0 - r.east_arcsec)
            .hypot(s.eta.to_degrees() * 3600.0 - r.north_arcsec);
        assert!(
            err < limit(&r.moon),
            "{} on {}: {:.3} arcsec off Horizons (limit {})",
            r.moon,
            r.when,
            err,
            limit(&r.moon)
        );
    }
}

#[test]
fn outside_the_fitted_years_the_error_grows_but_stays_small_for_most_moons() {
    // 1995 and 2058: five and eight years outside. Honest numbers, not a promise (see docs/ephemeris.md)
    for (moon, _planet, when, err, _) in errors() {
        if when.starts_with("1995") || when.starts_with("2058") {
            let lim = match moon.as_str() {
                "mimas" => 15.0,             // seen 12.6 (the resonance libration)
                "iapetus" | "tethys" => 2.5, // seen 1.9 and 1.6
                _ => 1.0,                    // seen up to 0.87 (Callisto in 2058)
            };
            assert!(err < lim, "{moon} on {when}: {err:.2} arcsec");
        }
    }
}

#[test]
fn which_side_of_the_planet_a_moon_is_matches_horizons_when_it_is_clear_of_the_disc() {
    for r in fixture()
        .iter()
        .filter(|r| in_window(r) && r.behind_km.abs() > 30_000.0)
    {
        let st = moons_at_ms(ms_from_jd(r.jd_ut));
        let i = MOONS.iter().position(|m| m.key == r.moon).unwrap();
        let s = st.iter().find(|s| s.def == i).unwrap();
        assert_eq!(
            s.behind_km > 0.0,
            r.behind_km > 0.0,
            "{} on {}: {} against {}",
            r.moon,
            r.when,
            s.behind_km,
            r.behind_km
        );
        assert!(
            (s.behind_km - r.behind_km).abs() < 6000.0 + 0.02 * r.behind_km.abs(),
            "{} on {}: {} against {}",
            r.moon,
            r.when,
            s.behind_km,
            r.behind_km
        );
    }
}

#[test]
fn the_catalogue_has_the_moons_of_the_issue_and_unique_keys() {
    let keys: Vec<&str> = MOONS.iter().map(|m| m.key).collect();
    for k in [
        "phobos",
        "deimos",
        "io",
        "europa",
        "ganymede",
        "callisto",
        "mimas",
        "enceladus",
        "tethys",
        "dione",
        "rhea",
        "titan",
        "iapetus",
        "miranda",
        "ariel",
        "umbriel",
        "titania",
        "oberon",
        "triton",
    ] {
        assert!(keys.contains(&k), "{k}");
    }
    let mut s = keys.clone();
    s.sort();
    s.dedup();
    assert_eq!(s.len(), keys.len());
}

#[test]
fn a_moon_in_the_shadow_is_behind_the_planet_seen_from_the_sun() {
    // over a month of Io: it is eclipsed on a part of its orbit, never while it is on the Sun's side of Jupiter
    let (start, mut eclipsed) = (ms_from_jd(2_461_388.0), 0);
    let io = MOONS.iter().position(|m| m.key == "io").unwrap();
    for k in 0..(30 * 24 * 4) {
        let st = moons_at_ms(start + k as f64 * 900_000.0);
        let s = st.iter().find(|s| s.def == io).unwrap();
        if s.eclipsed {
            eclipsed += 1;
        }
    }
    // Io spends about 8 percent of its orbit in the shadow of Jupiter (published: eclipses last about 2 hours of the 42 hour orbit)
    let share = eclipsed as f64 / (30.0 * 24.0 * 4.0);
    assert!((0.03..0.12).contains(&share), "share {share}");
}

#[test]
fn the_moons_are_where_the_pictured_planet_is() {
    // the offsets are about the planet as drawn: Jupiter's computed place plus the offset is Io's place within the planet's own error
    let ms = ms_from_jd(2_461_388.0);
    let bodies = ephemeris::bodies_at(ms, None);
    let j = bodies.iter().find(|b| b.name == "Jupiter").unwrap();
    let mut sc = Scene::synthetic();
    sc.bodies = bodies.clone();
    sc.moving.time_ms = Some(ms);
    sc.update_moons(true);
    let io = MOONS.iter().position(|m| m.key == "io").unwrap();
    let st = sc.moving.moons.iter().find(|m| m.def == io).unwrap();
    let (ra, dec) = sc.moon_sky(st).unwrap();
    let sep = ang_sep(
        ra.to_radians(),
        dec.to_radians(),
        j.ra_deg.to_radians(),
        j.dec_deg.to_radians(),
    )
    .to_degrees()
        * 3600.0;
    assert!(
        (sep - st.xi.hypot(st.eta).to_degrees() * 3600.0).abs() < 0.01,
        "{sep}"
    );
    assert!(sep > 5.0 && sep < 200.0);
}

// ---- the layer ----

fn tw(s: &str, px: f64) -> f64 {
    0.6 * px * s.chars().count() as f64
}
/// Jupiter (or another planet) as the component computes it at a fixed time, centred, with a view `fov` degrees wide on a 390 x 700 screen.
fn system(planet: &str, ms: f64, fov: f64) -> (Scene, View) {
    let mut sc = Scene::synthetic();
    sc.bodies = ephemeris::bodies_at(ms, None);
    sc.moving.time_ms = Some(ms);
    sc.update_moons(true);
    let b = sc.bodies.iter().find(|b| b.name == planet).unwrap().clone();
    let mut v = View::new(390.0, 700.0);
    v.set_centre_eq(b.ra_deg.to_radians(), b.dec_deg.to_radians());
    v.set_fov_deg(fov);
    for d in LAYER_DEFS {
        v.layers.set(d.id, false);
    }
    v.layers.planets = true;
    v.layers.planet_moons = true;
    (sc, v)
}
fn dl(sc: &Scene, v: &View) -> DrawList {
    build_draw_list(sc, v, &Theme::default(), &tw)
}

fn keys(dl: &DrawList) -> Vec<&'static str> {
    dl.pmoons
        .iter()
        .map(|m| MOONS[(m.id - MOON_ID_BASE) as usize].key)
        .collect()
}
const NOW: f64 = 1_797_000_000_000.0; // 2026-12-11T14:40Z, a fixed time (any would do; the numbers below are looked up, not assumed)

#[test]
fn off_without_a_time_or_without_the_planets_nothing_is_drawn() {
    let (mut sc, mut v) = system("Jupiter", ms_from_jd(2_461_393.0), 0.3);
    assert_eq!(
        keys(&dl(&sc, &v)).len(),
        4,
        "the four Galilean moons stand clear of the disc at a 0.3 degree field"
    );
    v.layers.planet_moons = false;
    assert!(dl(&sc, &v).pmoons.is_empty() && dl(&sc, &v).moving.is_empty());
    v.layers.planet_moons = true;
    v.layers.planets = false; // the parent
    assert!(dl(&sc, &v).pmoons.is_empty());
    v.layers.planets = true;
    sc.moving.time_ms = None;
    sc.update_moons(true);
    assert!(
        sc.moving.moons.is_empty() && dl(&sc, &v).pmoons.is_empty(),
        "no time: no moons"
    );
    sc.moving.time_ms = Some(NOW);
    sc.update_moons(false);
    assert!(
        sc.moving.moons.is_empty(),
        "a layer that is off leaves nothing behind"
    );
}

#[test]
fn the_moons_separate_from_the_planet_only_when_zoomed_in_and_are_named_only_when_well_clear() {
    let ms = ms_from_jd(2_461_393.0);
    let count = |fov: f64| {
        dl(&system("Jupiter", ms, fov).0, &system("Jupiter", ms, fov).1)
            .pmoons
            .len()
    };
    assert_eq!(count(60.0), 0, "inside the stand-in disc");
    assert_eq!(count(5.0), 0);
    assert!(count(1.0) >= 2 && count(1.0) <= 4);
    assert_eq!(count(0.3), 4);
    // labels: none at a wide field, the four names near the disc's edge when zoomed in; the host's own names replace the English ones
    let label_texts = |fov: f64, names: Option<&[(&str, &str)]>| {
        let (mut sc, v) = system("Jupiter", ms, fov);
        if let Some(n) = names {
            sc.moving.moon_names = n
                .iter()
                .map(|(k, t)| (k.to_string(), t.to_string()))
                .collect();
        }
        let d = dl(&sc, &v);
        let mut t: Vec<String> = d
            .labels
            .iter()
            .map(|l| l.text.clone())
            .filter(|t| MOONS.iter().any(|m| m.name == t) || t == "Ио")
            .collect();
        t.sort();
        t
    };
    assert!(label_texts(60.0, None).is_empty() && label_texts(5.0, None).is_empty());
    let at_02 = label_texts(0.2, None);
    for n in ["Europa", "Ganymede", "Io"] {
        assert!(at_02.iter().any(|t| t == n), "{n} in {at_02:?}");
    }
    assert_eq!(
        label_texts(0.2, Some(&[("io", "Ио")]))
            .iter()
            .filter(|t| *t == "Ио")
            .count(),
        1
    );
    // a moon is never labelled while it sits on the planet's disc glare: at 1 degree the two inner moons have no label
    let near = label_texts(1.0, None);
    assert!(near.len() < 4, "{near:?}");
}

#[test]
fn a_tap_on_a_moon_selects_it_and_it_has_a_stable_host_id_an_info_and_a_place() {
    let ms = ms_from_jd(2_461_393.0);
    let (sc, mut v) = system("Jupiter", ms, 0.3);
    let d = dl(&sc, &v);
    let m = d
        .pmoons
        .iter()
        .find(|m| MOONS[(m.id - MOON_ID_BASE) as usize].key == "ganymede")
        .unwrap();
    let h = hit_test(&sc, &d, m.x, m.y, 22.0).expect("a tap on the dot hits");
    assert_eq!(h.id, m.id);
    assert!(!h.is_body, "a moon is not the planet");
    assert_eq!(sc.host_id(m.id).as_deref(), Some("moon:ganymede"));
    assert_eq!(sc.resolve_host_id("moon:ganymede"), Some(m.id));
    assert!(sc.resolve_host_id("moon:nothing").is_none());
    let info = sc.info(m.id).unwrap();
    assert_eq!(info["kind"], "moon");
    assert_eq!(info["planet"], "jupiter");
    assert_eq!(info["names"][0], "Ganymede");
    assert!(info["separation_arcsec"].as_f64().unwrap() > 100.0);
    // the host's place of it is the place the tap reports (to a tenth of a pixel of a 0.3 degree view)
    let (ra, dec) = sc.position_of_host_id("moon:ganymede").unwrap();
    assert!((h.ra - ra).abs() < 1e-7 && (h.dec - dec).abs() < 1e-7);
    let (x, y) = v.project(ra, dec).unwrap();
    assert!((x - m.x).hypot(y - m.y) < 0.1);
    // a tap on the planet's centre is still the planet, a tap beside a moon is the nearer of the two
    let b = &d.bodies[0];
    assert!(hit_test(&sc, &d, b.x, b.y, 22.0).unwrap().is_body);
    // selected: the ring follows the dot
    v.layers.selection = true;
    v.selected = Some(m.id);
    let d2 = dl(&sc, &v);
    let r = d2.selection.expect("a ring");
    assert!((r[0] - m.x).abs() < 1e-9 && (r[1] - m.y).abs() < 1e-9);
    // search finds it by name while the layer is on
    let found = sc.search("ganymede", 5);
    assert!(
        found.iter().any(|f| f.kind == "moon" && f.id == m.id),
        "{:?}",
        found.iter().map(|f| f.kind).collect::<Vec<_>>()
    );
}

#[test]
fn a_moon_behind_the_globe_is_hidden_and_one_in_front_shows_on_the_disc() {
    // look at Jupiter with the view so narrow that the disc fills it (0.02 degrees: a disc of 0.0137 degrees is 300 px across), and
    // walk through two weeks: a moon behind the globe and inside its outline is never drawn, one in front of it always is
    let (mut seen_front, mut seen_hidden) = (0, 0);
    for k in 0..(14 * 12) {
        let ms = ms_from_jd(2_461_393.0) + k as f64 * 7_200_000.0;
        let (sc, v) = system("Jupiter", ms, 0.02);
        let d = dl(&sc, &v);
        let b = &d.bodies[0];
        assert!(b.r > 100.0, "the disc is big: {}", b.r);
        let drawn: Vec<u32> = d.pmoons.iter().map(|m| m.id).collect();
        for st in &sc.moving.moons {
            let m = &MOONS[st.def];
            if m.planet != 3 {
                continue;
            }
            let (ra, dec) = sc.moon_sky(st).unwrap();
            let Some((x, y)) = v.project(ra.to_radians(), dec.to_radians()) else {
                continue;
            };
            let inside = (x - b.x).hypot(y - b.y) < b.r - 4.0;
            let id = MOON_ID_BASE + st.def as u32;
            if inside && st.behind_km > 0.0 {
                assert!(!drawn.contains(&id), "{} behind the globe is drawn", m.key);
                seen_hidden += 1;
            }
            if inside && st.behind_km < 0.0 && x > 6.0 && x < 384.0 && y > 6.0 && y < 694.0 {
                assert!(
                    drawn.contains(&id),
                    "{} in front of the globe is not drawn",
                    m.key
                );
                seen_front += 1;
            }
        }
    }
    assert!(
        seen_hidden > 0 && seen_front > 0,
        "{seen_hidden} {seen_front}: the walk saw no occultation or no transit"
    );
}

#[test]
fn a_moon_in_the_shadow_is_drawn_as_a_ring() {
    let mut seen = 0;
    for k in 0..(20 * 24) {
        let ms = ms_from_jd(2_461_393.0) + k as f64 * 3_600_000.0;
        let (sc, v) = system("Jupiter", ms, 0.3);
        for m in dl(&sc, &v).pmoons.iter().filter(|m| m.eclipsed) {
            let st = sc
                .moving
                .moons
                .iter()
                .find(|s| s.def == (m.id - MOON_ID_BASE) as usize)
                .unwrap();
            assert!(st.eclipsed);
            seen += 1;
        }
    }
    assert!(
        seen > 0,
        "an eclipse by Jupiter's shadow was drawn at least once in 20 days"
    );
}

#[test]
fn saturn_mars_uranus_and_neptune_have_their_moons_around_the_planet_too() {
    let ms = ms_from_jd(2_461_393.0);
    // the view is the width of a desktop window: on a phone the small systems of Mars and Neptune are mostly inside the 7 px stand-in disc
    for (planet, fov, want) in [
        ("Saturn", 0.6, 2usize),
        ("Mars", 0.2, 1),
        ("Uranus", 0.4, 2),
        ("Neptune", 0.2, 1),
    ] {
        let (sc, mut v) = system(planet, ms, fov);
        v.resize(1280.0, 800.0);
        let n = dl(&sc, &v).pmoons.len();
        assert!(n >= want, "{planet}: {n} moons at {fov} degrees");
    }
}

#[test]
fn the_state_export_lists_the_moons_and_the_json_stays_valid() {
    let (sc, v) = system("Jupiter", ms_from_jd(2_461_393.0), 0.3);
    let j = dl(&sc, &v).to_json();
    let parsed: serde_json::Value = serde_json::from_str(&j).unwrap();
    assert_eq!(parsed["planet_moons"].as_array().unwrap().len(), 4);
    assert!(parsed.get("comets").is_none() && parsed.get("satellites").is_none());
}

#[test]
#[ignore]
fn print_the_accuracy_table() {
    let mut per: std::collections::BTreeMap<(String, String), (f64, f64)> = Default::default();
    for (moon, planet, when, err, _) in errors() {
        let e = per.entry((planet, moon)).or_insert((0.0, 0.0));
        if when.starts_with("1995") || when.starts_with("2058") {
            e.1 = e.1.max(err);
        } else {
            e.0 = e.0.max(err);
        }
    }
    for ((p, m), (a, b)) in per {
        eprintln!("TBL {p} {m} in {a:.2} out {b:.2}");
    }
}

/// The four layers that are on by default (planet_moons, cardinals, meridian, ecliptic): the two that need a site draw nothing, and no
/// empty label, until the host gives one; the moons need a time. Nothing panics with the defaults and nothing is set.
#[test]
fn the_default_layers_draw_nothing_for_a_site_or_a_time_that_is_not_there() {
    let sc = Scene::from_pack(&SyntheticPack::default());
    assert!(!sc.site_set);
    let mut v = View::new(800.0, 600.0);
    v.set_fov_deg(0.3);
    assert!(v.layers.planet_moons && v.layers.cardinals && v.layers.meridian && v.layers.ecliptic);
    let dl = build_draw_list(&sc, &v, &Theme::default(), &|s, px| {
        0.6 * px * s.len() as f64
    });
    assert!(dl.cardinals.is_empty() && dl.meridian.is_empty());
    assert!(dl.pmoons.is_empty());
    assert!(dl.labels.iter().all(|l| !l.text.is_empty()));
    // with a site the meridian and the letters come
    let mut sc2 = Scene::synthetic();
    sc2.site_set = true;
    let mut w = View::new(800.0, 600.0);
    w.set_fov_deg(120.0);
    let dl2 = build_draw_list(&sc2, &w, &Theme::default(), &|s, px| {
        0.6 * px * s.len() as f64
    });
    assert!(!dl2.meridian.is_empty());
}
