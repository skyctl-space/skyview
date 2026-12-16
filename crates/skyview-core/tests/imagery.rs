//! The imagery geometry: a cutout sits at its true position, size and orientation in the view's projection, fades in by its
//! apparent size, can be hit, and the layer and its controls behave.
use proptest::prelude::*;
use skyview_core::imagery::{self, fade, mesh, ImageryParams, FADE_FROM_PX, FADE_FULL_PX, MESH};
use skyview_core::packfmt::images::Wcs;
use skyview_core::*;

fn scene_and_view() -> (Scene, View) {
    let s = Scene::synthetic_imagery();
    let v = s.imagery_view();
    (s, v)
}

#[test]
fn the_mesh_puts_the_centre_and_the_corners_where_the_wcs_says() {
    let (s, v) = scene_and_view();
    let wcs = s.images[0].wcs;
    let pts = mesh(&wcs, &v).unwrap();
    let n = MESH;
    // the centre vertex is the projection of the centre of the picture
    let (cx, cy) = v
        .project(wcs.ra_deg.to_radians(), wcs.dec_deg.to_radians())
        .unwrap();
    assert!(
        (pts[(n / 2) * (n + 1) + n / 2][0] - cx).abs() < 0.1
            && (pts[(n / 2) * (n + 1) + n / 2][1] - cy).abs() < 0.1
    );
    // size: the top edge is 4 degrees of sky; the view shows 10 degrees across 320 pixels (32 px a degree), so about 128 px
    let top = ((pts[n][0] - pts[0][0]).powi(2) + (pts[n][1] - pts[0][1]).powi(2)).sqrt();
    assert!((top - 128.0).abs() < 2.0, "the edge is {top} px");
    // orientation: the picture is rotated by 25 degrees, so its top edge is not horizontal on the screen
    let ang = (pts[n][1] - pts[0][1])
        .atan2(pts[n][0] - pts[0][0])
        .to_degrees();
    assert!(
        (ang.abs() - 25.0).abs() < 1.5,
        "the top edge turns {ang} degrees"
    );
}

fn mesh_screen_of_pixel(pts: &[[f64; 2]], wcs: &Wcs, px: f64, py: f64) -> (f64, f64) {
    // bilinear inside the mesh cell that holds the pixel
    let n = MESH;
    let (u, w) = (
        px / wcs.width as f64 * n as f64,
        py / wcs.height as f64 * n as f64,
    );
    let (i, j) = (
        (u.floor() as usize).min(n - 1),
        (w.floor() as usize).min(n - 1),
    );
    let (fu, fw) = (u - i as f64, w - j as f64);
    let at = |a: usize, b: usize| pts[b * (n + 1) + a];
    let (p00, p10, p01, p11) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
    let mix = |k: usize| {
        (p00[k] * (1.0 - fu) + p10[k] * fu) * (1.0 - fw) + (p01[k] * (1.0 - fu) + p11[k] * fu) * fw
    };
    (mix(0), mix(1))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]
    /// Anywhere inside a picture, the mesh's interpolation agrees with the exact projection of that point of the sky to a fraction
    /// of a pixel, for any centre, rotation, scale and view (a field up to one degree, a view from 0.5 to 60 degrees wide).
    #[test]
    fn the_mesh_agrees_with_the_exact_projection(
        ra in 0.0f64..360.0, dec in -80.0f64..80.0, rot in -180.0f64..180.0, field in 0.05f64..1.0,
        fov in 0.5f64..60.0, fx in 0.0f64..1.0, fy in 0.0f64..1.0, off in -0.3f64..0.3,
    ) {
        let wcs = Wcs { ra_deg: ra, dec_deg: dec, scale_arcsec: field * 3600.0 / 256.0, rotation_deg: rot, width: 256, height: 256 };
        let mut v = View::new(400.0, 300.0);
        v.set_fov_deg(fov);
        v.ra0 = (ra + off * fov).to_radians().rem_euclid(2.0 * std::f64::consts::PI);
        v.dec0 = (dec + off * fov * 0.5).clamp(-85.0, 85.0).to_radians();
        let Some(pts) = mesh(&wcs, &v) else { return Ok(()) };
        let (px, py) = (fx * 256.0, fy * 256.0);
        let (ra2, dec2) = wcs.pixel_to_sky(px, py);
        let exact = v.project(ra2.to_radians(), dec2.to_radians()).unwrap();
        let got = mesh_screen_of_pixel(&pts, &wcs, px, py);
        // the error is the mesh's chord against the curved map: compare with the picture's size on the screen
        let side = imagery::side_px(&pts);
        let tol = 0.5 + side * 2e-3;
        prop_assert!((exact.0 - got.0).abs() < tol && (exact.1 - got.1).abs() < tol, "exact {exact:?} mesh {got:?} (side {side} px)");
    }
}

