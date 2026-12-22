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

// ---- coverage first (the live demo at 2000 x 1100 showed only a blob of the imagery, cut in tile-shaped steps) ----

fn wide_view(w: f64, h: f64, fov: f64, ra_deg: f64, dec_deg: f64) -> View {
    let mut v = view(fov);
    v.resize(w, h);
    v.set_fov_deg(fov);
    v.set_centre_eq(ra_deg.to_radians(), dec_deg.to_radians());
    v
}
/// The screen points (a grid) that no drawn tile covers: a point is covered when a drawn tile is the HEALPix pixel that holds it.
fn uncovered(s: &Scene, v: &View) -> (usize, usize) {
    let dl = draw(s, v);
    let drawn: std::collections::HashSet<(u8, u32)> =
        dl.tiles.iter().map(|t| (t.key.1, t.key.2)).collect();
    let (mut total, mut bad) = (0, 0);
    let mut y = 6.0;
    while y < v.h {
        let mut x = 6.0;
        while x < v.w {
            let (ra, dec) = v.unproject(x, y);
            if ra.is_finite() && dec.is_finite() {
                total += 1;
                let hit = (0..=8u8)
                    .any(|o| drawn.contains(&(o, healpix::ang2pix(o as u32, ra, dec) as u32)));
                if !hit {
                    bad += 1;
                }
            }
            x += 40.0;
        }
        y += 40.0;
    }
    (bad, total)
}

#[test]
fn at_any_wide_field_the_whole_screen_shows_the_base_and_never_a_blob_around_the_middle() {
    // the base (orders 0 to 2) is ready, nothing finer: every visible point must be drawn, whatever order the field would like
    let s = scene(7, 2);
    for (w, h) in [
        (2000.0, 1100.0),
        (1440.0, 900.0),
        (390.0, 844.0),
        (320.0, 240.0),
    ] {
        for fov in [170.0, 140.0, 110.0, 90.0, 60.0, 40.0] {
            for (ra, dec) in [
                (0.0, 0.0),
                (350.0, 60.0),
                (300.0, 40.0),
                (83.0, -5.0),
                (10.0, 85.0),
            ] {
                let v = wide_view(w, h, fov, ra, dec);
                let (bad, total) = uncovered(&s, &v);
                assert_eq!(
                    bad, 0,
                    "{w}x{h} fov {fov} at {ra},{dec}: {bad} of {total} points have no tile"
                );
            }
        }
    }
}

#[test]
fn a_pan_sequence_keeps_every_point_covered_and_asks_for_the_coarse_cover_first() {
    // a finer order is ready only around the first view; the view then pans and zooms in steps: no frame has a gap
    let mut s = scene(7, 2);
    let first = wide_view(2000.0, 1100.0, 80.0, 310.0, 50.0);
    for p in hips::visible(&first, 4, 60) {
        let mut q = p as u64;
        for o in (3..=4u32).rev() {
            s.tiles_ready.insert((0, o as u8, q as u32), 1.0);
            q >>= 2;
        }
        s.tiles_ready.insert((0, 4, p), 1.0);
    }
    let mut last_drawn = 0;
    for (k, (ra, dec, fov)) in [
        (310.0, 50.0, 80.0),
        (330.0, 50.0, 80.0),
        (350.0, 55.0, 100.0),
        (20.0, 60.0, 120.0),
        (60.0, 40.0, 150.0),
        (60.0, 40.0, 60.0),
        (10.0, 20.0, 45.0),
    ]
    .into_iter()
    .enumerate()
    {
        let v = wide_view(2000.0, 1100.0, fov, ra, dec);
        let (bad, total) = uncovered(&s, &v);
        assert_eq!(
            bad, 0,
            "step {k} ({ra},{dec},{fov}): {bad} of {total} points have no tile"
        );
        let n = draw(&s, &v).tiles.len();
        assert!(n <= hips::MAX_DRAWN, "step {k}: {n} tiles drawn");
        last_drawn = n;
        // what the host is asked for: the coarse cover of the screen before any fine tile
        let want = hips::missing(&s, &v, 24);
        assert!(
            want.windows(2).all(|w| w[0].1 <= w[1].1),
            "coarse first: {want:?}"
        );
    }
    assert!(last_drawn > 0);
}

