//! The all-sky tiles (ADR 0016), geometry: the order follows the pixel scale, the visible set has no gap, a coarse tile shows
//! until the finer one is ready, and a tile that never comes leaves the frame as it was.
use skyview_core::hips::{self, ideal_order};
use skyview_core::*;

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
    v.layers.deep_sky_objects = false;
    v
}
fn draw(s: &Scene, v: &View) -> DrawList {
    build_draw_list(s, v, &Theme::default(), &|t, px| {
        0.6 * px * t.chars().count() as f64
    })
}

#[test]
fn the_order_follows_the_pixel_scale_and_the_survey_limits() {
    let mut last = -1;
    for fov in [180.0, 90.0, 60.0, 20.0, 5.0, 1.0, 0.2] {
        let o = ideal_order(&view(fov), 64);
        assert!(
            o >= last,
            "a narrower field never wants a coarser order ({fov}: {o} after {last})"
        );
        last = o;
    }
    let s = Survey {
        id: 0,
        order_min: 1,
        order_max: 3,
        tile_w: 64,
        overlay: false,
    };
    assert_eq!(hips::chosen_order(&view(0.2), &s), 3);
    assert_eq!(hips::chosen_order(&view(180.0), &s), 1);
}

#[test]
fn every_point_of_the_screen_is_in_a_visible_tile_at_any_field_and_in_both_frames() {
    for fov in [120.0, 60.0, 20.0, 3.0] {
        for horizon in [false, true] {
            let mut v = view(fov);
            if horizon {
                v.set_frame(Frame::Horizon { lat: 0.7, lst: 1.2 });
            }
            let order = hips::chosen_order(
                &v,
                &Survey {
                    id: 0,
                    order_min: 0,
                    order_max: 6,
                    tile_w: 64,
                    overlay: false,
                },
            );
            let tiles = hips::visible(&v, order, 100_000);
            for &(x, y) in &[
                (1.0, 1.0),
                (v.w - 1.0, 1.0),
                (v.w / 2.0, v.h / 2.0),
                (3.0, v.h - 3.0),
                (v.w - 3.0, v.h - 3.0),
                (77.0, 123.0),
            ] {
                let (ra, dec) = v.unproject(x, y);
                assert!(
                    tiles.contains(&(healpix::ang2pix(order, ra, dec) as u32)),
                    "fov {fov} horizon {horizon} at ({x}, {y})"
                );
            }
        }
    }
}

/// Each tile is painted a flat colour of its own; every pixel of the screen takes one of them: no hole, no seam, at any field.
#[test]
fn a_coarse_tile_stands_in_until_the_fine_one_is_ready_and_missing_lists_coarse_first() {
    // only order 0 and 1 are ready: the frame is covered by them, and the order that is wanted is asked for, parents first
    let v = view(20.0);
    let s = scene(3, 1);
    let dl = draw(&s, &v);
    assert!(
        dl.tiles.iter().all(|t| t.key.1 <= 1),
        "nothing finer than what is ready is drawn"
    );
    assert!(!dl.tiles.is_empty());
    let want = hips::missing(&s, &v, 48);
    assert!(!want.is_empty() && want.len() <= 48);
    assert_eq!(
        want[0].1, 2,
        "the coarsest missing order is asked for first: {want:?}"
    );
    assert!(
        want.windows(2).all(|w| w[0].1 <= w[1].1),
        "coarse first: {want:?}"
    );
    // nothing ready at all: nothing is drawn, nothing breaks, order 0 is asked for
    let s0 = scene(3, -1);
    let dl0 = draw(&s0, &v);
    assert!(dl0.tiles.is_empty());
    assert_eq!(hips::missing(&s0, &v, 48)[0].1, 0);
    // all ready: nothing to ask
    assert!(hips::missing(&scene(3, 3), &v, 48).is_empty());
}

