//! The CPU raster of the imagery layer: a made-up cutout (no survey data) at its true place, the night theme in red only,
//! the controls, and a rotated frame over the picture.
use skyview_core::*;
use skyview_render::cpu::{fnv1a, to_png, CpuRenderer, GrayImage, ImageStore};

fn cutout(size: u32) -> GrayImage {
    let mut data = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f64 / size as f64, y as f64 / size as f64);
            let mut v = 40.0 + 80.0 * fx;
            if ((fx - 0.65).powi(2) + (fy - 0.35).powi(2)).sqrt() < 0.12 {
                v = 250.0;
            }
            if x % (size / 8) == 0 || y % (size / 8) == 0 {
                v = v.max(150.0);
            }
            data.push(v as u8);
        }
    }
    GrayImage {
        w: size,
        h: size,
        data,
    }
}
fn store(s: &Scene) -> ImageStore {
    s.images
        .iter()
        .enumerate()
        .map(|(i, m)| (i as u32, cutout(m.wcs.width as u32)))
        .collect()
}
fn render(theme: &Theme, mutate: impl Fn(&mut View)) -> skyview_render::cpu::Image {
    let (r, s) = (CpuRenderer::new(), Scene::synthetic_imagery());
    let mut v = s.imagery_view();
    mutate(&mut v);
    let dl = build_draw_list(&s, &v, theme, &|t, px| r.text_width(t, px));
    r.render_with(&dl, &store(&s))
}
fn golden(name: &str, img: &skyview_render::cpu::Image) {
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
fn the_picture_is_where_the_sky_says() {
    let img = render(&Theme::default(), |_| {});
    golden("imagery_default", &img);
    let off = render(&Theme::default(), |v| v.layers.imagery = false);
    assert_ne!(img.rgba, off.rgba);
    // the centre of the first picture is inside the drawn area: the pixel there is no longer the background
    let (w, h) = (img.w as usize, img.h as usize);
    let c = ((h / 2) * w + w / 2) * 4;
    assert_ne!(img.rgba[c..c + 3], off.rgba[c..c + 3]);
}

#[test]
fn the_night_theme_draws_the_pictures_in_red_only() {
    let night = Theme::builtin("night").unwrap();
    let img = render(&night, |_| {});
    golden("imagery_night", &img);
    let off = render(&night, |v| v.layers.imagery = false);
    assert_ne!(img.rgba, off.rgba, "something was drawn");
    for p in img.rgba.chunks(4) {
        assert!(
            p[1] == 0 && p[2] == 0,
            "a night pixel with green or blue: {p:?}"
        );
    }
}

#[test]
fn opacity_brightness_and_contrast_change_the_picture() {
    let base = render(&Theme::default(), |_| {});
    let half = render(&Theme::default(), |v| v.imagery.opacity = 0.3);
    let bright = render(&Theme::default(), |v| v.imagery.brightness = 0.3);
    let flat = render(&Theme::default(), |v| v.imagery.contrast = 0.0);
    let none = render(&Theme::default(), |v| v.imagery.opacity = 0.0);
    let off = render(&Theme::default(), |v| v.layers.imagery = false);
    assert_eq!(none.rgba, off.rgba, "opacity 0 is the layer off");
    for other in [&half, &bright, &flat] {
        assert_ne!(other.rgba, base.rgba);
    }
    let sum = |i: &skyview_render::cpu::Image| i.rgba.chunks(4).map(|p| p[0] as u64).sum::<u64>();
    assert!(sum(&bright) > sum(&base) && sum(&half) < sum(&base) && sum(&half) > sum(&off));
}

#[test]
fn the_rotated_frame_shows_over_the_picture() {
    let img = render(&Theme::default(), |v| {
        v.fov_w_deg = 2.0;
        v.fov_h_deg = 1.5;
        v.fov_rot_deg = 30.0;
        v.layers.fov = true;
    });
    golden("imagery_frame", &img);
}

/// A cutout that is all black draws nothing, and a flat grey one (all background) draws nothing either: only what rises above the
/// picture's own sky background adds light.
#[test]
fn an_all_black_or_flat_cutout_draws_nothing() {
    let (r, s) = (CpuRenderer::new(), Scene::synthetic_imagery());
    let v = s.imagery_view();
    let dl = build_draw_list(&s, &v, &Theme::default(), &|t, px| r.text_width(t, px));
    let base = {
        let mut off = v.clone();
        off.layers.imagery = false;
        let d = build_draw_list(&s, &off, &Theme::default(), &|t, px| r.text_width(t, px));
        r.render_with(&d, &ImageStore::new()).rgba
    };
    for value in [0u8, 90u8] {
        let st: ImageStore = s
            .images
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let n = m.wcs.width as u32;
                (
                    i as u32,
                    GrayImage {
                        w: n,
                        h: n,
                        data: vec![value; (n * n) as usize],
                    },
                )
            })
            .collect();
        assert_eq!(r.render_with(&dl, &st).rgba, base, "flat {value}");
    }
}

/// No hard border: a smooth, bright picture (a glow that is still bright at its rim) starts on the sky with a ramp, never a step.
#[test]
fn the_picture_has_no_hard_edge() {
    let (r, s) = (CpuRenderer::new(), Scene::synthetic_imagery());
    let v = s.imagery_view();
    let dl = build_draw_list(&s, &v, &Theme::default(), &|t, px| r.text_width(t, px));
    let st: ImageStore = s
        .images
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let n = m.wcs.width as u32;
            let mut data = Vec::new();
            for y in 0..n {
                for x in 0..n {
                    let d = ((x as f64 / n as f64 - 0.5).hypot(y as f64 / n as f64 - 0.5)) * 2.0;
                    data.push((255.0 * (1.0 - 0.45 * d).clamp(0.0, 1.0)) as u8);
                }
            }
            (i as u32, GrayImage { w: n, h: n, data })
        })
        .collect();
    let img = r.render_with(&dl, &st);
    let mut off = v.clone();
    off.layers.imagery = false;
    let dl0 = build_draw_list(&s, &off, &Theme::default(), &|t, px| r.text_width(t, px));
    let base = r.render_with(&dl0, &ImageStore::new());
    // where the picture starts along a row (a pixel that changed after one that did not): the first lit pixel is dim, not a step.
    // The mount's crosshair and the other overlays are drawn over the picture and are left out by looking at entries only.
    let w = img.w as usize;
    let (mut worst, mut entries) = (0i32, 0);
    for y in 0..img.h as usize {
        for x in 1..w {
            let (a, b) = ((y * w + x - 1) * 4, (y * w + x) * 4);
            let (da, db) = (
                img.rgba[a] as i32 - base.rgba[a] as i32,
                img.rgba[b] as i32 - base.rgba[b] as i32,
            );
            if da == 0 && db > 0 {
                entries += 1;
                worst = worst.max(db);
            }
        }
    }
    assert!(entries > 20, "the picture is there");
    assert!(
        worst <= 40,
        "the picture starts with a step of {worst} levels: the border is not feathered"
    );
}
