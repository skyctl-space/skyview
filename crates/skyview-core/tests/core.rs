use skyview_core::gesture::{GEvent, Gestures};
use skyview_core::pack::Rng;
use skyview_core::*;

fn scene() -> Scene {
    Scene::synthetic()
}
fn tw(s: &str, px: f64) -> f64 {
    0.6 * px * s.chars().count() as f64
}

#[test]
fn scene_is_deterministic_and_has_a_realistic_magnitude_distribution() {
    let (a, b) = (scene(), scene());
    assert_eq!(a.ra, b.ra);
    assert_eq!(a.len(), 20_000);
    assert!(
        a.mag.windows(2).all(|w| w[0] <= w[1]),
        "sorted brightest first"
    );
    let n = |m: f64| a.mag.iter().filter(|&&x| x < m).count() as f64;
    let ratio = (n(7.0) - n(6.0)) / (n(6.0) - n(5.0));
    assert!((2.4..4.2).contains(&ratio), "ratio {ratio}");
    assert_eq!(a.segs.len(), 100);
    assert_eq!(a.label_stars.len(), 60);
}

#[test]
fn projection_round_trips() {
    let mut v = View::new(390.0, 700.0);
    let mut rng = Rng::new(7);
    for _ in 0..2000 {
        v.ra0 = rng.f64() * std::f64::consts::TAU;
        v.dec0 = (rng.f64() - 0.5) * 3.0;
        v.set_fov_deg(1.0 + rng.f64() * 150.0);
        let (sx, sy) = (rng.f64() * v.w, rng.f64() * v.h);
        let (ra, dec) = v.unproject(sx, sy);
        let (px, py) = v.project(ra, dec).expect("on screen");
        assert!((px - sx).abs() < 1e-6 && (py - sy).abs() < 1e-6);
    }
}

#[test]
fn east_is_left_and_north_is_up() {
    let v = View::new(400.0, 300.0);
    let c = v.project(v.ra0, v.dec0).unwrap();
    assert!((c.0 - 200.0).abs() < 1e-9 && (c.1 - 150.0).abs() < 1e-9);
    assert!(v.project(v.ra0 + 0.1, v.dec0).unwrap().0 < 200.0);
    assert!(v.project(v.ra0, v.dec0 + 0.1).unwrap().1 < 150.0);
}

#[test]
fn drag_keeps_the_sky_under_the_finger_and_zoom_keeps_the_pinch_point() {
    let mut v = View::new(390.0, 700.0);
    let before = v.unproject(100.0, 200.0);
    v.drag_to(before, 137.0, 178.0);
    let a = v.project(before.0, before.1).unwrap();
    assert!((a.0 - 137.0).abs() < 1e-3 && (a.1 - 178.0).abs() < 1e-3);
    // the naive centre pan is only approximate away from the centre: this is why drag_to exists
    let mut w = View::new(390.0, 700.0);
    w.pan_px(37.0, -22.0);
    assert!((w.project(before.0, before.1).unwrap().0 - 137.0).abs() > 0.5);
    let p = v.unproject(300.0, 500.0);
    v.zoom_at(4.0, 300.0, 500.0);
    let q = v.project(p.0, p.1).unwrap();
    assert!((q.0 - 300.0).abs() < 0.01 && (q.1 - 500.0).abs() < 0.01);
}

#[test]
fn hit_test_returns_the_right_star_and_its_coordinates() {
    let (s, mut v) = (scene(), View::new(390.0, 700.0));
    v.mag_limit = Some(99.0);
    v.set_fov_deg(20.0);
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert!(dl.stars.len() > 50);
    for st in dl.stars.iter().step_by(7).take(40) {
        let h = hit_test(&s, &dl, st.x + 0.3, st.y - 0.2, 12.0).expect("hit");
        assert!(h.dist_px <= (0.3f64).hypot(0.2) + 1e-9);
        let i = s.index_of(h.id).unwrap();
        assert_eq!((h.ra, h.dec), (s.ra[i], s.dec[i]));
    }
    assert!(hit_test(&s, &dl, -500.0, -500.0, 12.0).is_none());
}