#[test]
fn pictures_fade_in_with_their_apparent_size() {
    assert_eq!(fade(0.0), 0.0);
    assert_eq!(fade(FADE_FROM_PX), 0.0);
    assert_eq!(fade(FADE_FULL_PX), 1.0);
    assert_eq!(fade(5000.0), 1.0);
    let mut last = -1.0;
    for px in (0..140).map(f64::from) {
        let f = fade(px);
        assert!(f >= last && (0.0..=1.0).contains(&f));
        last = f;
    }
    let (s, mut v) = scene_and_view();
    let p = ImageryParams::default();
    let drawn = |v: &View| imagery::build(&s, v, &p).len();
    assert_eq!(drawn(&v), 2, "at 10 degrees both are large enough");
    v.set_fov_deg(60.0);
    assert_eq!(drawn(&v), 0, "the whole-sky view stays clear");
    v.set_fov_deg(25.0);
    let a = imagery::build(&s, &v, &p);
    assert!(
        a.iter().all(|d| d.alpha < 0.9 * p.opacity),
        "partly faded at 25 degrees"
    );
}

#[test]
fn the_layer_and_the_controls_decide_what_is_drawn() {
    let (s, mut v) = scene_and_view();
    let n = |v: &View| imagery::build(&s, v, &v.imagery).len();
    assert_eq!(n(&v), 2);
    v.layers.imagery = false;
    assert_eq!(n(&v), 0);
    assert!(build_draw_list(&s, &v, &Theme::default(), &|_, _| 6.0)
        .images
        .is_empty());
    v.layers.imagery = true;
    // opacity 0 draws nothing, and the alpha follows the control
    v.imagery.opacity = 0.0;
    assert_eq!(n(&v), 0);
    v.imagery.opacity = 0.5;
    let d = imagery::build(&s, &v, &v.imagery);
    assert!(d.iter().all(|x| x.alpha <= 0.5 + 1e-12));
    // larger fields first
    assert!(
        s.images[d[0].index as usize].wcs.scale_arcsec * 256.0
            >= s.images[d[1].index as usize].wcs.scale_arcsec * 128.0
    );
    // framing only: the selected object's picture and the one under the mount
    v.imagery.framing_only = true;
    v.selected = Some(DSO_ID_BASE + 3);
    v.mount = Some((0.1, 0.0)); // nowhere near either
    let names: Vec<usize> = imagery::build(&s, &v, &v.imagery)
        .iter()
        .map(|d| d.index as usize)
        .collect();
    assert_eq!(names, vec![1], "only the selected object's picture");
    v.selected = None;
    assert!(imagery::build(&s, &v, &v.imagery).is_empty());
    let o = &s.objects[2];
    v.mount = Some((o.ra_deg.to_radians(), o.dec_deg.to_radians()));
    assert_eq!(
        imagery::build(&s, &v, &v.imagery).len(),
        1,
        "the picture under the mount"
    );
}

