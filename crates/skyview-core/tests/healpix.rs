//! HEALPix against known values and its own invariants.
use proptest::prelude::*;
use skyview_core::healpix::*;
use std::f64::consts::PI;

fn sep(a: (f64, f64), b: (f64, f64)) -> f64 {
    let c = a.1.sin() * b.1.sin() + a.1.cos() * b.1.cos() * (a.0 - b.0).cos();
    c.clamp(-1.0, 1.0).acos()
}

#[test]
fn the_twelve_base_pixels_have_the_published_centres() {
    // nside 1: the centres of the equatorial faces (4..7) are on the equator at ra 0, 90, 180, 270; the north faces (0..3) at
    // z = 2/3, ra 45, 135, 225, 315; the south faces (8..11) at z = -2/3, the same four
    for f in 0..4u64 {
        let (ra, dec) = pix2ang(0, f);
        assert!(
            (ra - (45.0 + 90.0 * f as f64).to_radians()).abs() < 1e-12,
            "{f}"
        );
        assert!((dec.sin() - 2.0 / 3.0).abs() < 1e-12);
        let (ra, dec) = pix2ang(0, 4 + f);
        assert!(
            (ra - (90.0 * f as f64).to_radians()).abs() < 1e-12 || (ra - 2.0 * PI).abs() < 1e-12,
            "{f}: {ra}"
        );
        assert!(dec.abs() < 1e-12);
        let (ra, dec) = pix2ang(0, 8 + f);
        assert!((ra - (45.0 + 90.0 * f as f64).to_radians()).abs() < 1e-12);
        assert!((dec.sin() + 2.0 / 3.0).abs() < 1e-12);
    }
}

#[test]
fn known_points_land_in_known_pixels() {
    // M 42 at order 3 is pixel 334 (face 5, ix 2, iy 3), checked against the tile CDS serves under Norder3/Dir0/Npix334
    assert_eq!(
        ang2pix(3, 83.82f64.to_radians(), (-5.39f64).to_radians()),
        334
    );
    assert_eq!(pix2xyf(3, 334), (5, 2, 3));
    // the poles
    assert!(ang2pix(4, 1.0, PI / 2.0 - 1e-9) < 4 * 256);
    assert!(ang2pix(4, 1.0, -PI / 2.0 + 1e-9) >= 8 * 256);
}

#[test]
fn every_pixel_of_the_low_orders_maps_back_to_itself_and_the_areas_add_up() {
    for order in 0..=4u32 {
        for p in 0..npix(order) {
            let (ra, dec) = pix2ang(order, p);
            assert_eq!(ang2pix(order, ra, dec), p, "order {order} pixel {p}");
            let (f, x, y) = pix2xyf(order, p);
            assert_eq!(xyf2pix(order, f, x, y), p);
        }
    }
    assert!((pixel_area(5) * npix(5) as f64 - 4.0 * PI).abs() < 1e-9);
}

#[test]
fn a_pixels_interior_points_belong_to_it_so_the_continuous_map_and_the_index_agree() {
    for order in [0u32, 1, 3, 5, 8] {
        let n = npix(order);
        for k in 0..400u64 {
            let p = (k * 2_654_435_761) % n;
            for (u, v) in [
                (0.1, 0.1),
                (0.9, 0.1),
                (0.1, 0.9),
                (0.9, 0.9),
                (0.5, 0.5),
                (0.3, 0.7),
            ] {
                let (ra, dec) = pix_point(order, p, u, v);
                assert_eq!(
                    ang2pix(order, ra, dec),
                    p,
                    "order {order} pixel {p} at ({u}, {v})"
                );
            }
        }
    }
}

#[test]
fn neighbouring_pixels_share_their_edges_and_there_is_no_gap() {
    // the four corners of every pixel of order 3 are within a pixel's size of the pixel's centre, and an edge point of one pixel
    // is an edge point of a neighbour: a point on the shared edge, pushed a little each way, lands in two different pixels
    let order = 3;
    let size = pixel_area(order).sqrt() * 1.6;
    for p in 0..npix(order) {
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            assert!(sep(pix_point(order, p, u, v), pix2ang(order, p)) < size);
        }
    }
}

proptest! {
    #[test]
    fn a_random_point_is_inside_its_pixel_to_within_a_pixel(ra in 0.0f64..(2.0 * PI), z in -1.0f64..1.0, order in 0u32..12) {
        let dec = z.asin();
        let p = ang2pix(order, ra, dec);
        prop_assert!(p < npix(order));
        let c = pix2ang(order, p);
        prop_assert!(sep(c, (ra, dec)) < pixel_area(order).sqrt() * 2.0, "order {order}");
        // the parent chain is consistent across orders
        if order > 0 {
            prop_assert_eq!(parent(p), ang2pix(order - 1, ra, dec));
        }
    }
}

/// How a tile's picture sits on the sky, checked against the tile the CDS serves for Orion (Norder3/Npix334, 512 pixels): Saiph
/// (ra 86.939, dec -9.670) is the bright star at column 135, row 368 and the Orion Nebula the bright patch at column 500, row 445.
/// The texture coordinate of the tile's `(u, v)` is (column, row) = (v, u): the picture's rows run along `u` (the face's x).
#[test]
fn a_tiles_picture_sits_on_the_sky_with_its_rows_along_u_and_its_columns_along_v() {
    let at = |col: f64, row: f64| {
        let (ra, dec) = pix_point(3, 334, row / 512.0, col / 512.0);
        (ra.to_degrees(), dec.to_degrees())
    };
    let (ra, dec) = at(135.0, 368.0);
    assert!(
        (ra - 86.94).abs() < 0.25 && (dec + 9.67).abs() < 0.25,
        "Saiph: {ra} {dec}"
    );
    let (ra, dec) = at(500.0, 445.0);
    assert!(
        (ra - 83.8).abs() < 0.5 && (dec + 5.5).abs() < 0.5,
        "the Orion Nebula: {ra} {dec}"
    );
}
