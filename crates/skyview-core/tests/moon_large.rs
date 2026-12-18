//! The `moon_large` layer: the Moon at a readable size at every zoom, with the phase and the bright limb from the component's own
//! ephemeris at fixed times (the four quarters of January 2000, Meeus chapter 49), its label (lit share and apparent size), the
//! caption the host supplies, and the tap that selects it like any other body.
use skyview_core::*;
use std::f64::consts::PI;

/// Milliseconds since 1970 of a UTC date and time (proleptic Gregorian, days from civil).
fn ms_utc(y: i64, mo: i64, d: i64, h: i64, mi: i64) -> f64 {
    let (y2, m2) = if mo <= 2 {
        (y - 1, mo + 9)
    } else {
        (y, mo - 3)
    };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    ((days * 24 + h) * 60 + mi) as f64 * 60_000.0
}
fn tw(s: &str, px: f64) -> f64 {
    0.6 * px * s.chars().count() as f64
}
// The four quarters of January 2000 (UTC), the book's and every almanac's.
const NEW: (i64, i64, i64, i64, i64) = (2000, 1, 6, 18, 14);
const FIRST: (i64, i64, i64, i64, i64) = (2000, 1, 14, 13, 34);
const FULL: (i64, i64, i64, i64, i64) = (2000, 1, 21, 4, 40);
const LAST: (i64, i64, i64, i64, i64) = (2000, 1, 28, 7, 57);

fn at(t: (i64, i64, i64, i64, i64)) -> Vec<Body> {
    ephemeris::bodies_at(ms_utc(t.0, t.1, t.2, t.3, t.4), None)
}
fn moon(v: &[Body]) -> Body {
    v.iter().find(|b| b.kind == "moon").unwrap().clone()
}
fn sun(v: &[Body]) -> Body {
    v.iter().find(|b| b.kind == "sun").unwrap().clone()
}
/// A scene of the given bodies and a view on the Moon (`fov` degrees wide) of `w` x `h`.
fn scene_view(bodies: Vec<Body>, w: f64, h: f64, fov: f64, large: bool) -> (Scene, View) {
    let mut s = Scene::synthetic();
    let m = moon(&bodies);
    s.bodies = bodies;
    let mut v = View::new(w, h);
    v.set_fov_deg(fov);
    v.set_centre_eq(m.ra_deg.to_radians(), m.dec_deg.to_radians());
    v.layers.moon_large = large;
    v.moon_caption = "drawn enlarged".into();
    (s, v)
}
fn draw(s: &Scene, v: &View, density: f64) -> DrawList {
    let t = Theme {
        density,
        ..Theme::default()
    };
    build_draw_list(s, v, &t, &tw)
}
fn moon_draw(dl: &DrawList) -> &BodyDraw {
    dl.bodies.iter().find(|b| b.kind == "moon").unwrap()
}
/// The position angle (degrees from north through east) of the second point as seen from the first (the standard formula).
fn position_angle(ra1: f64, d1: f64, ra2: f64, d2: f64) -> f64 {
    let (r1, e1, r2, e2) = (
        ra1.to_radians(),
        d1.to_radians(),
        ra2.to_radians(),
        d2.to_radians(),
    );
    let y = e2.cos() * (r2 - r1).sin();
    let x = e2.sin() * e1.cos() - e2.cos() * e1.sin() * (r2 - r1).cos();
    y.atan2(x).to_degrees().rem_euclid(360.0)
}
fn polygon_area(p: &[[f64; 2]]) -> f64 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (q, r) = (p[i], p[(i + 1) % p.len()]);
        a += q[0] * r[1] - r[0] * q[1];
    }
    a.abs() / 2.0
}
fn centroid(p: &[[f64; 2]]) -> (f64, f64) {
    let n = p.len() as f64;
    (
        p.iter().map(|q| q[0]).sum::<f64>() / n,
        p.iter().map(|q| q[1]).sum::<f64>() / n,
    )
}

