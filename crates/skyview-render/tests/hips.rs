//! The all-sky tiles through the CPU raster (ADR 0016): the tiles cover the screen without a hole, the night theme is red only
//! and the light theme is ink. (The geometry has its own tests in the core.)
use skyview_core::*;
use skyview_render::cpu::{CpuRenderer, RgbImage, TileStore};

fn scene(order_max: u8, ready_to: i32) -> Scene {
    let mut s = Scene::synthetic_imagery();
    s.surveys = vec![Survey {
        id: 0,
        order_min: 0,
        order_max,
        tile_w: 64,
        overlay: false,
    }];
    for o in 0..=ready_to {
        for p in 0..healpix::npix(o as u32) {
            s.tiles_ready.insert((0, o as u8, p as u32), 1.0);
        }
    }
    s
}
fn view(fov: f64) -> View {
    let mut v = Scene::synthetic_imagery().imagery_view();
    v.set_fov_deg(fov);
    v.mount = None;
    for d in LAYER_DEFS {
        v.layers.set(d.id, d.id == "allsky");
    }
    v
}
fn draw(s: &Scene, v: &View) -> DrawList {
    build_draw_list(s, v, &Theme::default(), &|t, px| {
        0.6 * px * t.chars().count() as f64
    })
}

#[test]
fn the_tiles_cover_the_screen_without_a_hole() {
    let r = CpuRenderer::new();
    for fov in [100.0, 40.0, 10.0] {
        let s = scene(3, 3);
        let v = view(fov);
        let dl = draw(&s, &v);
        assert!(!dl.tiles.is_empty());
        let store: TileStore = dl
            .tiles
            .iter()
            .map(|t| {
                (
                    t.key,
                    RgbImage {
                        w: 2,
                        h: 2,
                        data: vec![200; 12],
                    },
                )
            })
            .collect();
        let img = r.render_with_tiles(&dl, &store);
        let holes = img.rgba.chunks(4).filter(|p| p[0] != 200).count();
        if holes > 0 {
            let w = dl.w as usize;
            let at: Vec<(usize, usize)> = img
                .rgba
                .chunks(4)
                .enumerate()
                .filter(|(_, p)| p[0] != 200)
                .map(|(i, _)| (i % w, i / w))
                .collect();
            let _ = at;
        }
        assert_eq!(holes, 0, "fov {fov}: {holes} pixels are not covered");
    }
}

#[test]
fn the_night_theme_draws_tiles_in_red_only_and_the_light_theme_as_ink() {
    let r = CpuRenderer::new();
    let s = scene(3, 3);
    let v = view(60.0);
    let dl = build_draw_list(&s, &v, &Theme::night(), &|t, px| {
        0.6 * px * t.chars().count() as f64
    });
    let store: TileStore = dl
        .tiles
        .iter()
        .map(|t| {
            (
                t.key,
                RgbImage {
                    w: 2,
                    h: 2,
                    data: [10u8, 200, 250].repeat(4),
                },
            )
        })
        .collect();
    let img = r.render_with_tiles(&dl, &store);
    assert!(
        img.rgba.chunks(4).all(|p| p[1] == 0 && p[2] == 0),
        "green and blue stay 0"
    );
    assert!(img.rgba.chunks(4).any(|p| p[0] > 60));
    let dll = build_draw_list(&s, &v, &Theme::light(), &|t, px| {
        0.6 * px * t.chars().count() as f64
    });
    let store: TileStore = dll
        .tiles
        .iter()
        .map(|t| {
            (
                t.key,
                RgbImage {
                    w: 2,
                    h: 2,
                    data: vec![255; 12],
                },
            )
        })
        .collect();
    let l = r.render_with_tiles(&dll, &store);
    let bg = Theme::light().background;
    assert!(
        l.rgba.chunks(4).any(|p| (p[0] as i32) < bg[0] as i32 - 100),
        "a bright picture darkens the paper"
    );
}

fn golden(name: &str, img: &skyview_render::cpu::Image) {
    let path = format!("{}/tests/golden/{name}.png", env!("CARGO_MANIFEST_DIR"));
    let png = skyview_render::cpu::to_png(img);
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &png).unwrap();
    }
    let want = std::fs::read(&path).expect("run with UPDATE_GOLDEN=1");
    assert!(want == png, "{name}: the picture differs from the golden");
}

