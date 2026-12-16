//! The landscape: the equirectangular mapping, the mesh in the view, the tap rule and the controls.
use proptest::prelude::*;
use skyview_core::landscape::*;
use skyview_core::*;
use std::f64::consts::PI;

fn pano() -> PanoInfo {
    PanoInfo {
        w: 2048,
        h: 512,
        vspan_deg: 90.0,
    }
}
fn params(north: f64, level: f64, tilt: f64, tilt_az: f64) -> LandscapeParams {
    LandscapeParams {
        north_offset_deg: north,
        level_deg: level,
        tilt_deg: tilt,
        tilt_az_deg: tilt_az,
        pano: Some(pano()),
        ..Default::default()
    }
}
fn site_scene(lat: f64, lst: f64) -> Scene {
    let mut s = Scene::synthetic_rich();
    s.lat = lat.to_radians();
    s.lst = lst.to_radians();
    s
}
fn look(scene: &Scene, az: f64, alt: f64, fov: f64) -> View {
    let mut v = View::new(400.0, 300.0);
    let (ra, dec) = altaz_to_eq(alt.to_radians(), az.to_radians(), scene.lat, scene.lst);
    v.ra0 = ra;
    v.dec0 = dec;
    v.set_fov_deg(fov);
    v.layers.landscape = true;
    v
}
fn exact(scene: &Scene, view: &View, az: f64, alt: f64) -> Option<(f64, f64)> {
    let (ra, dec) = altaz_to_eq(
        alt.clamp(-90.0, 90.0).to_radians(),
        az.to_radians(),
        scene.lat,
        scene.lst,
    );
    view.project(ra, dec)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]
    #[test]
    fn altaz_and_equatorial_are_inverses(az in 0.0f64..360.0, alt in -85.0f64..85.0, lat in -80.0f64..80.0, lst in 0.0f64..360.0) {
        let (ra, dec) = altaz_to_eq(alt.to_radians(), az.to_radians(), lat.to_radians(), lst.to_radians());
        let (a2, z2) = eq_to_altaz(ra, dec, lat.to_radians(), lst.to_radians());
        prop_assert!((a2.to_degrees() - alt).abs() < 1e-6, "alt {alt} -> {}", a2.to_degrees());
        let dz = ((z2.to_degrees() - az + 540.0).rem_euclid(360.0)) - 180.0;
        prop_assert!(dz.abs() < 1e-6, "az {az} -> {}", z2.to_degrees());
    }

    /// A panorama pixel's azimuth and altitude map back to the same pixel, for any north offset, level and tilt.
    #[test]
    fn a_panorama_pixel_round_trips(x in 0.0f64..2048.0, y in 0.0f64..512.0, north in -720.0f64..720.0, level in -30.0f64..30.0, tilt in 0.0f64..30.0, taz in 0.0f64..360.0) {
        let p = params(north, level, tilt, taz);
        let (az, alt) = pano_px_to_altaz(&p, &pano(), x, y);
        prop_assert!((0.0..360.0).contains(&az));
        let (x2, y2) = altaz_to_pano_px(&p, &pano(), az, alt);
        let dx = (x2 - x + 1024.0).rem_euclid(2048.0) - 1024.0;
        prop_assert!(dx.abs() < 1e-6 && (y2 - y).abs() < 1e-6, "({x},{y}) -> ({x2},{y2})");
    }

    /// At level 0 and no tilt the picture's horizon row is altitude 0 at every azimuth, whatever the north offset.
    #[test]
    fn the_picture_horizon_is_the_horizon_at_level_zero(x in 0.0f64..2048.0, north in 0.0f64..360.0) {
        let p = params(north, 0.0, 0.0, 0.0);
        let (_, alt) = pano_px_to_altaz(&p, &pano(), x, 256.0);
        prop_assert!(alt.abs() < 1e-9);
    }

    /// Every vertex the mesh emits is where the exact projection puts that sky direction, and the middle of every triangle is
    /// where the exact projection puts the interpolated picture coordinates (to a fraction of a pixel).
    #[test]
    fn the_mesh_agrees_with_the_exact_projection(
        lat in -70.0f64..70.0, lst in 0.0f64..360.0, az in 0.0f64..360.0, alt in -30.0f64..60.0, fov in 5.0f64..120.0,
        north in 0.0f64..360.0, level in -10.0f64..10.0, tilt in 0.0f64..10.0, taz in 0.0f64..360.0,
    ) {
        let scene = site_scene(lat, lst);
        let view = look(&scene, az, alt, fov);
        let p = params(north, level, tilt, taz);
        let d = build(&scene, &view, &Theme::default(), &p);
        prop_assume!(!d.is_empty());
        let pi = pano();
        let uv_to_screen = |u: f64, v: f64| {
            let az = north + 360.0 * (u - 0.5);
            let alt = pi.vspan_deg * (0.5 - v) + p.horizon_alt(az);
            exact(&scene, &view, az, alt)
        };
        let mut worst = 0.0f64;
        for t in d.verts.chunks(24) {
            let vtx = |k: usize| (t[k * 8] as f64, t[k * 8 + 1] as f64, t[k * 8 + 2] as f64, t[k * 8 + 3] as f64);
            let mut c = (0.0, 0.0, 0.0, 0.0);
            let mut side = 0.0f64;
            for k in 0..3 {
                let (x, y, u, v) = vtx(k);
                let e = uv_to_screen(u, v).unwrap();
                prop_assert!((e.0 - x).abs() < 0.05 && (e.1 - y).abs() < 0.05, "vertex at ({x},{y}) exact {e:?}");
                c = (c.0 + x / 3.0, c.1 + y / 3.0, c.2 + u / 3.0, c.3 + v / 3.0);
                let (x2, y2, _, _) = vtx((k + 1) % 3);
                side = side.max((x - x2).hypot(y - y2));
            }
            // the centroid is only meaningful when it lies in the view
            if (0.0..400.0).contains(&c.0) && (0.0..300.0).contains(&c.1) {
                let e = uv_to_screen(c.2, c.3).unwrap();
                let err = (e.0 - c.0).hypot(e.1 - c.1);
                prop_assert!(err < 0.6 + side * 0.01, "centroid error {err} px (triangle {side} px)");
                worst = worst.max(err);
            }
        }
        prop_assert!(worst < 3.0);
    }

    /// Nothing panics and the work is bounded for any view, site and control.
    #[test]
    fn any_view_builds_without_trouble(
        lat in -90.0f64..90.0, lst in 0.0f64..360.0, az in 0.0f64..360.0, alt in -90.0f64..90.0, fov in 0.05f64..180.0,
        level in -30.0f64..30.0, tilt in 0.0f64..30.0, pano_on in any::<bool>(),
    ) {
        let scene = site_scene(lat, lst);
        let view = look(&scene, az, alt, fov);
        let mut p = params(0.0, level, tilt, 0.0);
        if !pano_on { p.pano = None; }
        let d = build(&scene, &view, &Theme::default(), &p);
        prop_assert!(d.triangles() <= 2 * 60_000);
        prop_assert!(d.verts.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn the_landscape_horizon_sits_on_the_view_horizon() {
    let scene = site_scene(40.0, 100.0);
    let view = look(&scene, 180.0, 10.0, 60.0);
    let p = params(0.0, 0.0, 0.0, 0.0);
    let d = build(&scene, &view, &Theme::default(), &p);
    assert!(!d.is_empty());
    // a point 2 degrees under the horizon is ground, one 2 degrees above is not, at several azimuths
    for az in [150.0, 170.0, 180.0, 200.0, 215.0] {
        let below = exact(&scene, &view, az, -2.0).unwrap();
        let above = exact(&scene, &view, az, 2.0).unwrap();
        if (0.0..400.0).contains(&below.0) && (0.0..300.0).contains(&below.1) {
            assert!(
                d.on_ground(below.0, below.1),
                "az {az}: under the horizon is ground"
            );
        }
        if (0.0..400.0).contains(&above.0) && (0.0..300.0).contains(&above.1) {
            assert!(
                !d.on_ground(above.0, above.1),
                "az {az}: above the horizon is sky"
            );
        }
    }
    // with a level of +5 the ground rises with it
    let up = build(
        &scene,
        &view,
        &Theme::default(),
        &params(0.0, 5.0, 0.0, 0.0),
    );
    let p3 = exact(&scene, &view, 180.0, 3.0).unwrap();
    assert!(!d.on_ground(p3.0, p3.1) && up.on_ground(p3.0, p3.1));
}

#[test]
fn the_north_offset_turns_the_picture_around_the_sky() {
    let pi = pano();
    // the centre column faces the north offset
    for north in [0.0, 90.0, 217.0] {
        let p = params(north, 0.0, 0.0, 0.0);
        let (az, _) = pano_px_to_altaz(&p, &pi, 1024.0, 256.0);
        assert!((az - north).abs() < 1e-9);
        // a quarter of the way right is 90 degrees further east
        let (az2, _) = pano_px_to_altaz(&p, &pi, 1024.0 + 512.0, 256.0);
        assert!(((az2 - north + 360.0) % 360.0 - 90.0).abs() < 1e-9);
    }
}

#[test]
fn a_tap_on_the_ground_selects_nothing_and_a_tap_in_the_sky_still_does() {
    let mut scene = site_scene(40.0, 100.0);
    let mut view = look(&scene, 180.0, 5.0, 40.0);
    let p = LandscapeParams::default(); // procedural
                                        // a star put 5 degrees under the horizon and one 10 degrees over it
    let place = |s: &mut Scene, i: usize, alt: f64| {
        let (ra, dec) = altaz_to_eq(alt.to_radians(), PI, s.lat, s.lst);
        s.ra[i] = ra;
        s.dec[i] = dec;
        s.mag[i] = 1.0;
    };
    place(&mut scene, 0, -5.0);
    place(&mut scene, 1, 10.0);
    view.mag_limit = Some(12.0);
    view.layers.stars = true;
    view.landscape = p.clone();
    let on = build_draw_list(&scene, &view, &Theme::default(), &|_, _| 6.0);
    let off = {
        let mut v = view.clone();
        v.layers.landscape = false;
        build_draw_list(&scene, &v, &Theme::default(), &|_, _| 6.0)
    };
    let s0 = exact(&scene, &view, 180.0, -5.0).unwrap();
    let s1 = exact(&scene, &view, 180.0, 10.0).unwrap();
    assert!(
        hit_test(&scene, &off, s0.0, s0.1, 24.0).is_some(),
        "without the landscape the star under the horizon is hit"
    );
    assert!(
        hit_test(&scene, &on, s0.0, s0.1, 24.0).is_none(),
        "the ground takes the tap"
    );
    assert!(
        hit_test(&scene, &on, s1.0, s1.1, 24.0).is_some(),
        "the sky above still answers"
    );
}

#[test]
fn off_and_transparent_draw_nothing_and_the_json_names_what_was_drawn() {
    let scene = site_scene(40.0, 100.0);
    let mut view = look(&scene, 180.0, 5.0, 60.0);
    view.landscape = LandscapeParams::default();
    let dl = build_draw_list(&scene, &view, &Theme::default(), &|_, _| 6.0);
    let j: serde_json::Value = serde_json::from_str(&dl.to_json()).unwrap();
    assert_eq!(j["landscape"]["textured"], false);
    assert!(j["landscape"]["triangles"].as_u64().unwrap() > 10);
    view.landscape.opacity = 0.0;
    assert!(
        build_draw_list(&scene, &view, &Theme::default(), &|_, _| 6.0)
            .landscape
            .is_empty()
    );
    view.landscape.opacity = 1.0;
    view.layers.landscape = false;
    let dl = build_draw_list(&scene, &view, &Theme::default(), &|_, _| 6.0);
    assert!(dl.landscape.is_empty() && !dl.to_json().contains("landscape"));
}

#[test]
fn the_night_theme_draws_the_procedural_ground_in_red_only() {
    let scene = site_scene(40.0, 100.0);
    let view = look(&scene, 180.0, 0.0, 60.0);
    let night = Theme::builtin("night").unwrap();
    let d = build(&scene, &view, &night, &LandscapeParams::default());
    assert!(!d.is_empty());
    for v in d.verts.chunks(8) {
        assert!(
            v[5] == 0.0 && v[6] == 0.0,
            "green or blue in a night vertex: {v:?}"
        );
    }
    let day = build(
        &scene,
        &view,
        &Theme::default(),
        &LandscapeParams::default(),
    );
    assert!(day.verts.chunks(8).any(|v| v[5] > 0.0));
}

#[test]
fn the_controls_merge_clamp_and_reject_a_bad_panorama() {
    let mut p = LandscapeParams::default();
    p.merge_json(r#"{"north_offset_deg": 725, "level_deg": 99, "tilt_deg": -3, "opacity": 4, "brightness": 9, "junk": 1}"#).unwrap();
    assert_eq!(
        (
            p.north_offset_deg,
            p.level_deg,
            p.tilt_deg,
            p.opacity,
            p.brightness
        ),
        (5.0, 30.0, 0.0, 1.0, 2.0)
    );
    p.merge_json(r#"{"opacity": "x", "level_deg": null}"#)
        .unwrap();
    assert_eq!((p.opacity, p.level_deg), (1.0, 30.0));
    p.merge_json(r#"{"pano": {"w": 4096, "h": 1024, "vspan_deg": 90}}"#)
        .unwrap();
    assert_eq!(
        p.pano,
        Some(PanoInfo {
            w: 4096,
            h: 1024,
            vspan_deg: 90.0
        })
    );
    for bad in [
        r#"{"pano": {"w": 9000, "h": 1024, "vspan_deg": 90}}"#,
        r#"{"pano": {"w": 4096, "h": 5000, "vspan_deg": 90}}"#,
        r#"{"pano": {"w": 100, "h": 1024, "vspan_deg": 90}}"#,
        r#"{"pano": {"w": 4096, "h": 1024, "vspan_deg": 0}}"#,
        r#"{"pano": {"w": 4096, "h": 1024, "vspan_deg": 400}}"#,
        r#"{"pano": {"w": 4096, "h": 1024}}"#,
        r#"{"pano": {"w": -1, "h": 1024, "vspan_deg": 90}}"#,
        r#"[1]"#,
        "nope",
    ] {
        let before = p.clone();
        assert!(p.merge_json(bad).is_err(), "{bad}");
        assert_eq!(p, before, "a rejected panorama changes nothing: {bad}");
    }
    p.merge_json(r#"{"pano": null}"#).unwrap();
    assert!(p.pano.is_none());
    assert!(p.to_json().contains("\"pano\":null"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]
    /// No holes: every screen point that looks at the ground (more than 4 degrees below the landscape's horizon, so clear of
    /// the skyline) is covered by a triangle, for any site, direction and field of view, with the procedural ground and with a panorama.
    #[test]
    fn the_ground_has_no_holes(
        lat in -85.0f64..85.0, lst in 0.0f64..360.0, az in 0.0f64..360.0, alt in -90.0f64..90.0, fov in 2.0f64..150.0,
        pano_on in any::<bool>(), level in -10.0f64..10.0,
    ) {
        let scene = site_scene(lat, lst);
        let view = look(&scene, az, alt, fov);
        let mut p = params(0.0, level, 0.0, 0.0);
        if !pano_on { p.pano = None; p.level_deg = 0.0; }
        let d = build(&scene, &view, &Theme::default(), &p);
        for i in 0..=10 {
            for j in 0..=10 {
                let (x, y) = (view.w * i as f64 / 10.0, view.h * j as f64 / 10.0);
                let (ra, dec) = view.unproject(x, y);
                let (a, _) = eq_to_altaz(ra, dec, scene.lat, scene.lst);
                let a = a.to_degrees();
                // the panorama covers 45 degrees under its horizon (vspan 90)
                let low = if pano_on { p.level_deg - 40.0 } else { -90.0 };
                if a < level_floor(&p, pano_on) - 4.0 && a > low {
                    prop_assert!(d.on_ground(x, y), "a hole at ({x:.0},{y:.0}): altitude {a:.1}, view az {az:.0} alt {alt:.0} fov {fov:.0}");
                }
            }
        }
    }
}
fn level_floor(p: &LandscapeParams, pano: bool) -> f64 {
    if pano {
        p.level_deg
    } else {
        0.0
    }
}

#[test]
fn a_tight_zoom_on_the_ground_far_below_the_horizon_has_no_holes() {
    // found by the property test: a 2 degree view of the ground 49 degrees down was covered by quads too tall to keep
    let scene = site_scene(0.0, 0.0);
    let view = look(&scene, 0.0, -48.8, 2.0);
    let d = build(
        &scene,
        &view,
        &Theme::default(),
        &LandscapeParams::default(),
    );
    for (x, y) in [
        (0.0, 0.0),
        (399.0, 0.0),
        (0.0, 299.0),
        (399.0, 299.0),
        (200.0, 150.0),
    ] {
        assert!(d.on_ground(x, y), "a hole at ({x},{y})");
    }
}