#[test]
fn the_four_quarters_have_the_known_lit_share_and_the_bright_limb_faces_the_sun() {
    // new, first quarter, full, last quarter: the lit fraction and the side of the bright limb
    let n = moon(&at(NEW));
    assert!(n.phase < 0.01, "new {}", n.phase);
    let f = moon(&at(FIRST));
    assert!((f.phase - 0.5).abs() < 0.02, "first quarter {}", f.phase);
    let u = moon(&at(FULL));
    assert!(u.phase > 0.99, "full {}", u.phase);
    let l = moon(&at(LAST));
    assert!((l.phase - 0.5).abs() < 0.02, "last quarter {}", l.phase);
    // the bright limb is the position angle of the Sun seen from the Moon (the quarters: the Sun is 90 degrees away, west of the
    // waxing Moon and east of the waning one), computed here with the plain formula from the Sun's and the Moon's positions
    for (t, west) in [(FIRST, true), (LAST, false)] {
        let v = at(t);
        let (m, s) = (moon(&v), sun(&v));
        let pa = position_angle(m.ra_deg, m.dec_deg, s.ra_deg, s.dec_deg);
        let limb = m.limb_deg.unwrap();
        let d = (pa - limb + 540.0).rem_euclid(360.0) - 180.0;
        assert!(d.abs() < 1.0, "{t:?}: limb {limb} Sun at {pa}");
        // west (180..360) when waxing, east (0..180) when waning
        assert_eq!(limb > 180.0, west, "{t:?}: limb {limb}");
    }
}

#[test]
fn the_drawn_lit_part_has_the_lit_share_and_faces_the_limb_on_screen() {
    for t in [NEW, FIRST, FULL, LAST] {
        let (s, v) = scene_view(at(t), 390.0, 700.0, 60.0, true);
        let dl = draw(&s, &v, 1.0);
        let b = moon_draw(&dl);
        let m = moon(&s.bodies);
        assert!((b.phase - m.phase).abs() < 1e-12);
        let Some(limb) = b.limb_px else {
            panic!("no limb on screen");
        };
        let poly = phase_lit_polygon(b.x, b.y, b.r, b.phase, limb);
        if b.phase > 0.999 || b.phase < 0.001 {
            assert!(
                poly.is_empty(),
                "{t:?}: a whole or dark disc has no terminator"
            );
            continue;
        }
        // the lit area is the lit fraction of the disc
        let share = polygon_area(&poly) / (PI * b.r * b.r);
        assert!(
            (share - b.phase).abs() < 0.02,
            "{t:?}: lit area {share}, phase {}",
            b.phase
        );
        // the lit part sits on the limb's side of the centre: the half disc on the side of `limb_px`
        let q = phase_lit_polygon(b.x, b.y, b.r, 0.5, limb);
        let (cx, cy) = centroid(&q);
        let ang = (cy - b.y).atan2(cx - b.x);
        assert!(
            ((ang - limb + 3.0 * PI).rem_euclid(2.0 * PI) - PI).abs() < 0.05,
            "{t:?}: {ang} {limb}"
        );
    }
}

#[test]
fn the_screen_direction_of_the_limb_is_the_sun_direction_in_the_view() {
    // first quarter, a view 20 degrees wide with the Sun placed in the view: the limb points at the Sun's screen position within a few degrees
    let v = at(FIRST);
    let (m, sn) = (moon(&v), sun(&v));
    // put a Sun a few degrees from the Moon in the same direction as the limb (the geometry of the screen mapping, not of the real Sun)
    let limb = m.limb_deg.unwrap();
    let step = 8.0f64.to_radians();
    let (dra, ddec) = (
        step * limb.to_radians().sin() / m.dec_deg.to_radians().cos(),
        step * limb.to_radians().cos(),
    );
    let mut near = sn.clone();
    near.ra_deg = m.ra_deg + dra.to_degrees();
    near.dec_deg = m.dec_deg + ddec.to_degrees();
    let (s, view) = scene_view(vec![m.clone(), near.clone()], 800.0, 600.0, 20.0, true);
    let dl = draw(&s, &view, 1.0);
    let (b, sb) = (
        moon_draw(&dl),
        dl.bodies.iter().find(|b| b.kind == "sun").unwrap(),
    );
    let screen = (sb.y - b.y).atan2(sb.x - b.x);
    let d = (screen - b.limb_px.unwrap() + 3.0 * PI).rem_euclid(2.0 * PI) - PI;
    assert!(
        d.abs().to_degrees() < 3.0,
        "limb {} Sun {}",
        b.limb_px.unwrap(),
        screen
    );
}

