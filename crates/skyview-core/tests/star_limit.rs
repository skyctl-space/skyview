//! The star limit follows the field of view: the curve (`auto_mag_limit`), the host's density shift (`star_offset`), the label
//! rule, and what a draw list holds at wide and narrow fields. The real-pack counts run only when `SKYVIEW_PACK` names a pack folder.
use skyview_core::*;

fn tw(s: &str, px: f64) -> f64 {
    0.6 * px * s.chars().count() as f64
}
fn drawn(scene: &Scene, fov: f64, offset: f64) -> DrawList {
    let mut v = View::new(900.0, 600.0);
    v.set_fov_deg(fov);
    v.star_offset = offset;
    build_draw_list(scene, &v, &Theme::default(), &tw)
}

#[test]
fn the_limit_never_falls_as_the_field_narrows() {
    let mut prev = f64::NEG_INFINITY;
    let mut f = 200.0;
    while f > 0.05 {
        let m = auto_mag_limit(f, 0.0);
        assert!(m >= prev - 1e-12, "fov {f}: {m} < {prev}");
        prev = m;
        f *= 0.97;
    }
}

#[test]
fn the_limit_is_continuous_without_jumps() {
    let mut f = 175.0;
    while f > 0.5 {
        let (a, b) = (auto_mag_limit(f, 0.0), auto_mag_limit(f * 0.995, 0.0));
        assert!((a - b).abs() < 0.05, "a jump near {f} degrees: {a} to {b}");
        f *= 0.995;
    }
}

#[test]
fn the_limits_at_the_ends_and_at_the_anchors() {
    assert_eq!(auto_mag_limit(180.0, 0.0), 4.3);
    assert_eq!(
        auto_mag_limit(500.0, 0.0),
        4.3,
        "wider than the widest is the widest"
    );
    assert!((4.0..=5.0).contains(&auto_mag_limit(120.0, 0.0)));
    assert!((4.5..=5.0).contains(&auto_mag_limit(90.0, 0.0)));
    assert!((auto_mag_limit(20.0, 0.0) - 6.6).abs() < 1e-9);
    assert_eq!(auto_mag_limit(1.0, 0.0), 12.0);
    assert_eq!(
        auto_mag_limit(0.01, 0.0),
        12.0,
        "narrower than the narrowest is the deepest"
    );
    assert!(auto_mag_limit(f64::NAN, 0.0).is_finite());
}

#[test]
fn the_offset_shifts_the_curve_by_a_fixed_amount_and_is_bounded() {
    for f in [170.0, 90.0, 30.0, 8.0, 1.0] {
        let m = auto_mag_limit(f, 0.0);
        assert!((auto_mag_limit(f, 1.0) - (m + 1.0)).abs() < 1e-12);
        assert!((auto_mag_limit(f, -1.0) - (m - 1.0)).abs() < 1e-12);
    }
    assert_eq!(
        auto_mag_limit(90.0, 50.0),
        auto_mag_limit(90.0, STAR_OFFSET_RANGE)
    );
    assert_eq!(auto_mag_limit(90.0, f64::NAN), auto_mag_limit(90.0, 0.0));
}

#[test]
fn a_host_limit_wins_over_the_curve_and_the_offset() {
    let mut v = View::new(900.0, 600.0);
    v.set_fov_deg(120.0);
    v.star_offset = 2.0;
    v.mag_limit = Some(7.0);
    assert_eq!(v.effective_mag_limit(), 7.0);
    assert!(v.label_mag_limit().is_infinite());
    v.mag_limit = None;
    assert!((v.effective_mag_limit() - (auto_mag_limit(120.0, 0.0) + 2.0)).abs() < 1e-9);
    assert!((v.label_mag_limit() - (v.effective_mag_limit() - LABEL_MARGIN_MAG)).abs() < 1e-12);
}