// ---- detail is kept while zooming out (the owner zoomed out of M31 and the sharp tiles fell back to the soft base) ----

const M31: (f64, f64) = (10.68, 41.27);
fn zoomed_in_scene(
    order_max: u8,
    detail_to: u32,
    overlay_from: u8,
    picture: bool,
) -> (Scene, View) {
    // the base to order 2, a replacing survey (id 0) and an overlay survey (id 2) with ready tiles around M31 down to `detail_to`
    let mut s = scene(order_max, 2);
    s.surveys.push(Survey {
        id: 2,
        order_min: overlay_from,
        order_max,
        tile_w: 64,
        overlay: true,
    });
    let v = wide_view(1000.0, 600.0, 0.6, M31.0, M31.1);
    for o in 3..=detail_to {
        for p in hips::visible(&v, o, 16) {
            if picture {
                s.tiles_ready.insert((0, o as u8, p), 1.0);
            }
            if !picture && o >= overlay_from as u32 {
                s.tiles_ready.insert((2, o as u8, p), 1.0);
            }
        }
    }
    (s, v)
}
fn finest(dl: &DrawList, survey: u8) -> u8 {
    dl.tiles
        .iter()
        .filter(|t| t.key.0 == survey)
        .map(|t| t.key.1)
        .max()
        .unwrap_or(0)
}

#[test]
fn zooming_out_a_step_or_two_keeps_the_finest_ready_tiles_of_the_picture_and_of_the_detail() {
    let probe = wide_view(1000.0, 600.0, 0.6, M31.0, M31.1);
    let order0 = hips::chosen_order(&probe, &scene(14, 0).surveys[0]);
    assert!(order0 >= 6, "the test needs a fine order, got {order0}");
    // the picture (a replacing survey) and the detail (an overlay) are tried one at a time: a sharp picture hides the detail on purpose
    for picture in [true, false] {
        let who = if picture { 0 } else { 2 };
        let (s, v0) = zoomed_in_scene(14, order0, order0 as u8 - 1, picture);
        let dl0 = draw(&s, &v0);
        let top = order0 as u8;
        assert_eq!(
            finest(&dl0, who),
            top,
            "zoomed in: the finest tile is drawn"
        );
        // zoom out: the wanted order falls by one, then two; the ready tiles around M31 stay in the frame, so they stay drawn
        for k in 1..=2u32 {
            let v = wide_view(1000.0, 600.0, 0.6 * 2f64.powi(k as i32), M31.0, M31.1);
            let want = hips::chosen_order(&v, &s.surveys[0]);
            assert!(
                want + k <= order0 + 1 && want < order0,
                "the wanted order fell by about {k} ({order0} to {want})"
            );
            let dl = draw(&s, &v);
            assert_eq!(
                finest(&dl, who),
                top,
                "x{} wider: survey {who} keeps its finest ready tile (wanted order {want})",
                1 << k
            );
            // no double light: an overlay tile coarser than a ready finer one over the same place is not drawn
            for a in dl.tiles.iter().filter(|t| t.key.0 == 2) {
                assert!(
                    !dl.tiles.iter().any(|b| b.key.0 == 2
                        && b.key.1 > a.key.1
                        && (b.key.2 as u64 >> (2 * (b.key.1 - a.key.1))) as u32 == a.key.2),
                    "{:?} is covered by a finer overlay tile",
                    a.key
                );
            }
            // and the whole screen is still covered
            assert_eq!(uncovered(&s, &v).0, 0, "x{} wider: a gap", 1 << k);
        }
        // far enough out, the very fine tiles go (a tile many times smaller than a pixel is not worth drawing)
        let v = wide_view(1000.0, 600.0, 0.6 * 64.0, M31.0, M31.1);
        assert!(finest(&draw(&s, &v), who) < top);
    }
}