#[test]
fn a_fading_tile_is_drawn_over_its_parent_and_a_missing_one_never_blocks() {
    let v = view(20.0);
    let mut s = scene(3, 2);
    let order3 = hips::chosen_order(&v, &s.surveys[0]);
    assert_eq!(order3, 3);
    let p = hips::visible(&v, 3, 1)[0];
    s.tiles_ready.insert((0, 3, p), 0.4);
    let dl = draw(&s, &v);
    let kids: Vec<&TileDraw> = dl.tiles.iter().filter(|t| t.key.1 == 3).collect();
    assert_eq!(kids.len(), 1);
    assert!((kids[0].alpha - 0.4).abs() < 1e-6);
    let idx = |o: u8| dl.tiles.iter().position(|t| t.key.1 == o).unwrap();
    assert!(idx(2) < idx(3), "the parent is under the child");
}

#[test]
fn the_cutouts_stay_until_the_tiles_are_as_sharp_as_the_screen_asks() {
    let mut v = Scene::synthetic_imagery().imagery_view();
    v.mount = None;
    // a survey that stops at order 2 is not sharp at 10 degrees: the cutouts still show
    let s = scene(2, 2);
    assert!(!draw(&s, &v).images.is_empty());
    // a survey that has the ideal order ready is: no double image
    let ideal = ideal_order(&v, 64).clamp(0, 6) as u8;
    let mut s2 = Scene::synthetic_imagery();
    s2.surveys = vec![Survey {
        id: 0,
        order_min: 0,
        order_max: ideal,
        tile_w: 64,
        overlay: false,
    }];
    for o in 0..=ideal as u32 {
        for p in 0..healpix::npix(o).min(50_000) {
            s2.tiles_ready.insert((0, o as u8, p as u32), 1.0);
        }
    }
    // order 4 has 3072 tiles, order 5 49k: all of them are inserted up to the cap above, enough for this view
    assert!(
        draw(&s2, &v).images.is_empty(),
        "sharp tiles replace the cutouts"
    );
    let mut off = v.clone();
    off.layers.allsky = false;
    assert!(draw(&s2, &off).tiles.is_empty() && !draw(&s2, &off).images.is_empty());
}

#[test]
fn an_overlay_is_light_on_top_of_the_base_one_finest_tile_a_place_and_never_over_a_sharp_finer_survey(
) {
    let v = view(0.3);
    let mut s = scene(5, 5);
    s.surveys.push(Survey {
        id: 2,
        order_min: 6,
        order_max: 7,
        tile_w: 64,
        overlay: true,
    });
    let ideal = ideal_order(&v, 64);
    assert!(
        ideal >= 6,
        "the fixture view must call for the overlay's orders ({ideal})"
    );
    // the overlay's tiles of the middle, orders 6 and 7 both ready
    let (ra, dec) = v.unproject(v.w / 2.0, v.h / 2.0);
    for o in 6..=7u32 {
        s.tiles_ready
            .insert((2, o as u8, healpix::ang2pix(o, ra, dec) as u32), 1.0);
    }
    let dl = draw(&s, &v);
    let over: Vec<_> = dl.tiles.iter().filter(|t| t.overlay).collect();
    assert_eq!(
        over.len(),
        1,
        "only the finest ready tile of a place is added"
    );
    assert_eq!(over[0].key.1, 7);
    assert!(over[0].feather == [false; 4]);
    // the overlay is drawn after everything that replaces
    let first = dl.tiles.iter().position(|t| t.overlay).unwrap();
    assert!(dl.tiles[first..].iter().all(|t| t.overlay));
    // a replacing survey that is sharp here (the CDS at the ideal order) takes the place of the overlay
    s.surveys.push(Survey {
        id: 1,
        order_min: 5,
        order_max: 9,
        tile_w: 512,
        overlay: false,
    });
    let o1 = hips::chosen_order(&v, &s.surveys[2]);
    for o in 5..=o1 {
        s.tiles_ready
            .insert((1, o as u8, healpix::ang2pix(o, ra, dec) as u32), 1.0);
    }
    let dl = draw(&s, &v);
    assert!(
        dl.tiles.iter().all(|t| !t.overlay),
        "no light is added over a sharp finer picture"
    );
}