#[test]
fn the_moon_is_readable_at_every_zoom_and_true_size_when_that_is_larger() {
    let bodies = at(FIRST);
    let (w, h) = (390.0, 700.0);
    let want = moon_large_radius(w, h, 1.0);
    assert!((26.0..=64.0).contains(&want) && (want - 0.085 * w).abs() < 1e-9);
    for fov in [120.0, 60.0, 20.0, 5.0] {
        let (s, v) = scene_view(bodies.clone(), w, h, fov, true);
        let b = moon_draw(&draw(&s, &v, 1.0)).clone();
        assert!(b.r >= want - 0.2, "fov {fov}: r {}", b.r);
        assert!(
            b.enlarged,
            "fov {fov}: the Moon is 0.5 degrees, drawn enlarged"
        );
        // the layer off: the old size (true size, never under 7 px of radius)
        let (s0, v0) = scene_view(bodies.clone(), w, h, fov, false);
        let b0 = moon_draw(&draw(&s0, &v0, 1.0)).clone();
        assert!(b0.r < want * 0.8 && !b0.enlarged, "fov {fov}: off {}", b0.r);
    }
    // zoomed in so far that the true size is larger than the readable size: the true size, and no "enlarged"
    let (s, v) = scene_view(bodies.clone(), w, h, 0.8, true);
    let (b, b0) = (moon_draw(&draw(&s, &v, 1.0)).clone(), {
        let (s0, v0) = scene_view(bodies, w, h, 0.8, false);
        moon_draw(&draw(&s0, &v0, 1.0)).clone()
    });
    assert!(b.r > want && !b.enlarged, "r {} want {want}", b.r);
    assert!(
        (b.r - b0.r).abs() < 1e-9,
        "the true size is the true size: {} {}",
        b.r,
        b0.r
    );
    // the density scales the limits; a big desktop view is capped
    assert!(
        (moon_large_radius(w, h, 2.0) - 52.0).abs() < 1e-9,
        "the density scales the limits"
    );
    assert!((moon_large_radius(2000.0, 1500.0, 1.0) - 64.0).abs() < 1e-9);
    assert!((moon_large_radius(320.0, 500.0, 1.0) - 27.2).abs() < 1e-9);
}

#[test]
fn only_the_moon_is_enlarged_and_it_is_drawn_first() {
    let mut bodies = at(FULL);
    // a planet in the Moon's own place: it is drawn after the Moon, so the Moon does not cover it
    let mut jup = bodies.iter().find(|b| b.name == "Jupiter").unwrap().clone();
    let m = moon(&bodies);
    jup.ra_deg = m.ra_deg;
    jup.dec_deg = m.dec_deg;
    bodies.retain(|b| b.name != "Jupiter");
    bodies.push(jup);
    let (s, v) = scene_view(bodies, 800.0, 600.0, 30.0, true);
    let dl = draw(&s, &v, 1.0);
    assert_eq!(dl.bodies[0].kind, "moon");
    assert!(dl.bodies[0].enlarged);
    assert!(
        dl.bodies.iter().skip(1).all(|b| !b.enlarged && b.r < 10.0),
        "the others keep their size"
    );
    assert!(dl.to_json().contains("\"enlarged\":true"));
}