#[test]
fn a_wide_field_draws_few_bright_stars_and_more_density_draws_more() {
    let s = Scene::synthetic();
    let wide = drawn(&s, 90.0, 0.0);
    let lim = auto_mag_limit(90.0, 0.0);
    assert!(!wide.stars.is_empty(), "the wide field draws stars");
    assert!(
        wide.stars.len() < 1500,
        "{} stars at 90 degrees",
        wide.stars.len()
    );
    let faintest = wide
        .stars
        .iter()
        .map(|d| s.mag[(0..s.len()).find(|&i| s.ids[i] == d.id).unwrap()])
        .fold(f64::MIN, f64::max);
    assert!(
        faintest <= lim + 1e-9,
        "a star of magnitude {faintest} over the limit {lim}"
    );
    let (few, more) = (drawn(&s, 90.0, -1.0), drawn(&s, 90.0, 1.0));
    assert!(few.stars.len() < wide.stars.len() && wide.stars.len() < more.stars.len());
    assert!(
        more.stars.len() < 6000,
        "the density stays under the budget: {}",
        more.stars.len()
    );
}

#[test]
fn zooming_in_adds_stars_per_square_degree_but_the_picture_stays_bounded() {
    let s = Scene::synthetic();
    let (a, b, c) = (
        drawn(&s, 120.0, 0.0),
        drawn(&s, 30.0, 0.0),
        drawn(&s, 5.0, 0.0),
    );
    // faint stars come in as the field narrows: the faintest drawn star gets fainter
    let faintest = |dl: &DrawList| {
        dl.stars
            .iter()
            .map(|d| s.mag[(0..s.len()).find(|&i| s.ids[i] == d.id).unwrap()])
            .fold(f64::MIN, f64::max)
    };
    assert!(faintest(&a) < faintest(&b) && faintest(&b) < faintest(&c));
    for dl in [&a, &b, &c] {
        assert!(dl.stars.len() < 3000);
    }
}

#[test]
fn star_names_thin_out_when_the_field_is_wide() {
    let s = Scene::synthetic();
    let labels = |fov: f64| {
        let mut v = View::new(900.0, 600.0);
        v.set_fov_deg(fov);
        build_draw_list(&s, &v, &Theme::default(), &tw).labels.len()
    };
    let named = s.label_stars.len();
    assert!(named > 0);
    // a label only for a star at least LABEL_MARGIN_MAG brighter than the limit
    let mut v = View::new(900.0, 600.0);
    v.set_fov_deg(170.0);
    let cut = v.label_mag_limit();
    let allowed = s.label_stars.iter().filter(|&&i| s.mag[i] <= cut).count();
    assert!(
        labels(170.0) <= allowed + 40,
        "{} labels, {allowed} names allowed",
        labels(170.0)
    );
}

/// The counts the owner's complaint is about, from the real pack (a Pi's pack): at 90 and 170 degrees a few hundred stars.
#[test]
fn the_real_pack_at_wide_fields() {
    use skyview_core::packfmt::PackReader;
    let Ok(dir) = std::env::var("SKYVIEW_PACK") else {
        eprintln!("SKYVIEW_PACK is not set: skipped");
        return;
    };
    let mut r = PackReader::new();
    let req = r
        .feed_manifest(&std::fs::read(format!("{dir}/manifest.json")).unwrap())
        .unwrap();
    for f in req.iter().filter(|f| !f.optional) {
        if let Ok(b) = std::fs::read(format!("{dir}/{}", f.path)) {
            r.feed_file(&f.path, &b).unwrap();
        }
    }
    let s = Scene::from_sky(r.sky());
    for (fov, lo, hi) in [(170.0, 150, 700), (90.0, 120, 600), (20.0, 50, 600)] {
        for (ra, dec) in [(83.8f64, -2.0f64), (266.0, -29.0)] {
            let mut v = View::new(900.0, 600.0);
            v.set_fov_deg(fov);
            v.ra0 = ra.to_radians();
            v.dec0 = dec.to_radians();
            let n = build_draw_list(&s, &v, &Theme::default(), &tw).stars.len();
            assert!(
                (lo..=hi).contains(&n),
                "{n} stars at {fov} degrees toward {ra},{dec}"
            );
        }
    }
}
