//! The horizon view (ADR 0013): the ground stays level. The centre is an altitude and an azimuth, "up" is the zenith, a drag
//! turns the azimuth (horizontally) and changes the altitude (vertically), the altitude is held between ALT_MIN and ALT_MAX.
use proptest::prelude::*;
use skyview_core::*;
use std::f64::consts::PI;

fn site() -> (f64, f64) {
    (40f64.to_radians(), 100f64.to_radians())
}
fn horizon_view(az: f64, alt: f64, fov: f64, lat: f64, lst: f64) -> View {
    let mut v = View::new(400.0, 300.0);
    v.frame = Frame::Horizon { lat, lst };
    v.set_centre_altaz(alt.to_radians(), az.to_radians(), lat, lst);
    v.set_fov_deg(fov);
    v
}

#[test]
fn the_centre_round_trips_through_altitude_azimuth_and_fov() {
    let (lat, lst) = site();
    for (az, alt, fov) in [
        (0.0, 0.0, 60.0),
        (123.4, 45.6, 10.0),
        (359.9, -9.0, 150.0),
        (270.0, 80.0, 0.5),
    ] {
        let v = horizon_view(az, alt, fov, lat, lst);
        let (a, z) = v.centre_altaz(lat, lst);
        assert!(
            (a.to_degrees() - alt).abs() < 1e-9,
            "alt {alt}: {}",
            a.to_degrees()
        );
        let dz = (z.to_degrees() - az + 180.0).rem_euclid(360.0) - 180.0;
        assert!(dz.abs() < 1e-9, "az {az}: {}", z.to_degrees());
        assert!((v.fov_deg() - fov).abs() < 1e-9);
        // the centre of the screen is the centre
        let (ra, dec) = altaz_to_eq(alt.to_radians(), az.to_radians(), lat, lst);
        let p = v.project(ra, dec).unwrap();
        assert!((p.0 - 200.0).hypot(p.1 - 150.0) < 1e-6, "{p:?}");
    }
}

#[test]
fn the_altitude_is_held_between_the_limits_and_the_azimuth_turns_at_the_zenith() {
    let (lat, lst) = site();
    let mut v = horizon_view(180.0, 30.0, 60.0, lat, lst);
    // drag far down the screen: the view looks up and stops short of the zenith
    for _ in 0..40 {
        let a = v.unproject(200.0, 150.0);
        v.drag_to(a, 200.0, 290.0);
    }
    let (alt, _) = v.centre_altaz(lat, lst);
    assert!((alt - ALT_MAX).abs() < 1e-9, "alt {}", alt.to_degrees());
    // at the zenith a horizontal drag still turns the azimuth
    let (_, az0) = v.centre_altaz(lat, lst);
    let a = v.unproject(300.0, 150.0);
    v.drag_to(a, 100.0, 150.0);
    let (alt1, az1) = v.centre_altaz(lat, lst);
    assert!(alt1 <= ALT_MAX + 1e-12);
    assert!(
        ((az1 - az0 + PI).rem_euclid(2.0 * PI) - PI).abs() > 0.5,
        "azimuth {az0} -> {az1}"
    );
    assert!(v.roll_deg(lat, lst).abs() < 1e-6);
    // and far up the screen: the view looks down, to ALT_MIN
    for _ in 0..40 {
        let a = v.unproject(200.0, 150.0);
        v.drag_to(a, 200.0, 10.0);
    }
    let (alt, _) = v.centre_altaz(lat, lst);
    assert!((alt - ALT_MIN).abs() < 1e-9, "alt {}", alt.to_degrees());
}

#[test]
fn a_horizontal_drag_changes_only_the_azimuth_and_a_vertical_one_only_the_altitude() {
    let (lat, lst) = site();
    let mut v = horizon_view(200.0, 25.0, 60.0, lat, lst);
    let (a0, z0) = v.centre_altaz(lat, lst);
    let p = v.unproject(200.0, 150.0);
    v.drag_to(p, 140.0, 150.0); // the sky follows the finger to the left: the view turns right (azimuth grows... for facing south)
    let (a1, z1) = v.centre_altaz(lat, lst);
    assert!(
        ((z1 - z0).abs() > 0.05) && (a1 - a0).abs() < 0.02,
        "alt {a0} -> {a1}, az {z0} -> {z1}"
    );
    let p = v.unproject(200.0, 150.0);
    v.drag_to(p, 200.0, 200.0);
    let (a2, z2) = v.centre_altaz(lat, lst);
    assert!(
        a2 > a1 + 0.05 && (z2 - z1).abs() < 1e-6,
        "alt {a1} -> {a2}, az {z1} -> {z2}"
    );
}