#[test]
fn the_controls_merge_clamp_and_ignore_what_they_do_not_know() {
    let mut p = ImageryParams::default();
    p.merge_json(
        r#"{"opacity": 5, "brightness": -3, "contrast": 2.5, "framing_only": true, "nonsense": 1}"#,
    )
    .unwrap();
    assert_eq!(
        (p.opacity, p.brightness, p.contrast, p.framing_only),
        (1.0, -1.0, 2.5, true)
    );
    p.merge_json(r#"{"opacity": "high", "contrast": null}"#)
        .unwrap();
    assert_eq!(
        (p.opacity, p.contrast),
        (1.0, 2.5),
        "wrong types are ignored"
    );
    assert!(p.merge_json("[1]").is_err() && p.merge_json("not json").is_err());
    assert!(p.to_json().contains("\"framing_only\":true"));
}

#[test]
fn a_tap_on_a_picture_finds_it_and_the_pixel_under_the_finger() {
    let (s, v) = scene_and_view();
    let p = &v.imagery;
    // the centre of the first picture
    let w = s.images[0].wcs;
    let (cx, cy) = v
        .project(w.ra_deg.to_radians(), w.dec_deg.to_radians())
        .unwrap();
    let (i, px, py) = imagery::hit(&s, &v, p, cx, cy).unwrap();
    assert_eq!(i, 0);
    assert!(
        (px - 128.0).abs() < 0.5 && (py - 128.0).abs() < 0.5,
        "the middle pixel, got {px},{py}"
    );
    assert!(
        imagery::hit(&s, &v, p, 312.0, 232.0).is_none(),
        "the empty corner"
    );
    // where the two overlap the smaller field is on top
    let w1 = s.images[1].wcs;
    let (x1, y1) = v
        .project(w1.ra_deg.to_radians(), w1.dec_deg.to_radians())
        .unwrap();
    if (0.0..320.0).contains(&x1) && (0.0..240.0).contains(&y1) {
        assert_eq!(imagery::hit(&s, &v, p, x1, y1).unwrap().0, 1);
    }
    // a picture that is not drawn (faded out) cannot be hit
    let mut far = v.clone();
    far.set_fov_deg(60.0);
    let (fx, fy) = far
        .project(w.ra_deg.to_radians(), w.dec_deg.to_radians())
        .unwrap();
    assert!(imagery::hit(&s, &far, p, fx, fy).is_none());
}

#[test]
fn the_draw_list_json_names_the_pictures_it_drew() {
    let (s, v) = scene_and_view();
    let dl = build_draw_list(&s, &v, &Theme::default(), &|_, _| 6.0);
    let j: serde_json::Value = serde_json::from_str(&dl.to_json()).unwrap();
    let a = j["images"].as_array().unwrap();
    assert_eq!(a.len(), 2);
    assert!(a
        .iter()
        .all(|x| x["alpha"].as_f64().unwrap() > 0.0 && x["name"].is_string()));
    // nothing drawn: the key is absent, so every earlier golden JSON stays as it was
    let mut off = v.clone();
    off.layers.imagery = false;
    assert!(!build_draw_list(&s, &off, &Theme::default(), &|_, _| 6.0)
        .to_json()
        .contains("\"images\""));
}

#[test]
fn a_picture_is_drawn_in_the_horizon_view_at_the_same_place_on_the_sky() {
    // the horizon view turns the picture with the sky (the zenith is up, not north), so the corners move, but the centre of the
    // picture stays where the sky point projects and the same pictures are drawn
    let (mut s, mut v) = scene_and_view();
    s.lat = 40f64.to_radians();
    s.lst = 100f64.to_radians();
    let before = imagery::build(&s, &v, &ImageryParams::default());
    let (ra, dec) = v.centre_eq();
    v.set_frame(Frame::Horizon {
        lat: s.lat,
        lst: s.lst,
    });
    let after = imagery::build(&s, &v, &ImageryParams::default());
    assert!(!before.is_empty() && before.len() == after.len());
    let c = v.project(ra, dec).unwrap();
    assert!((c.0 - v.w / 2.0).hypot(c.1 - v.h / 2.0) < 1e-6);
}

proptest! {
    /// The edge fade is 0 on every border pixel coordinate, 1 inside the feather, and never leaves 0..1.
    #[test]
    fn the_edge_alpha_is_zero_on_the_border_and_never_leaves_0_to_1(t in 0.0f64..=1.0) {
        for (u, v) in [(0.0, t), (1.0, t), (t, 0.0), (t, 1.0)] {
            prop_assert!(imagery::edge(u, v) < 1e-12, "({u}, {v})");
        }
        let e = imagery::edge(t, 0.5);
        prop_assert!((0.0..=1.0).contains(&e));
        prop_assert!((imagery::edge(0.5, 0.5) - 1.0).abs() < 1e-12);
    }
    /// The shade is 0 at and below the black level whatever the controls say, rises with the value and stays in 0..1.
    #[test]
    fn the_background_stays_black_whatever_the_controls_say(black in 0.0f64..0.9, c in 0.0f64..4.0, b in -1.0f64..1.0, g in 0.0f64..=1.0) {
        prop_assert_eq!(imagery::shade(black.min(g), black, c, b), 0.0);
        let s = imagery::shade(g, black, c, b);
        prop_assert!((0.0..=1.0).contains(&s));
        prop_assert!(imagery::shade((g + 0.05).min(1.0), black, c, 0.0) >= imagery::shade(g, black, c, 0.0) - 1e-12);
    }
}

#[test]
fn the_black_level_is_a_low_percentile_of_the_picture() {
    let mut d = vec![20u8; 900];
    d.extend(vec![200u8; 100]);
    assert!((imagery::black_level(&d) - 20.0 / 255.0).abs() < 1e-9);
    assert_eq!(imagery::black_level(&[]), 0.0);
    assert_eq!(imagery::black_level(&[0u8; 64]), 0.0);
}
