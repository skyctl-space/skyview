//! The horizon view on the CPU raster (ADR 0013): the same fixture as the layers goldens, seen from the ground (zenith up), by day and
//! by night (red only), with the landscape, the field rectangle, the mount and the selected object. The sky-fixed goldens are
//! the other test files' and are not touched.
use skyview_core::*;
use skyview_render::cpu::{fnv1a, to_png, CpuRenderer, Image};

fn render(theme: &Theme, horizon: bool, az: f64, alt: f64) -> Image {
    let (r, s) = (CpuRenderer::new(), Scene::synthetic_rich());
    let mut v = s.fixture_view();
    v.layers.landscape = true;
    v.layers.horizon = true;
    // the goldens predate the four layers that are on by default since 2026-12-18: pin them off
    v.layers.planet_moons = false;
    v.layers.cardinals = false;
    v.layers.meridian = false;
    v.layers.ecliptic = false;
    if horizon {
        v.set_frame(Frame::Horizon {
            lat: s.lat,
            lst: s.lst,
        });
    }
    v.set_centre_altaz(alt.to_radians(), az.to_radians(), s.lat, s.lst);
    let dl = build_draw_list(&s, &v, theme, &|t, px| r.text_width(t, px));
    r.render(&dl)
}
fn golden(name: &str, img: &Image) {
    let png = to_png(img);
    let path = format!("{}/tests/golden/{name}.png", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &png).unwrap();
    }
    let want = std::fs::read(&path).expect("run with UPDATE_GOLDEN=1");
    assert!(
        png == want,
        "{name} differs (fnv {:016x}, golden {:016x})",
        fnv1a(&png),
        fnv1a(&want)
    );
}

#[test]
fn the_horizon_view_draws_the_ground_level_where_the_sky_fixed_one_tilts_it() {
    // the fixture looks south, 30 degrees up; turned to the south-west the sky-fixed chart tilts the ground and the horizon view does not
    let h = render(&Theme::default(), true, 225.0, 25.0);
    let c = render(&Theme::default(), false, 225.0, 25.0);
    golden("horizon_day", &h);
    assert_ne!(h.rgba, c.rgba);
}

#[test]
fn the_night_theme_in_the_horizon_view_is_red_only() {
    let img = render(&Theme::builtin("night").unwrap(), true, 200.0, 20.0);
    golden("horizon_night", &img);
    for px in img.rgba.chunks(4) {
        assert!(
            px[1] == 0 && px[2] == 0,
            "a night pixel with green or blue: {px:?}"
        );
    }
}

#[test]
fn objects_keep_their_orientation_on_the_sky_in_the_horizon_view() {
    // an object's long axis points along its position angle on the sky, so on a view turned away from north it turns with the sky
    let (s, mut v) = (
        Scene::synthetic_rich(),
        Scene::synthetic_rich().fixture_view(),
    );
    v.layers.deep_sky_objects = true;
    let r = CpuRenderer::new();
    let tw = |t: &str, px: f64| r.text_width(t, px);
    let a = build_draw_list(&s, &v, &Theme::default(), &tw);
    v.set_frame(Frame::Horizon {
        lat: s.lat,
        lst: s.lst,
    });
    let b = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert!(!a.objects.is_empty() && !b.objects.is_empty());
    assert!(
        a.objects
            .iter()
            .zip(&b.objects)
            .any(|(p, q)| (p.rot - q.rot).abs() > 1e-6 || p.rot.is_nan())
            || a.objects.len() != b.objects.len()
    );
}