#[test]
fn switching_the_frame_keeps_the_place_and_the_sky_fixed_view_is_untouched() {
    let (lat, lst) = site();
    let mut v = View::new(400.0, 300.0);
    v.ra0 = 2.0;
    v.dec0 = 0.5;
    let before = v.clone();
    v.set_frame(Frame::Horizon { lat, lst });
    let (ra, dec) = v.centre_eq();
    assert!((ra - 2.0).abs() < 1e-9 && (dec - 0.5).abs() < 1e-9);
    v.set_frame(Frame::Equatorial);
    assert!((v.ra0 - before.ra0).abs() < 1e-9 && (v.dec0 - before.dec0).abs() < 1e-9);
    let (a, b) = (
        v.project(2.1, 0.4).unwrap(),
        before.project(2.1, 0.4).unwrap(),
    );
    assert!((a.0 - b.0).hypot(a.1 - b.1) < 1e-9);
}

#[test]
fn a_sky_fixed_view_rolls_and_a_horizon_view_does_not() {
    let (lat, lst) = site();
    let mut v = View::new(400.0, 300.0);
    let (ra, dec) = altaz_to_eq(30f64.to_radians(), 60f64.to_radians(), lat, lst);
    v.ra0 = ra;
    v.dec0 = dec;
    assert!(v.roll_deg(lat, lst).abs() > 5.0, "{}", v.roll_deg(lat, lst));
    v.set_frame(Frame::Horizon { lat, lst });
    assert!(v.roll_deg(lat, lst).abs() < 1e-6);
}

#[test]
fn the_site_moving_on_keeps_the_azimuth_and_altitude() {
    let (lat, lst) = site();
    let mut v = horizon_view(210.0, 33.0, 40.0, lat, lst);
    v.set_site(lat, lst + 0.3);
    let (a, z) = v.centre_altaz(lat, lst + 0.3);
    assert!((a.to_degrees() - 33.0).abs() < 1e-9 && (z.to_degrees() - 210.0).abs() < 1e-9);
}

#[derive(Debug, Clone)]
enum Move {
    Drag(f64, f64, f64, f64),
    Zoom(f64, f64, f64),
}
fn moves() -> impl Strategy<Value = Vec<Move>> {
    prop::collection::vec(
        prop_oneof![
            (0.0..400.0f64, 0.0..300.0f64, 0.0..400.0f64, 0.0..300.0f64)
                .prop_map(|(a, b, c, d)| Move::Drag(a, b, c, d)),
            (0.5..2.0f64, 0.0..400.0f64, 0.0..300.0f64).prop_map(|(f, x, y)| Move::Zoom(f, x, y)),
        ],
        1..25,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]
    // after any sequence of drags and zooms the horizon is level: the zenith stays straight up at the centre
    #[test]
    fn the_horizon_stays_level(az in 0.0..360.0f64, alt in -10.0..89.0f64, fov in 5.0..120.0f64, lat in -80.0..80.0f64, lst in 0.0..360.0f64, ms in moves()) {
        let (lat, lst) = (lat.to_radians(), lst.to_radians());
        let mut v = horizon_view(az, alt, fov, lat, lst);
        for m in ms {
            match m {
                Move::Drag(x0, y0, x1, y1) => { let a = v.unproject(x0, y0); v.drag_to(a, x1, y1); }
                Move::Zoom(f, x, y) => v.zoom_at(f, x, y),
            }
            let r = v.roll_deg(lat, lst);
            prop_assert!(r.abs() < 1e-9, "roll {r}");
            let (a, _) = v.centre_altaz(lat, lst);
            prop_assert!((ALT_MIN - 1e-12..=ALT_MAX + 1e-12).contains(&a));
        }
    }

    // the point under the finger stays under it (for small moves, away from the altitude limits)
    #[test]
    fn the_grabbed_point_stays_under_the_cursor(az in 0.0..360.0f64, alt in 5.0..60.0f64, fov in 20.0..100.0f64, lat in -80.0..80.0f64, lst in 0.0..360.0f64,
        x in 100.0..300.0f64, y in 80.0..220.0f64, dx in -20.0..20.0f64, dy in -20.0..20.0f64) {
        let (lat, lst) = (lat.to_radians(), lst.to_radians());
        let mut v = horizon_view(az, alt, fov, lat, lst);
        let anchor = v.unproject(x, y);
        // near the zenith no altitude and azimuth keep a sideways move under the finger (the zenith must stay up): not a promise
        prop_assume!(skyview_core::landscape::eq_to_altaz(anchor.0, anchor.1, lat, lst).0 < 65f64.to_radians());
        v.drag_to(anchor, x + dx, y + dy);
        let p = v.project(anchor.0, anchor.1).unwrap();
        prop_assert!((p.0 - (x + dx)).hypot(p.1 - (y + dy)) < 2e-3, "{p:?} vs {}, {}", x + dx, y + dy);
    }

    // project and unproject are inverses in a horizon view
    #[test]
    fn project_and_unproject_are_inverses(az in 0.0..360.0f64, alt in -10.0..89.0f64, fov in 5.0..140.0f64, x in 0.0..400.0f64, y in 0.0..300.0f64) {
        let (lat, lst) = site();
        let v = horizon_view(az, alt, fov, lat, lst);
        let (ra, dec) = v.unproject(x, y);
        let p = v.project(ra, dec).unwrap();
        prop_assert!((p.0 - x).hypot(p.1 - y) < 1e-6, "{p:?}");
    }
}