/// A sparse survey: the whole sky to order 4 (grey 60), and fine tiles (order 6, grey 220) only inside a circle that the view's
/// middle crosses. The boundary of the detailed region must melt into the coarse picture: no hole, no straight edge, and no step
/// of more than a few levels between neighbouring pixels along a line across it.
#[test]
fn the_edge_of_a_detailed_region_melts_into_the_coarse_picture() {
    let mut s = Scene::synthetic_imagery();
    s.surveys = vec![Survey {
        id: 0,
        order_min: 0,
        order_max: 6,
        tile_w: 64,
        overlay: false,
    }];
    for o in 0..=4u32 {
        for p in 0..healpix::npix(o) {
            s.tiles_ready.insert((0, o as u8, p as u32), 1.0);
        }
    }
    let mut v = view(2.0);
    let (ra, dec) = v.centre_eq();
    // the fine tiles: those of order 5 and 6 whose centre is within 0.6 degrees of a point a little to the right of the middle
    let (cra, cdec) = (ra + 0.5f64.to_radians() / dec.cos(), dec);
    let near = |o: u32, p: u64| {
        let (a, d) = healpix::pix2ang(o, p);
        (d.sin() * cdec.sin() + d.cos() * cdec.cos() * (a - cra).cos())
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
            < 0.6
    };
    for o in 5..=6u32 {
        let (a0, d0) = (cra, cdec);
        let side = healpix::pixel_area(o).sqrt();
        // candidate tiles: the ones around the middle of the view
        for k in 0..2000 {
            let (da, dd) = (
                ((k % 50) as f64 - 25.0) * side * 0.5,
                ((k / 50) as f64 - 20.0) * side * 0.5,
            );
            let p = healpix::ang2pix(o, a0 + da / d0.cos(), (d0 + dd).clamp(-1.5, 1.5));
            if near(o, p) {
                s.tiles_ready.insert((0, o as u8, p as u32), 1.0);
            }
        }
    }
    v.set_fov_deg(2.0);
    let dl = draw(&s, &v);
    let store: TileStore = dl
        .tiles
        .iter()
        .map(|t| {
            (
                t.key,
                RgbImage {
                    w: 2,
                    h: 2,
                    data: vec![if t.key.1 >= 5 { 220 } else { 60 }; 12],
                },
            )
        })
        .collect();
    assert!(dl.tiles.iter().any(|t| t.key.1 == 6) && dl.tiles.iter().any(|t| t.key.1 == 4));
    assert!(
        dl.tiles
            .iter()
            .any(|t| t.key.1 >= 5 && t.feather.iter().any(|f| *f)),
        "the boundary tiles are feathered"
    );
    let img = CpuRenderer::new().render_with_tiles(&dl, &store);
    let (w, h) = (dl.w as usize, dl.h as usize);
    let px = |x: usize, y: usize| img.rgba[(y * w + x) * 4] as i32;
    // no hole anywhere (the background is 0)
    assert!(
        img.rgba.chunks(4).all(|p| p[0] > 30),
        "a hole in the picture"
    );
    // along the middle row the picture goes from the fine tiles to the coarse ones with small steps only
    let row: Vec<i32> = (0..w).map(|x| px(x, h / 2)).collect();
    assert!(
        row.iter().any(|v| *v > 150) && row.iter().any(|v| *v < 90),
        "the line crosses the boundary: {row:?}"
    );
    let worst = row.windows(2).map(|p| (p[1] - p[0]).abs()).max().unwrap();
    assert!(
        worst <= 12,
        "a step of {worst} levels between neighbouring pixels: an edge, not a melt"
    );
    golden("hips_boundary", &img);
}

#[test]
fn a_see_through_survey_is_blended_once_a_pixel_and_fades_with_the_field() {
    let grey = |v: u8| RgbImage {
        w: 4,
        h: 4,
        data: vec![v; 48],
    };
    let r = CpuRenderer::new();
    let mut s = scene(3, 3);
    s.surveys.push(Survey {
        id: 1,
        order_min: 0,
        order_max: 3,
        tile_w: 64,
        overlay: false,
    });
    for o in 0..=3u32 {
        for p in 0..healpix::npix(o) {
            s.tiles_ready.insert((1, o as u8, p as u32), 1.0);
        }
    }
    let half = Tone {
        opacity: 0.0,
        ..Tone::default()
    };
    s.looks.insert(
        1,
        SurveyLook {
            far: half,
            near: Tone::default(),
            from_deg: 60.0,
            to_deg: 30.0,
        },
    );
    let store = |dl: &DrawList| -> TileStore {
        dl.tiles
            .iter()
            .map(|t| (t.key, grey(if t.key.0 == 0 { 100 } else { 200 })))
            .collect()
    };
    let at = |fov: f64| {
        let dl = draw(&s, &view(fov));
        let img = r.render_with_tiles(&dl, &store(&dl));
        (img.rgba[0], dl)
    };
    let (far, dl) = at(70.0);
    assert!(dl.tiles.iter().all(|t| t.key.0 == 0));
    assert_eq!(far, 100);
    let (mid, dl) = at(45.0);
    assert!(dl.tiles.iter().any(|t| t.once));
    assert!((149..=151).contains(&mid), "{mid}");
    assert_eq!(at(20.0).0, 200);
}
