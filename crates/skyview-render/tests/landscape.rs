//! The CPU raster of the landscape layer: the procedural ground, a made-up panorama (built in code, no photo) at two north
//! offsets, the night theme in red only, and the controls.
use skyview_core::landscape::{LandscapeParams, PanoInfo};
use skyview_core::*;
use skyview_render::cpu::{fnv1a, to_png, CpuRenderer, Image, PanoImage};

/// 1024 x 256, 90 degrees of altitude: transparent sky above the horizon row, coloured ground below it in eight sectors (one per
/// 45 degrees of azimuth from the left edge), a white marker column at the centre, and a tall "tree" 8 degrees left of the centre.
fn synthetic_pano() -> PanoImage {
    let (w, h) = (1024u32, 256u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let sector = (x * 8 / w) as usize;
            let hues = [
                [200, 60, 60],
                [200, 140, 50],
                [180, 190, 60],
                [70, 180, 70],
                [60, 180, 180],
                [70, 90, 200],
                [140, 70, 200],
                [200, 70, 150],
            ];
            let mut c = [hues[sector][0], hues[sector][1], hues[sector][2], 0u8];
            if y >= h / 2 {
                c[3] = 255;
                let shade = 1.0 - 0.5 * ((y - h / 2) as f64 / (h / 2) as f64);
                for ch in c.iter_mut().take(3) {
                    *ch = (*ch as f64 * shade) as u8;
                }
            }
            // the marker: the centre column, from 20 degrees up to the nadir
            if (x as i64 - (w / 2) as i64).abs() <= 2 && y > h / 4 {
                c = [255, 255, 255, 255];
            }
            // a tree: 6 columns wide, 14 degrees above the horizon
            let tx = (w as f64 * (0.5 - 8.0 / 360.0)) as i64;
            if (x as i64 - tx).abs() <= 3 && y > h / 2 - 40 && y < h / 2 {
                c = [20, 60, 20, 255];
            }
            rgba[i..i + 4].copy_from_slice(&c);
        }
    }
    PanoImage { w, h, rgba }
}

fn render(theme: &Theme, north: f64, pano: bool, mutate: impl Fn(&mut View)) -> Image {
    let (r, mut s) = (CpuRenderer::new(), Scene::synthetic_rich());
    s.lat = 40f64.to_radians();
    s.lst = 100f64.to_radians();
    let mut v = View::new(320.0, 240.0);
    let (ra, dec) = altaz_to_eq(12f64.to_radians(), std::f64::consts::PI, s.lat, s.lst);
    v.ra0 = ra;
    v.dec0 = dec;
    v.set_fov_deg(100.0);
    v.layers.landscape = true;
    v.layers.horizon = true;
    // the goldens predate the four layers that are on by default since 2026-12-18: pin them off
    v.layers.planet_moons = false;
    v.layers.cardinals = false;
    v.layers.meridian = false;
    v.layers.ecliptic = false;
    v.landscape = LandscapeParams {
        north_offset_deg: north,
        ..Default::default()
    };
    if pano {
        v.landscape.pano = Some(PanoInfo {
            w: 1024,
            h: 256,
            vspan_deg: 90.0,
        });
    }
    mutate(&mut v);
    let dl = build_draw_list(&s, &v, theme, &|t, px| r.text_width(t, px));
    let img = synthetic_pano();
    r.render_with_pano(&dl, pano.then_some(&img))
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
fn the_procedural_ground_is_below_a_gentle_skyline() {
    let img = render(&Theme::default(), 0.0, false, |_| {});
    golden("landscape_procedural", &img);
    let off = render(&Theme::default(), 0.0, false, |v| {
        v.layers.landscape = false
    });
    assert_ne!(img.rgba, off.rgba);
    // the bottom row of the picture is ground (the view looks south, 12 degrees up, 100 wide: its bottom edge is under the horizon)
    let bottom = (239 * 320 + 160) * 4;
    assert_ne!(img.rgba[bottom..bottom + 3], off.rgba[bottom..bottom + 3]);
}

#[test]
fn a_panorama_sits_on_the_horizon_and_follows_the_north_offset() {
    let a = render(&Theme::default(), 180.0, true, |_| {});
    let b = render(&Theme::default(), 270.0, true, |_| {});
    golden("landscape_panorama_n180", &a);
    golden("landscape_panorama_n270", &b);
    assert_ne!(a.rgba, b.rgba, "turning the north offset turns the picture");
    // the marker column (white) faces the north offset: at 180 it is straight ahead (the view looks south) so the middle column of
    // the screen has a white pixel under the horizon, and at 270 (west) it has none
    let white = |im: &Image, x: usize| {
        (0..240usize)
            .filter(|&y| {
                let i = (y * 320 + x) * 4;
                im.rgba[i..i + 3] == [255, 255, 255]
            })
            .count()
    };
    assert!(white(&a, 160) > 20, "the marker is ahead at offset 180");
    assert_eq!(white(&b, 160), 0);
}

#[test]
fn level_and_tilt_move_the_horizon() {
    let base = render(&Theme::default(), 180.0, true, |_| {});
    let up = render(&Theme::default(), 180.0, true, |v| {
        v.landscape.level_deg = 6.0
    });
    let tilt = render(&Theme::default(), 180.0, true, |v| {
        v.landscape.tilt_deg = 6.0;
        v.landscape.tilt_az_deg = 90.0;
    });
    assert_ne!(base.rgba, up.rgba);
    assert_ne!(base.rgba, tilt.rgba);
    // the transparent sky of the picture shows the stars through it: the ground's top edge is the picture's horizon row
    golden("landscape_panorama_level6", &up);
}

#[test]
fn opacity_and_brightness_change_the_picture() {
    let base = render(&Theme::default(), 180.0, true, |_| {});
    let half = render(&Theme::default(), 180.0, true, |v| {
        v.landscape.opacity = 0.4
    });
    let dark = render(&Theme::default(), 180.0, true, |v| {
        v.landscape.brightness = 0.5
    });
    let off = render(&Theme::default(), 180.0, true, |v| {
        v.layers.landscape = false
    });
    let sum = |i: &Image| {
        i.rgba
            .chunks(4)
            .map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64)
            .sum::<u64>()
    };
    assert!(sum(&dark) < sum(&base) && sum(&half) != sum(&base));
    assert_ne!(base.rgba, off.rgba);
    let none = render(&Theme::default(), 180.0, true, |v| {
        v.landscape.opacity = 0.0
    });
    assert_eq!(none.rgba, off.rgba, "opacity 0 is the layer off");
}

#[test]
fn the_night_theme_draws_the_landscape_in_red_only() {
    let night = Theme::builtin("night").unwrap();
    for pano in [false, true] {
        let img = render(&night, 180.0, pano, |_| {});
        let off = render(&night, 180.0, pano, |v| v.layers.landscape = false);
        assert_ne!(img.rgba, off.rgba, "something was drawn (pano {pano})");
        for p in img.rgba.chunks(4) {
            assert!(
                p[1] == 0 && p[2] == 0,
                "a night pixel with green or blue: {p:?}"
            );
        }
        if pano {
            golden("landscape_night", &img);
        }
    }
}