// ---- ADR 0020: the ground is always level; time moves the sky, never the ground ----

#[test]
fn the_view_can_look_below_the_horizon_down_to_the_nadir_and_the_zenith_stays_up() {
    let (lat, lst) = site();
    // looking at an object 60 degrees below the horizon is possible (it used to stop at -10)
    let mut v = horizon_view(200.0, -60.0, 50.0, lat, lst);
    let (alt, _) = v.centre_altaz(lat, lst);
    assert!(
        (alt.to_degrees() + 60.0).abs() < 1e-9,
        "alt {}",
        alt.to_degrees()
    );
    assert!(v.roll_deg(lat, lst).abs() < 1e-6);
    // drag far up the screen: the view looks down and stops short of the nadir, never over it
    for _ in 0..60 {
        let a = v.unproject(200.0, 150.0);
        v.drag_to(a, 200.0, 5.0);
        assert!(v.roll_deg(lat, lst).abs() < 1e-6);
    }
    let (alt, _) = v.centre_altaz(lat, lst);
    assert!(
        alt >= ALT_MIN - 1e-12 && alt < -80f64.to_radians(),
        "alt {}",
        alt.to_degrees()
    );
    // sideways at the nadir still turns the azimuth around the vertical
    let (_, az0) = v.centre_altaz(lat, lst);
    let a = v.unproject(300.0, 150.0);
    v.drag_to(a, 100.0, 150.0);
    let (_, az1) = v.centre_altaz(lat, lst);
    assert!(((az1 - az0 + PI).rem_euclid(2.0 * PI) - PI).abs() > 0.3);
    assert!(v.roll_deg(lat, lst).abs() < 1e-6);
}

proptest! {
    #[test]
    fn zenith_stays_up_for_any_pan_and_tilt_including_below_the_horizon(az in 0.0..360.0f64, alt in -89.0..89.0f64, fov in 5.0..120.0f64, lat in -80.0..80.0f64, lst in 0.0..360.0f64,
            drags in prop::collection::vec((0.0..400.0f64, 0.0..300.0f64, 0.0..400.0f64, 0.0..300.0f64), 1..20)) {
        let (lat, lst) = (lat.to_radians(), lst.to_radians());
        let mut v = horizon_view(az, alt, fov, lat, lst);
        for (x, y, tx, ty) in drags {
            let a = v.unproject(x, y);
            v.drag_to(a, tx, ty);
            prop_assert!(v.roll_deg(lat, lst).abs() < 1e-6);
            let (alt, _) = v.centre_altaz(lat, lst);
            prop_assert!((ALT_MIN - 1e-12..=ALT_MAX + 1e-12).contains(&alt));
        }
    }
}

#[test]
fn a_time_step_moves_the_objects_and_not_the_horizon() {
    let (lat, lst) = site();
    let mut v = horizon_view(150.0, 20.0, 60.0, lat, lst);
    // a star, and a point on the horizon (alt 0, az 160) that is on screen
    let (sra, sdec) = (lst + 0.1, 0.2);
    let star0 = v.project(sra, sdec).unwrap();
    let (hra, hdec) = altaz_to_eq(0.0, 160f64.to_radians(), lat, lst);
    let hor0 = v.project(hra, hdec).unwrap();
    // a quarter of an hour passes: the sidereal time advances by 3.76 degrees
    let lst2 = lst + 3.76f64.to_radians();
    v.set_site(lat, lst2);
    let star1 = v.project(sra, sdec).unwrap();
    let (hra2, hdec2) = altaz_to_eq(0.0, 160f64.to_radians(), lat, lst2);
    let hor1 = v.project(hra2, hdec2).unwrap();
    assert!(
        (hor1.0 - hor0.0).hypot(hor1.1 - hor0.1) < 1e-6,
        "the horizon moved: {hor0:?} -> {hor1:?}"
    );
    assert!(
        (star1.0 - star0.0).hypot(star1.1 - star0.1) > 5.0,
        "the star did not move: {star0:?} -> {star1:?}"
    );
    // and the centre keeps its altitude and azimuth
    let (alt, az) = v.centre_altaz(lat, lst2);
    assert!((alt.to_degrees() - 20.0).abs() < 1e-9 && (az.to_degrees() - 150.0).abs() < 1e-9);
}