#[test]
fn the_label_says_the_lit_share_and_the_apparent_size_and_the_caption_that_it_is_enlarged() {
    let (s, v) = scene_view(at(FIRST), 390.0, 700.0, 60.0, true);
    let dl = draw(&s, &v, 1.0);
    let b = moon_draw(&dl);
    let texts: Vec<&str> = dl
        .labels
        .iter()
        .filter(|l| l.id == b.id)
        .map(|l| l.text.as_str())
        .collect();
    let m = moon(&s.bodies);
    let want = format!(
        "{} {:.0}% \u{b7} {:.2}\u{b0}",
        m.name,
        (m.phase * 100.0).round(),
        m.size_deg
    );
    assert_eq!(texts, vec![want.as_str(), "drawn enlarged"], "{texts:?}");
    assert!(
        want.contains("50%") || want.contains("49%") || want.contains("51%"),
        "{want}"
    );
    assert!(m.size_deg > 0.48 && m.size_deg < 0.58, "{}", m.size_deg);
    // every line is on the screen, and under the disc
    for l in dl.labels.iter().filter(|l| l.id == b.id) {
        assert!(
            l.x >= 0.0 && l.y >= 0.0 && l.x + l.w <= 390.0 && l.y + l.h <= 700.0,
            "{l:?}"
        );
        assert!(l.y >= b.y + b.r, "under the disc: {l:?}");
    }
    // without the host's caption there is no caption; zoomed in to the true size there is none either
    let mut v2 = v.clone();
    v2.moon_caption.clear();
    let t2: Vec<String> = draw(&s, &v2, 1.0)
        .labels
        .iter()
        .filter(|l| l.id == b.id)
        .map(|l| l.text.clone())
        .collect();
    assert_eq!(t2.len(), 1);
    let (s3, v3) = scene_view(at(FIRST), 390.0, 700.0, 0.8, true);
    let t3: Vec<String> = draw(&s3, &v3, 1.0)
        .labels
        .iter()
        .filter(|l| l.id == BODY_ID_BASE + m.id)
        .map(|l| l.text.clone())
        .collect();
    assert_eq!(t3.len(), 1, "{t3:?}");
    // the layer off: the plain name label, as before
    let (s4, v4) = scene_view(at(FIRST), 390.0, 700.0, 60.0, false);
    let l4: Vec<String> = draw(&s4, &v4, 1.0)
        .labels
        .iter()
        .filter(|l| l.id == BODY_ID_BASE + m.id)
        .map(|l| l.text.clone())
        .collect();
    assert_eq!(l4, vec![m.name.clone()]);
    // a Moon near the bottom edge puts its lines over the disc, still on the screen
    let mut v5 = v.clone();
    v5.set_centre_eq(
        m.ra_deg.to_radians(),
        (m.dec_deg - 40.0).to_radians().max(-1.5),
    );
    let d5 = draw(&s, &v5, 1.0);
    for l in d5.labels.iter().filter(|l| l.id == b.id) {
        assert!(l.y >= 0.0 && l.y + l.h <= 700.0, "{l:?}");
    }
}

#[test]
fn a_tap_on_the_enlarged_disc_selects_the_moon_and_the_ring_follows_its_size() {
    let (s, mut v) = scene_view(at(FIRST), 390.0, 700.0, 60.0, true);
    let dl = draw(&s, &v, 1.0);
    let b = moon_draw(&dl).clone();
    // 80% of the radius from the centre is inside the disc, but far outside the 22 px a bare tap reaches
    let (tx, ty) = (b.x + b.r * 0.8, b.y);
    assert!(b.r * 0.8 > 22.0);
    let hit = hit_test(&s, &dl, tx, ty, 22.0).expect("a hit");
    assert!(hit.is_body && hit.id == b.id);
    // layer off: the same tap misses the (small) Moon
    let (s0, v0) = scene_view(at(FIRST), 390.0, 700.0, 60.0, false);
    let dl0 = draw(&s0, &v0, 1.0);
    let b0 = moon_draw(&dl0).clone();
    assert!(hit_test(&s0, &dl0, b0.x + b.r * 0.8, b0.y, 22.0).is_none_or(|h| h.id != b.id));
    // the ring follows the drawn radius
    v.selected = Some(b.id);
    let sel = draw(&s, &v, 1.0).selection.unwrap();
    assert!((sel[2] - (b.r + 6.0)).abs() < 1e-9, "{sel:?}");
}

#[test]
fn the_new_layer_is_in_the_catalogue_and_off_by_default() {
    let d = LAYER_DEFS.iter().find(|d| d.id == "moon_large").unwrap();
    assert!(!d.default && d.group == "sky" && !d.later);
    assert!(!Layers::default().moon_large);
    assert_eq!(
        Layers::from_json("{\"moon_large\":true}")
            .unwrap()
            .get("moon_large"),
        Some(true)
    );
}
