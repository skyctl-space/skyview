//! Golden images from the CPU raster, one per theme and view. Byte-identical on two runs in one process, on two runs of
//! the toolchain, and (see tests/e2e) between this native build and the same code compiled to WASM.
use skyview_core::*;
use skyview_render::cpu::{fnv1a, to_png, CpuRenderer, Image};

fn dl(view: &View, theme: &Theme, scene: &Scene, r: &CpuRenderer) -> DrawList {
    // the goldens predate the four layers that are on by default since 2026-12-18: pin them off
    let mut view = view.clone();
    view.layers.planet_moons = false;
    view.layers.cardinals = false;
    view.layers.meridian = false;
    view.layers.ecliptic = false;
    let view = &view;
    build_draw_list(scene, view, theme, &|s, px| r.text_width(s, px))
}

fn check(name: &str, img: &Image) {
    let png = to_png(img);
    let dir = format!("{}/tests/golden", env!("CARGO_MANIFEST_DIR"));
    let path = format!("{dir}/{name}.png");
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, &png).unwrap();
    }
    let want = std::fs::read(&path)
        .unwrap_or_else(|_| panic!("no golden {path}: run with UPDATE_GOLDEN=1"));
    assert!(
        png == want,
        "{name}: differs from the golden (fnv {:016x}, golden {:016x})",
        fnv1a(&png),
        fnv1a(&want)
    );
}

fn day() -> View {
    let mut v = View::new(320.0, 240.0);
    v.set_fov_deg(70.0);
    v
}
fn framing() -> View {
    let mut v = View::new(320.0, 240.0);
    v.set_fov_deg(8.0);
    v.fov_rot_deg = 30.0;
    v.mag_limit = Some(99.0);
    v.layers.grid_equatorial = true;
    v
}
fn planetary(s: &mut Scene) -> View {
    s.bodies = serde_json::from_str(r#"[{"id":1,"name":"Moon","kind":"moon","ra_deg":57.3,"dec_deg":17.2,"size_deg":0.52,"phase":0.4,"limb_deg":285.0},{"id":2,"name":"Jupiter","kind":"planet","ra_deg":58.4,"dec_deg":17.5,"size_deg":0.0137},{"id":3,"name":"Saturn","kind":"planet","ra_deg":55.9,"dec_deg":16.6,"size_deg":0.0075}]"#).unwrap();
    let mut v = View::new(320.0, 240.0);
    v.set_fov_deg(5.0);
    v.ra0 = 57.3f64.to_radians();
    v.dec0 = 17.1f64.to_radians();
    v.selected = Some(BODY_ID_BASE + 2);
    v.mag_limit = Some(99.0);
    v
}

#[test]
fn golden_every_theme() {
    let (r, s) = (CpuRenderer::new(), Scene::synthetic());
    for (name, th) in [
        ("default", Theme::default()),
        ("night", Theme::night()),
        ("high_contrast", Theme::high_contrast()),
        ("light", Theme::light()),
    ] {
        let a = r.render(&dl(&day(), &th, &s, &r));
        let b = r.render(&dl(&day(), &th, &s, &CpuRenderer::new())); // a fresh renderer: same bytes
        assert!(a.rgba == b.rgba, "{name}: two renders differ");
        check(&format!("sky_{name}"), &a);
    }
}

#[test]
fn golden_framing_overlay_and_planetary() {
    let (r, mut s) = (CpuRenderer::new(), Scene::synthetic());
    check(
        "framing_night",
        &r.render(&dl(&framing(), &Theme::night(), &s, &r)),
    );
    check(
        "framing_default",
        &r.render(&dl(&framing(), &Theme::default(), &s, &r)),
    );
    let v = planetary(&mut s);
    check(
        "planetary_default",
        &r.render(&dl(&v, &Theme::default(), &s, &r)),
    );
}

#[test]
fn the_night_theme_renders_no_green_and_no_blue_anywhere() {
    let (r, mut s) = (CpuRenderer::new(), Scene::synthetic());
    let pv = planetary(&mut s);
    for v in [day(), framing(), pv] {
        let img = r.render(&dl(&v, &Theme::night(), &s, &r));
        let bad = img
            .rgba
            .chunks(4)
            .filter(|p| p[1] != 0 || p[2] != 0)
            .count();
        assert_eq!(bad, 0, "{bad} pixels carry green or blue light");
        assert!(
            img.rgba.chunks(4).any(|p| p[0] > 100),
            "something red was drawn"
        );
    }
    // and the check can fail: the default theme does have other light
    let img = r.render(&dl(&day(), &Theme::default(), &s, &r));
    assert!(img.rgba.chunks(4).any(|p| p[1] != 0 || p[2] != 0));
}

#[test]
fn text_is_drawn_with_the_pinned_font() {
    let r = CpuRenderer::new();
    let s = Scene::synthetic();
    let d = dl(&day(), &Theme::default(), &s, &r);
    assert!(!d.labels.is_empty());
    let with = r.render(&d);
    let mut no_labels = d.clone();
    no_labels.labels.clear();
    let without = r.render(&no_labels);
    let l = &d.labels[0];
    let region_differs = (0..l.h as u32).any(|dy| {
        (0..l.w as u32).any(|dx| {
            let i = (((l.y as u32 + dy) * with.w + l.x as u32 + dx) * 4) as usize;
            with.rgba[i..i + 3] != without.rgba[i..i + 3]
        })
    });
    assert!(
        region_differs,
        "label pixels were drawn inside the label box"
    );
}

#[test]
fn density_scales_the_picture_not_the_sky() {
    let (r, s) = (CpuRenderer::new(), Scene::synthetic());
    let a = dl(&day(), &Theme::default(), &s, &r);
    let b = dl(
        &day(),
        &Theme {
            density: 1.5,
            ..Theme::default()
        },
        &s,
        &r,
    );
    assert_eq!(a.stars.len(), b.stars.len());
    assert!(a
        .stars
        .iter()
        .zip(&b.stars)
        .all(|(x, y)| (x.x, x.y) == (y.x, y.y) && y.r > x.r - 1e-9));
}

/// Prints the fnv hash of the pixels of one view so the same number can be compared with the WASM build and across machines.
#[test]
fn print_hash() {
    let (r, s) = (CpuRenderer::new(), Scene::synthetic());
    for (n, th) in [("default", Theme::default()), ("night", Theme::night())] {
        println!(
            "PIXELS {n} {:016x}",
            fnv1a(&r.render(&dl(&day(), &th, &s, &r)).rgba)
        );
    }
}