#[test]
fn labels_never_overlap_and_stay_on_screen_at_any_font_size() {
    let s = scene();
    for px in [9.0, 14.0] {
        let th = Theme {
            font_px: px,
            ..Theme::default()
        };
        for fov in [5.0, 20.0, 60.0, 120.0] {
            let mut v = View::new(390.0, 700.0);
            v.set_fov_deg(fov);
            for k in 0..12 {
                v.ra0 = k as f64 * 0.5;
                v.dec0 = (k as f64 - 6.0) * 0.2;
                let dl = build_draw_list(&s, &v, &th, &tw);
                for (i, a) in dl.labels.iter().enumerate() {
                    assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= v.w && a.y + a.h <= v.h);
                    for b in &dl.labels[i + 1..] {
                        assert!(
                            !(a.x < b.x + b.w
                                && b.x < a.x + a.w
                                && a.y < b.y + b.h
                                && b.y < a.y + a.h),
                            "{a:?} overlaps {b:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn fov_rectangle_has_the_right_size_at_any_rotation() {
    let mut v = View::new(390.0, 700.0);
    for (rot, dec) in [(0.0, 0.3), (33.0, 0.3), (90.0, -1.2), (200.0, 1.3)] {
        v.fov_rot_deg = rot;
        let c = v.fov_corners_sky((1.0, dec));
        let sep = |a: usize, b: usize| ang_sep(c[a].0, c[a].1, c[b].0, c[b].1).to_degrees();
        assert!(
            (sep(0, 1) - 1.0).abs() < 1e-3
                && (sep(1, 2) - 0.6).abs() < 1e-3
                && (sep(0, 2) - sep(1, 3)).abs() < 1e-3
        );
    }
}

#[test]
fn bodies_are_drawn_labelled_selected_and_hit_before_stars() {
    let mut s = scene();
    s.bodies = serde_json::from_str(r#"[{"id":1,"name":"Moon","kind":"moon","ra_deg":57.3,"dec_deg":17.2,"size_deg":0.52,"phase":0.4},{"id":2,"name":"Jupiter","kind":"planet","ra_deg":58.0,"dec_deg":17.4,"size_deg":0.0137}]"#).unwrap();
    let mut v = View::new(390.0, 700.0);
    v.set_fov_deg(6.0);
    v.ra0 = 57.5f64.to_radians();
    v.dec0 = 17.3f64.to_radians();
    v.selected = Some(BODY_ID_BASE + 1);
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert_eq!(dl.bodies.len(), 2);
    assert!(
        dl.bodies[0].r > 15.0,
        "the Moon is big at 6 degrees: {}",
        dl.bodies[0].r
    );
    assert!(
        dl.labels.iter().any(|l| l.text == "Moon") && dl.labels.iter().any(|l| l.text == "Jupiter")
    );
    assert!(dl.selection.is_some());
    let m = &dl.bodies[0];
    let h = hit_test(&s, &dl, m.x + 3.0, m.y, 10.0).unwrap();
    assert!(h.is_body && h.id == BODY_ID_BASE + 1);
}

#[test]
fn layers_switch_off() {
    let s = scene();
    let mut v = View::new(390.0, 700.0);
    v.layers = Layers {
        stars: false,
        constellation_lines: false,
        star_labels: false,
        deep_sky_labels: false,
        constellation_names: false,
        horizon: false,
        fov: false,
        mount_crosshair: false,
        ..Layers::default()
    };
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert!(
        dl.stars.is_empty()
            && dl.lines.is_empty()
            && dl.labels.is_empty()
            && dl.horizon.is_empty()
            && dl.fov.is_empty()
            && dl.crosshair.is_none()
    );
    v.layers.grid_equatorial = true;
    assert!(!build_draw_list(&s, &v, &Theme::default(), &tw)
        .grid
        .is_empty());
}

#[test]
fn theme_json_extends_a_builtin_accepts_hex_and_changes_nothing_else() {
    let t = Theme::from_json(r##"{"extends":"night","fov":"#ff0000","density":1.4}"##).unwrap();
    assert_eq!(t.fov, [255, 0, 0]);
    assert_eq!(t.density, 1.4);
    assert_eq!(t.background, Theme::night().background);
    assert!(Theme::from_json("{\"fov\": 12}").is_err());
    // changing the theme does not move a single object: the layout is theme independent except for density and font size
    let (s, v) = (scene(), View::new(390.0, 700.0));
    let a = build_draw_list(&s, &v, &Theme::default(), &tw);
    let b = build_draw_list(&s, &v, &Theme::night(), &tw);
    assert_eq!(
        a.stars,
        b.stars
            .iter()
            .map(|x| StarDraw {
                class: x.class,
                ..x.clone()
            })
            .collect::<Vec<_>>()
    );
    assert_eq!(a.labels, b.labels);
}

#[test]
fn the_night_theme_is_red_only() {
    for c in Theme::night().all_colours() {
        assert!(c[1] == 0 && c[2] == 0, "{c:?}");
    }
    for name in ["default", "high-contrast", "light"] {
        assert!(
            Theme::builtin(name)
                .unwrap()
                .all_colours()
                .iter()
                .any(|c| c[1] != 0),
            "{name} should not be red only"
        );
    }
}

#[test]
fn a_binary_pack_round_trips_into_the_same_scene() {
    let p = SyntheticPack {
        n_stars: 500,
        n_segments: 10,
        n_named: 5,
        ..Default::default()
    };
    let bytes = BinPack::write(&p.stars(), &p.segments());
    let q = BinPack::parse(&bytes).unwrap();
    let (a, b) = (Scene::from_pack(&p), Scene::from_pack(&q));
    assert_eq!(a.ids, b.ids);
    assert!(a.ra.iter().zip(&b.ra).all(|(x, y)| (x - y).abs() < 1e-5));
    assert_eq!(a.segs, b.segs);
    assert!(BinPack::parse(b"nope").is_err() && BinPack::parse(&bytes[..bytes.len() - 3]).is_err());
}

#[test]
fn gestures_tap_long_press_drag_and_pinch() {
    let mut v = View::new(390.0, 700.0);
    let mut g = Gestures::default();
    // tap: down and up in place, quickly
    g.pointer_down(&v, 1, 100.0, 200.0, 0.0);
    assert_eq!(
        g.pointer_up(&v, 1, 120.0),
        vec![GEvent::Tap { x: 100.0, y: 200.0 }]
    );
    // long press: held still, the host's clock ticks; no tap afterwards
    g.pointer_down(&v, 1, 100.0, 200.0, 1000.0);
    assert!(g.tick(1400.0).is_empty());
    assert_eq!(
        g.tick(1500.0),
        vec![GEvent::LongPress { x: 100.0, y: 200.0 }]
    );
    assert!(g.tick(1600.0).is_empty(), "fires once");
    assert!(g.pointer_up(&v, 1, 1700.0).is_empty());
    // drag past the slop: no tap, the sky stays under the finger
    let anchor = v.unproject(100.0, 200.0);
    g.pointer_down(&v, 1, 100.0, 200.0, 2000.0);
    for i in 1..=10 {
        g.pointer_move(&mut v, 1, 100.0 + 5.0 * i as f64, 200.0 + 3.0 * i as f64);
    }
    let p = v.project(anchor.0, anchor.1).unwrap();
    assert!((p.0 - 150.0).abs() < 1e-3 && (p.1 - 230.0).abs() < 1e-3);
    assert!(g.pointer_up(&v, 1, 2100.0).is_empty());
    // pinch: spread 80 px to 240 px: three times closer, around the midpoint
    let f0 = v.fov_deg();
    let mid = v.unproject(200.0, 400.0);
    g.pointer_down(&v, 1, 160.0, 400.0, 3000.0);
    g.pointer_down(&v, 2, 240.0, 400.0, 3001.0);
    for i in 1..=10 {
        let d = 8.0 * i as f64;
        g.pointer_move(&mut v, 1, 160.0 - d, 400.0);
        g.pointer_move(&mut v, 2, 240.0 + d, 400.0);
    }
    assert!(
        (f0 / v.fov_deg() - 3.0).abs() < 0.05,
        "zoom {}",
        f0 / v.fov_deg()
    );
    let q = v.project(mid.0, mid.1).unwrap();
    assert!(
        (q.0 - 200.0).abs() < 0.5 && (q.1 - 400.0).abs() < 0.5,
        "the pinch midpoint stayed: {q:?}"
    );
    assert!(
        g.pointer_up(&v, 2, 3100.0).is_empty() && g.pointer_up(&v, 1, 3101.0).is_empty(),
        "a pinch is not a tap"
    );
}

#[test]
fn the_draw_list_json_is_stable_and_conforms_to_the_golden() {
    let mut v = View::new(320.0, 240.0);
    v.set_fov_deg(70.0);
    // the goldens predate the four layers that are on by default since 2026-12-18 (planet_moons, cardinals, meridian, ecliptic): pin them off
    v.layers.planet_moons = false;
    v.layers.cardinals = false;
    v.layers.meridian = false;
    v.layers.ecliptic = false;
    let json = build_draw_list(&scene(), &v, &Theme::default(), &tw).to_json();
    assert_eq!(
        json,
        build_draw_list(&scene(), &v, &Theme::default(), &tw).to_json()
    );
    let path = format!(
        "{}/tests/golden/drawlist_day_wide.json",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::create_dir_all(format!("{}/tests/golden", env!("CARGO_MANIFEST_DIR"))).unwrap();
        std::fs::write(&path, &json).unwrap();
    }
    assert_eq!(
        json,
        std::fs::read_to_string(&path).expect("run with UPDATE_GOLDEN=1")
    );
}

/// The same scene seen as the element sees it (ADR 0020): a level horizon view at the scene's site, looking at the same point. The
/// browser test `the browser draws the same stars as the native core` compares the wasm build against this file.
#[test]
fn the_horizon_draw_list_json_conforms_to_its_golden() {
    let s = scene();
    let mut v = View::new(320.0, 240.0);
    v.set_frame(Frame::Horizon {
        lat: s.lat,
        lst: s.lst,
    });
    v.set_fov_deg(70.0);
    // the goldens predate the four layers that are on by default since 2026-12-18 (planet_moons, cardinals, meridian, ecliptic): pin them off
    v.layers.planet_moons = false;
    v.layers.cardinals = false;
    v.layers.meridian = false;
    v.layers.ecliptic = false;
    let json = build_draw_list(&s, &v, &Theme::default(), &tw).to_json();
    let path = format!(
        "{}/tests/golden/drawlist_horizon_wide.json",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &json).unwrap();
    }
    assert_eq!(
        json,
        std::fs::read_to_string(&path).expect("run with UPDATE_GOLDEN=1")
    );
}

// ---- the Moon's phase: the lit polygon and the bright limb's screen direction ----

fn polygon_area(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1])
        .sum::<f64>()
        .abs()
        / 2.0
}

fn centroid_x(p: &[[f64; 2]]) -> f64 {
    p.iter().map(|q| q[0]).sum::<f64>() / p.len() as f64
}

#[test]
fn the_lit_polygon_has_the_lit_area_and_sits_on_the_limb_side() {
    let r = 100.0;
    for &phase in &[0.1, 0.25, 0.5, 0.75, 0.9] {
        // the bright limb on the right of the screen (angle 0)
        let p = phase_lit_polygon(0.0, 0.0, r, phase, 0.0);
        let want = phase * std::f64::consts::PI * r * r;
        assert!(
            (polygon_area(&p) - want).abs() / want < 0.01,
            "phase {phase}"
        );
        assert!(centroid_x(&p) > 0.0, "lit on the right, phase {phase}");
        // turned by 180 degrees (limb on the left) it is lit on the left; by 90 degrees (down the screen) it is lit below
        let l = phase_lit_polygon(0.0, 0.0, r, phase, std::f64::consts::PI);
        assert!(centroid_x(&l) < 0.0, "lit on the left, phase {phase}");
        let d = phase_lit_polygon(0.0, 0.0, r, phase, std::f64::consts::FRAC_PI_2);
        assert!(
            d.iter().map(|q| q[1]).sum::<f64>() > 0.0,
            "lit below, phase {phase}"
        );
    }
    // a quarter is a half disc: the terminator is a straight line through the centre
    let q = phase_lit_polygon(0.0, 0.0, r, 0.5, 0.0);
    assert!(
        q.iter().all(|p| p[0] > -1e-9),
        "first quarter: nothing past the centre line"
    );
    // a crescent stays inside the half disc on its side; a gibbous Moon reaches past the centre line
    let c = phase_lit_polygon(0.0, 0.0, r, 0.2, 0.0);
    assert!(c.iter().all(|p| p[0] > -1e-9));
    let g = phase_lit_polygon(0.0, 0.0, r, 0.8, 0.0);
    assert!(g.iter().any(|p| p[0] < -10.0));
    // whole or dark: nothing to draw
    assert!(phase_lit_polygon(0.0, 0.0, r, 1.0, 0.0).is_empty());
    assert!(phase_lit_polygon(0.0, 0.0, r, 0.0, 0.0).is_empty());
}

fn moon(ra_deg: f64, dec_deg: f64, phase: f64, limb: Option<f64>) -> Scene {
    let mut s = Scene::synthetic();
    s.bodies = vec![Body {
        id: 1,
        name: "Moon".into(),
        kind: "moon".into(),
        ra_deg,
        dec_deg,
        size_deg: 0.52,
        phase,
        limb_deg: limb,
        image: None,
    }];
    s
}

fn limb_px(v: &View, s: &Scene) -> Option<f64> {
    let dl = build_draw_list(s, v, &Theme::default(), &|t, px| tw(t, px));
    assert_eq!(dl.bodies.len(), 1);
    dl.bodies[0].limb_px
}

#[test]
fn the_bright_limb_follows_the_view() {
    use std::f64::consts::{FRAC_PI_2, PI};
    let mut v = View::new(400.0, 400.0);
    v.set_fov_deg(10.0);
    v.set_centre_eq(80f64.to_radians(), 10f64.to_radians());
    let at = |limb: f64| limb_px(&v, &moon(80.0, 10.0, 0.3, Some(limb))).unwrap();
    // north is up the screen, east to the left, so west (position angle 270) is to the right
    assert!((at(0.0) + FRAC_PI_2).abs() < 0.02, "north up");
    assert!(at(270.0).abs() < 0.02, "west right");
    assert!((at(90.0).abs() - PI).abs() < 0.02, "east left");
    assert!((at(180.0) - FRAC_PI_2).abs() < 0.02, "south down");
    // no limb from the host: nothing to orient
    assert!(limb_px(&v, &moon(80.0, 10.0, 0.3, None)).is_none());
}

#[test]
fn the_bright_limb_stays_right_in_a_horizon_view() {
    use std::f64::consts::FRAC_PI_2;
    let (lat, lst) = (45f64.to_radians(), 1.0f64);
    let mut v = View::new(400.0, 400.0);
    v.set_frame(Frame::Horizon { lat, lst });
    v.set_fov_deg(10.0);
    // the Moon on the meridian, south of the zenith: looking south, west is on the right and the zenith is up
    let (alt, az) = (30f64.to_radians(), std::f64::consts::PI);
    v.set_centre_altaz(alt, az, lat, lst);
    let (ra, dec) = altaz_to_eq(alt, az, lat, lst);
    let s = moon(ra.to_degrees(), dec.to_degrees(), 0.3, Some(270.0));
    assert!(
        limb_px(&v, &s).unwrap().abs() < 0.02,
        "west is to the right"
    );
    let s = moon(ra.to_degrees(), dec.to_degrees(), 0.3, Some(0.0));
    assert!(
        (limb_px(&v, &s).unwrap() + FRAC_PI_2).abs() < 0.02,
        "north (up toward the zenith) is up"
    );
    // the same Moon in the east, looking east: the celestial north pole is to the left of "up", so the limb
    // that faced west (the lit side of a waxing Moon, away from the setting Sun) turns with the sky
    let az_e = FRAC_PI_2;
    v.set_centre_altaz(alt, az_e, lat, lst);
    let (ra, dec) = altaz_to_eq(alt, az_e, lat, lst);
    let a = limb_px(
        &v,
        &moon(ra.to_degrees(), dec.to_degrees(), 0.3, Some(270.0)),
    )
    .unwrap();
    let b = limb_px(&v, &moon(ra.to_degrees(), dec.to_degrees(), 0.3, Some(0.0))).unwrap();
    // the two directions stay a quarter turn apart (north then west is a right angle on screen) and differ from the south case
    let d = (a - b).rem_euclid(2.0 * std::f64::consts::PI);
    assert!(
        (d - FRAC_PI_2).abs() < 0.05 || (d - 3.0 * FRAC_PI_2).abs() < 0.05,
        "d {d}"
    );
    assert!(
        (b + FRAC_PI_2).abs() > 0.1,
        "north is no longer straight up in the east: the sky is turned"
    );
}

#[test]
fn search_finds_the_sun_the_moon_and_the_planets_by_name_and_alias_and_info_answers() {
    let mut s = Scene::synthetic();
    s.bodies = serde_json::from_str(r#"[{"id":1,"name":"Sun","kind":"sun","ra_deg":257.0,"dec_deg":-23.4,"size_deg":0.53},{"id":2,"name":"Moon","kind":"moon","ra_deg":57.3,"dec_deg":17.2,"size_deg":0.52,"phase":0.4},{"id":6,"name":"Jupiter","kind":"planet","ra_deg":58.0,"dec_deg":17.4,"size_deg":0.0137}]"#).unwrap();
    for (q, label, kind_id) in [
        ("Moon", "Moon", 2),
        ("moon", "Moon", 2),
        ("Luna", "Moon", 2),
        ("Jupiter", "Jupiter", 6),
        ("jup", "Jupiter", 6),
        ("Sun", "Sun", 1),
        ("Sol", "Sun", 1),
    ] {
        let h = s.search(q, 5);
        let h = h.first().unwrap_or_else(|| panic!("{q}: nothing found"));
        assert_eq!(
            (h.kind, h.label.as_str(), h.id),
            ("body", label, BODY_ID_BASE + kind_id),
            "{q}"
        );
    }
    // the position is the body's own (so it follows the time the component fed it)
    let m = &s.search("Moon", 1)[0];
    assert_eq!((m.ra_deg, m.dec_deg), (57.3, 17.2));
    s.bodies[1].ra_deg = 80.0;
    assert_eq!(s.search("Moon", 1)[0].ra_deg, 80.0);
    // a planet the host did not feed is not found; no bodies, no hits
    assert!(s.search("Neptune", 5).iter().all(|h| h.kind != "body"));
    let info = s.info(BODY_ID_BASE + 2).unwrap();
    assert_eq!(info["kind"], "body");
    assert_eq!(info["host_id"], "body:Moon");
    assert_eq!(info["names"][0], "Moon");
    assert!((info["major_arcmin"].as_f64().unwrap() - 31.2).abs() < 1e-9);
    assert_eq!(s.resolve_host_id("body:Moon"), Some(BODY_ID_BASE + 2));
}

#[test]
fn bodies_get_their_picture_size_north_and_rings() {
    let mut s = moon(10.0, 5.0, 0.5, None);
    let saturn = |name: &str, image: Option<&str>| Body {
        id: 2,
        name: name.into(),
        kind: "planet".into(),
        ra_deg: 12.0,
        dec_deg: 5.0,
        size_deg: 0.005,
        phase: 1.0,
        limb_deg: None,
        image: image.map(Into::into),
    };
    s.bodies.push(saturn("Saturno", Some("saturn")));
    s.bodies.push(saturn("Jupiter", None));
    s.bodies.push(saturn("Saturno", None));
    let mut v = View::new(390.0, 700.0);
    v.set_centre_eq(11f64.to_radians(), 5f64.to_radians());
    v.set_fov_deg(10.0);
    let dl = build_draw_list(&s, &v, &Theme::default(), &|t, px| tw(t, px));
    let pictures: Vec<_> = dl.bodies.iter().map(|b| b.image).collect();
    assert_eq!(pictures, [Some(0), Some(5), Some(4), None]);
    // the Moon at its true size, the tiny planets at the least that shows a picture
    assert!((dl.bodies[0].r - 0.26f64.to_radians() * v.scale).abs() < 0.5);
    assert_eq!(dl.bodies[1].r, 7.0);
    // north is up in the chart view, give or take the tilt of the axis
    assert!((dl.bodies[2].north_px.to_degrees() + 90.0).abs() < 30.0);
    // near 0h the Earth is south of Saturn's ring plane; only Saturn has rings
    assert!(dl.bodies[1].ring.unwrap() < 0.0);
    assert!(dl.bodies[2].ring.is_none());
}

#[test]
fn the_frame_can_sit_apart_from_the_mount_and_follows_it_otherwise() {
    let s = Scene::synthetic_rich();
    let mut v = s.fixture_view();
    v.layers.fov = true;
    v.layers.mount_crosshair = true;
    let at_mount = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert!(!at_mount.fov.is_empty() && at_mount.crosshair.is_some());
    let (m, ch) = (v.mount.unwrap(), at_mount.crosshair.unwrap());
    v.frame_at = Some((m.0 + 0.02, m.1 + 0.02));
    let apart = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert_eq!(
        apart.crosshair,
        Some(ch),
        "the crosshair stays on the mount"
    );
    assert_ne!(
        apart.fov, at_mount.fov,
        "the rectangle moved with the frame"
    );
    v.frame_at = None;
    assert_eq!(
        build_draw_list(&s, &v, &Theme::default(), &tw).fov,
        at_mount.fov,
        "following the mount again"
    );
    v.layers.fov = false;
    assert!(build_draw_list(&s, &v, &Theme::default(), &tw)
        .fov
        .is_empty());
}