#[test]
fn a_survey_that_starts_finer_than_the_field_wants_is_kept_a_step_or_two_and_dropped_beyond() {
    // the online colour survey starts at order 5: a field one or two orders coarser still shows what is loaded, a far coarser one asks nothing
    let mut s = scene(9, 2);
    s.surveys.push(Survey {
        id: 1,
        order_min: 6,
        order_max: 9,
        tile_w: 64,
        overlay: false,
    });
    let v0 = wide_view(1000.0, 600.0, 0.6, M31.0, M31.1);
    for o in 6..=8 {
        for p in hips::visible(&v0, o, 16) {
            s.tiles_ready.insert((1, o as u8, p), 1.0);
        }
    }
    for k in 0..=2 {
        let v = wide_view(1000.0, 600.0, 0.6 * 2f64.powi(k), M31.0, M31.1);
        assert_eq!(finest(&draw(&s, &v), 1), 8, "x{} wider", 1 << k);
    }
    let far = wide_view(1000.0, 600.0, 90.0, M31.0, M31.1);
    assert_eq!(
        finest(&draw(&s, &far), 1),
        0,
        "a far coarser field draws none of it"
    );
    assert!(
        hips::missing(&s, &far, 48).iter().all(|k| k.0 != 1),
        "and asks for none of it"
    );
}

#[test]
fn a_survey_that_starts_one_order_finer_than_the_field_wants_still_asks_for_its_first_order() {
    let mut s = scene(9, 2);
    s.surveys.push(Survey {
        id: 1,
        order_min: 6,
        order_max: 9,
        tile_w: 64,
        overlay: false,
    });
    let ask = |ideal: i32| {
        // a field whose ideal order for this survey is `ideal`
        let mut fov = 80.0;
        loop {
            let v = wide_view(1000.0, 600.0, fov, M31.0, M31.1);
            if ideal_order(&v, 64) == ideal {
                return hips::missing(&s, &v, 400).iter().any(|k| k.0 == 1);
            }
            fov *= 0.97;
            assert!(fov > 0.001, "no field has ideal order {ideal}");
        }
    };
    assert!(ask(6), "the first order is wanted exactly");
    assert!(
        ask(5),
        "one order coarser still asks for it: the picture stays sharp past the edge"
    );
    assert!(!ask(4), "two orders coarser asks nothing");
}

#[test]
fn the_hosts_imagery_fade_thins_the_imagery_by_field_and_is_off_by_default() {
    let s = scene(5, 5);
    let opacity_at = |fade: Option<(f64, f64)>, fov: f64| -> Option<f64> {
        let mut v = view(fov);
        v.imagery_fade = fade;
        hips::build(&s, &v).first().map(|t| t.tone.opacity)
    };
    // by default nothing changes at any field
    for fov in [120.0, 90.0, 60.0, 40.0, 10.0] {
        assert_eq!(opacity_at(None, fov), Some(1.0), "no fade at {fov}");
    }
    // full at the narrow end and narrower, gone (and not drawn at all) at the wide end and wider, eased between
    let f = Some((90.0, 40.0));
    assert_eq!(opacity_at(f, 40.0), Some(1.0));
    assert_eq!(opacity_at(f, 20.0), Some(1.0));
    assert_eq!(opacity_at(f, 90.0), None);
    assert_eq!(opacity_at(f, 150.0), None);
    let mut last = 1.0;
    for fov in [45.0, 55.0, 60.0, 70.0, 80.0, 89.0] {
        let o = opacity_at(f, fov).expect("still drawn inside the range");
        assert!(o < last && o > 0.0, "{fov}: {o} after {last}");
        last = o;
    }
    // 60 degrees: smoothstep of 0.6 = 0.648
    assert!((opacity_at(f, 60.0).unwrap() - 0.648).abs() < 1e-9);
}
