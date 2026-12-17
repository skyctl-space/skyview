//! Satellites and comets: the Kepler solver, the two-body positions, the magnitude formula, the tail, the frames of a satellite seen
//! from the ground, and the layers' ids, labels, hit targets, selection and theme colours.
use skyview_core::comets::*;
use skyview_core::ephemeris::{self, Place};
use skyview_core::satellites::*;
use skyview_core::*;
use std::f64::consts::PI;

fn tw(s: &str, px: f64) -> f64 {
    0.6 * px * s.chars().count() as f64
}
fn comet(q: f64, e: f64) -> CometElements {
    CometElements {
        designation: "T".into(),
        name: String::new(),
        epoch_jd: 2_461_000.5,
        perihelion_jd: 2_461_000.5,
        q_au: q,
        e,
        incl_deg: 0.0,
        node_deg: 0.0,
        peri_deg: 0.0,
        h_mag: 7.0,
        k: 10.0,
    }
}
fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

#[test]
fn keplers_equation_is_solved_to_machine_precision_for_every_eccentricity() {
    for e in [0.0, 0.1, 0.5, 0.9, 0.99, 0.9999, 0.999_999_9, 0.999_999_99] {
        for k in -40..=40 {
            let m = k as f64 / 40.0 * PI;
            let ea = solve_kepler(m, e);
            assert!(
                (ea - e * ea.sin() - m).abs() < 1e-12,
                "e={e} M={m}: residual {}",
                ea - e * ea.sin() - m
            );
        }
    }
}

#[test]
fn at_perihelion_the_comet_is_at_q_and_half_a_period_later_at_aphelion() {
    let mut c = comet(1.0, 0.5);
    let p = c.heliocentric(c.perihelion_jd).unwrap();
    assert!((p[0] - 1.0).abs() < 1e-12 && p[1].abs() < 1e-12 && p[2].abs() < 1e-12);
    let a: f64 = 1.0 / (1.0 - 0.5);
    let period = 2.0 * PI / (0.017_202_098_95 / a.powf(1.5));
    let ap = c.heliocentric(c.perihelion_jd + period / 2.0).unwrap();
    assert!(
        (ap[0] + a * 1.5).abs() < 1e-9 && ap[1].abs() < 1e-9,
        "{ap:?}"
    );
    // the argument of perihelion turns the orbit in its plane; the node and the inclination turn the plane
    c.peri_deg = 90.0;
    let p = c.heliocentric(c.perihelion_jd).unwrap();
    assert!(p[0].abs() < 1e-12 && (p[1].hypot(p[2]) - 1.0).abs() < 1e-12);
    c.incl_deg = 90.0;
    c.peri_deg = 0.0;
    c.node_deg = 90.0;
    let p = c.heliocentric(c.perihelion_jd + 20.0).unwrap();
    assert!((norm(p) - c.q_au).abs() > 0.0 && p.iter().all(|x| x.is_finite()));
}

#[test]
fn the_motion_obeys_the_energy_integral_on_an_ellipse_and_a_parabola() {
    // vis-viva by a finite difference: v^2 = k^2 (2/r - 1/a); for a parabola 1/a is 0
    for (q, e) in [
        (0.5, 0.0),
        (1.0, 0.3),
        (0.9, 0.95),
        (1.2, 0.999),
        (0.8, 1.0),
        (3.0, 1.0),
    ] {
        let c = comet(q, e);
        let inv_a = if e < 1.0 { (1.0 - e) / q } else { 0.0 };
        for dt in [-300.0, -40.0, 5.0, 60.0, 400.0] {
            let jd = c.perihelion_jd + dt;
            let (p0, p1) = (
                c.heliocentric(jd - 0.05).unwrap(),
                c.heliocentric(jd + 0.05).unwrap(),
            );
            let mid = c.heliocentric(jd).unwrap();
            let v = [
                (p1[0] - p0[0]) / 0.1,
                (p1[1] - p0[1]) / 0.1,
                (p1[2] - p0[2]) / 0.1,
            ];
            let expect = 0.017_202_098_95f64.powi(2) * (2.0 / norm(mid) - inv_a);
            assert!(
                (norm(v).powi(2) - expect).abs() < 2e-6 * expect.max(1e-6) + 1e-9,
                "q={q} e={e} dt={dt}: {} against {expect}",
                norm(v).powi(2)
            );
        }
    }
}

#[test]
fn a_parabola_joins_a_near_parabolic_ellipse_without_a_jump() {
    let (par, ell) = (comet(1.0, 1.0), comet(1.0, 1.0 - 1e-6));
    for dt in [-100.0, -10.0, 3.0, 50.0] {
        let (a, b) = (
            par.heliocentric(par.perihelion_jd + dt).unwrap(),
            ell.heliocentric(ell.perihelion_jd + dt).unwrap(),
        );
        assert!(
            norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]]) < 1e-4 * norm(a),
            "dt={dt}"
        );
    }
    // the edge of the tolerance, both sides of e = 1 - 1e-8: the same place
    let (a, b) = (
        comet(1.0, 1.0 - 2e-8).heliocentric(2_461_050.5).unwrap(),
        comet(1.0, 1.0 - 5e-9).heliocentric(2_461_050.5).unwrap(),
    );
    assert!(norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]]) < 1e-5);
}

#[test]
fn a_hyperbola_is_refused_with_its_reason_and_counted() {
    let j = |e: f64| {
        format!(
            r#"{{"designation":"H{e}","epoch_jd":2461000.5,"perihelion_jd":2461010.5,"q_au":1.2,"e":{e},"incl_deg":40,"node_deg":10,"peri_deg":20,"h_mag":8}}"#
        )
    };
    let (v, r) = parse_comets(&format!("[{},{},{}]", j(0.9), j(1.0003), j(1.0))).unwrap();
    assert_eq!((v.len(), r.accepted, r.skipped_hyperbolic), (2, 2, 1));
    assert!(
        comet(1.0, 1.5).heliocentric(2_461_000.5).is_none(),
        "the position of a hyperbola is not computed"
    );
}

#[test]
fn the_magnitude_is_h_plus_five_log_delta_plus_k_log_r() {
    assert_eq!(total_magnitude(7.0, 10.0, 1.0, 1.0), 7.0);
    assert!((total_magnitude(7.0, 10.0, 1.0, 10.0) - 12.0).abs() < 1e-12);
    assert!((total_magnitude(7.0, 10.0, 10.0, 1.0) - 17.0).abs() < 1e-12);
    assert!(
        (total_magnitude(5.0, 5.0, 2.0, 0.5) - (5.0 + 5.0 * 0.5f64.log10() + 5.0 * 2.0f64.log10()))
            .abs()
            < 1e-12
    );
    // and the state carries exactly this number for its own distances
    let c = comet(0.9, 0.97);
    let s = c.state(2_461_030.5).unwrap();
    assert!((s.mag - total_magnitude(c.h_mag, c.k, s.r_au, s.delta_au)).abs() < 1e-12);
}

#[test]
fn the_tail_marker_lies_on_the_great_circle_from_the_sun_through_the_comet_and_beyond() {
    let c = comet(0.9, 0.97);
    for dt in [-60.0, -5.0, 10.0, 90.0] {
        let jd = c.perihelion_jd + dt;
        let s = c.state(jd).unwrap();
        let jde = jd + ephemeris::delta_t_seconds(jd) / 86400.0;
        let sun = ephemeris::sun_vector(jde);
        let unit = |ra: f64, dec: f64| {
            [
                dec.to_radians().cos() * ra.to_radians().cos(),
                dec.to_radians().cos() * ra.to_radians().sin(),
                dec.to_radians().sin(),
            ]
        };
        let (d, t, u) = (
            unit(s.ra_deg, s.dec_deg),
            unit(s.tail_ra_deg.unwrap(), s.tail_dec_deg.unwrap()),
            [sun[0] / norm(sun), sun[1] / norm(sun), sun[2] / norm(sun)],
        );
        let ang = |a: [f64; 3], b: [f64; 3]| {
            (a[0] * b[0] + a[1] * b[1] + a[2] * b[2])
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees()
        };
        // a degree further from the Sun along the same circle: the three angles add up
        assert!(
            (ang(d, t) - 1.0).abs() < 1e-6,
            "the marker is one degree away: {} (dt {dt})",
            ang(d, t)
        );
        assert!(
            (ang(u, t) - ang(u, d) - 1.0).abs() < 1e-6,
            "dt={dt}: the tail points away from the Sun"
        );
    }
}

fn iss_json(epoch: &str) -> String {
    // an ISS-like orbit (51.6 degrees, 15.5 revolutions a day); not a real element set
    format!(
        r#"[{{"OBJECT_NAME":"ISS (ZARYA)","NORAD_CAT_ID":25544,"EPOCH":"{epoch}","MEAN_MOTION":15.5,"ECCENTRICITY":0.0005,"INCLINATION":51.64,"RA_OF_ASC_NODE":120.0,"ARG_OF_PERICENTER":60.0,"MEAN_ANOMALY":10.0,"BSTAR":0.0001,"UNKNOWN":"ignored"}}]"#
    )
}

#[test]
fn the_epoch_is_read_as_utc_and_a_bad_one_is_refused() {
    let jd = parse_epoch("2026-12-15T12:00:00.000").unwrap();
    assert!((jd - 2_461_390.0).abs() < 1e-9, "{jd}"); // 2026-12-15 12:00 UT is JD 2461385.0
    assert_eq!(
        parse_epoch("2026-12-15T12:00:00Z"),
        parse_epoch("2026-12-15T12:00:00")
    );
    assert!((parse_epoch("2000-01-01T12:00:00").unwrap() - 2_451_545.0).abs() < 1e-9);
    for bad in [
        "",
        "2026-12-15",
        "2026-13-01T00:00:00",
        "2026-02-30T00:00:00",
        "2026-12-15T24:00:00",
        "2026-12-15T12:00:00+02:00",
        "2026-12-15 12:00:00",
        "26-12-15T12:00:00",
        "2026-12-15T12:00:xx",
        "1900-01-01T00:00:00",
        "2026-12-15T12:00:00.1.2",
    ] {
        assert!(parse_epoch(bad).is_none(), "{bad:?}");
    }
}

#[test]
fn deep_space_elements_are_skipped_and_counted_not_refused() {
    let geo = r#"{"OBJECT_NAME":"GEO","NORAD_CAT_ID":24208,"EPOCH":"2026-12-15T12:00:00","MEAN_MOTION":1.0027,"ECCENTRICITY":0.0003,"INCLINATION":0.05,"RA_OF_ASC_NODE":80.0,"ARG_OF_PERICENTER":311.0,"MEAN_ANOMALY":48.0,"BSTAR":0.0}"#;
    let iss = &iss_json("2026-12-15T12:00:00")[1..];
    let (v, r) = parse_satellites(&format!("[{geo},{}", iss)).unwrap();
    assert_eq!((v.len(), r.accepted, r.skipped_deep_space), (1, 1, 1));
    // a duplicate NORAD number, a missing field and a NORAD number of 0 are refused whole
    let dup = format!(
        "[{},{}",
        &iss_json("2026-12-15T12:00:00")[1..iss_json("2026-12-15T12:00:00").len() - 1],
        &iss_json("2026-12-15T12:00:00")[1..]
    );
    assert!(parse_satellites(&dup).unwrap_err().contains("duplicate"));
    assert!(parse_satellites(r#"[{"NORAD_CAT_ID":1}]"#)
        .unwrap_err()
        .contains("required"));
    assert!(parse_satellites(&iss_json("2026-12-15T12:00:00").replace("25544", "0")).is_err());
    assert!(parse_satellites("{}").unwrap_err().contains("array"));
}

/// Seen from the point on the ground under the satellite, it is at the zenith, at about its height: this checks the frames (the
/// sidereal time, the observer, the topocentric axes) against an independent construction.
#[test]
fn from_the_point_below_a_satellite_it_stands_at_the_zenith() {
    let (sats, _) = parse_satellites(&iss_json("2026-12-15T12:00:00")).unwrap();
    let sat = &sats[0];
    for minutes in [3.0, 47.0, 93.0, 400.0, 1000.0] {
        let jd = sat.epoch_jd + minutes / 1440.0;
        let (r, _) = sat.prop.propagate(minutes).unwrap();
        let theta = ephemeris::gmst_deg(jd).to_radians();
        let lon = (r[1].atan2(r[0]) - theta + PI).rem_euclid(2.0 * PI) - PI;
        let lat_gc = r[2].atan2(r[0].hypot(r[1]));
        let lat = (lat_gc.tan() / (1.0 - 1.0 / 298.26f64).powi(2)).atan();
        let place = Place {
            lat_deg: lat.to_degrees(),
            lon_deg: lon.to_degrees(),
        };
        let l = look(sat, jd, place, SunDir::at(jd)).unwrap();
        let height = norm(r) - 6378.135 * (1.0 - (lat_gc.sin()).powi(2) / 298.26);
        assert!(l.alt_deg > 89.0, "at {minutes} min: {} degrees", l.alt_deg);
        assert!(
            (l.range_km - height).abs() < 15.0,
            "range {} against height {height}",
            l.range_km
        );
        // the same satellite from a point 90 degrees of longitude away is below the horizon
        let far = Place {
            lat_deg: place.lat_deg,
            lon_deg: place.lon_deg + 90.0,
        };
        assert!(look(sat, jd, far, SunDir::at(jd)).unwrap().alt_deg < 0.0);
    }
}

#[test]
fn a_pass_is_visible_only_above_the_horizon_in_sunlight_with_a_dark_sky() {
    let (sats, _) = parse_satellites(&iss_json("2026-12-15T12:00:00")).unwrap();
    let place = Place {
        lat_deg: 48.0,
        lon_deg: 11.0,
    };
    let (mut lit, mut dark, mut vis, mut up) = (0, 0, 0, 0);
    for i in 0..2880 {
        let jd = sats[0].epoch_jd + i as f64 / 1440.0 * 3.0;
        let l = look(&sats[0], jd, place, SunDir::at(jd)).unwrap();
        if l.sunlit {
            lit += 1
        } else {
            dark += 1
        }
        if l.alt_deg > 0.0 {
            up += 1
        }
        if l.visible_pass {
            vis += 1;
            assert!(l.alt_deg > 0.0 && l.sunlit);
        }
        assert!(
            l.az_deg >= 0.0
                && l.az_deg < 360.0
                && l.ra_deg >= 0.0
                && l.ra_deg < 360.0
                && l.dec_deg.abs() <= 90.0
        );
    }
    // about a third of an orbit in the Earth's shadow, the satellite above the horizon a few percent of the time
    assert!(
        dark * 100 / (lit + dark) > 20 && dark * 100 / (lit + dark) < 45,
        "{dark} of {}",
        lit + dark
    );
    assert!(up > 20 && up < 600, "{up}");
    assert!(vis < up);
}

#[test]
fn the_age_of_an_element_set_and_its_stale_mark_follow_the_time_shown() {
    let (sats, _) = parse_satellites(&iss_json("2026-12-01T00:00:00")).unwrap();
    let mut s = Scene::from_pack(&SyntheticPack::default());
    s.set_satellites(sats);
    let epoch_ms = ephemeris::ms_from_jd(s.moving.sats[0].sat.epoch_jd);
    for (days, stale) in [(0.5, false), (13.9, false), (14.1, true), (-20.0, true)] {
        s.moving.time_ms = Some(epoch_ms + days * 86_400_000.0);
        let info = s.info(SAT_ID_BASE).unwrap();
        assert_eq!(info["stale"], stale, "{days} days");
        assert!((info["age_days"].as_f64().unwrap() - days).abs() < 1e-6);
        assert_eq!(info["epoch"], "2026-12-01T00:00:00Z");
        assert_eq!(info["host_id"], "sat:25544");
    }
    s.moving.time_ms = None;
    assert!(
        s.info(SAT_ID_BASE).unwrap()["stale"].is_null(),
        "without a time there is no age"
    );
}

fn scene_with_moving() -> (Scene, View) {
    let mut s = Scene::from_pack(&SyntheticPack::default());
    let mut v = View::new(320.0, 240.0);
    v.set_fov_deg(40.0);
    v.layers = Layers::default();
    v.layers.satellites = true;
    v.layers.comets = true;
    let (ra, dec) = v.centre_eq();
    let (sats, _) = parse_satellites(&format!("[{},{}]", &iss_json("2026-12-15T12:00:00")[1..iss_json("2026-12-15T12:00:00").len() - 1], r#"{"OBJECT_NAME":"SOMETHING","NORAD_CAT_ID":50000,"EPOCH":"2026-12-15T12:00:00","MEAN_MOTION":14.0,"ECCENTRICITY":0.001,"INCLINATION":98.0,"RA_OF_ASC_NODE":10.0,"ARG_OF_PERICENTER":10.0,"MEAN_ANOMALY":10.0,"BSTAR":0.0001}"#)).unwrap();
    s.set_satellites(sats);
    let (c, _) = parse_comets(r#"[{"designation":"C/2026 A1","name":"Bright One","epoch_jd":2461000.5,"perihelion_jd":2461010.5,"q_au":1.2,"e":0.98,"incl_deg":40,"node_deg":10,"peri_deg":20,"h_mag":6},{"designation":"C/2026 B2","epoch_jd":2461000.5,"perihelion_jd":2461010.5,"q_au":1.2,"e":0.98,"incl_deg":40,"node_deg":10,"peri_deg":20,"h_mag":15}]"#).unwrap();
    s.set_comets(c);
    s.moving.time_ms = Some(1_797_000_000_000.0);
    let at = |dra: f64, ddec: f64| {
        (
            (ra.to_degrees() + dra).rem_euclid(360.0),
            dec.to_degrees() + ddec,
        )
    };
    let looks = [(3.0, 2.0, 30.0), (-4.0, -3.0, -20.0)];
    for (e, (dr, dd, alt)) in s.moving.sats.iter_mut().zip(looks) {
        let (r, d) = at(dr, dd);
        e.look = Some(Look {
            ra_deg: r,
            dec_deg: d,
            alt_deg: alt,
            az_deg: 90.0,
            range_km: 700.0,
            sunlit: true,
            visible_pass: false,
        });
    }
    for (i, e) in s.moving.comets.iter_mut().enumerate() {
        let (r, d) = at(6.0 - 12.0 * i as f64, 5.0);
        e.state = Some(CometState {
            ra_deg: r,
            dec_deg: d,
            r_au: 1.4,
            delta_au: 1.1,
            mag: e.el.h_mag + 1.0,
            tail_ra_deg: Some(r + 1.0),
            tail_dec_deg: Some(d + 0.3),
        });
    }
    (s, v)
}

#[test]
fn satellites_below_the_horizon_are_drawn_only_when_asked_and_the_named_ones_are_labelled() {
    let (mut s, v) = scene_with_moving();
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    let sats: Vec<u32> = dl
        .moving
        .iter()
        .map(|u| u.id)
        .filter(|&i| (SAT_ID_BASE..COMET_ID_BASE).contains(&i))
        .collect();
    assert_eq!(sats, vec![SAT_ID_BASE], "only the one above the horizon");
    let label = |dl: &DrawList, id: u32| {
        dl.labels
            .iter()
            .find(|l| l.id == id)
            .map(|l| l.text.clone())
    };
    assert_eq!(
        label(&dl, SAT_ID_BASE).as_deref(),
        Some("ISS (ZARYA)"),
        "the ISS is labelled by name"
    );
    assert_eq!(label(&dl, SAT_ID_BASE + 1), None);
    s.moving.show_all_sats = true;
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert!(
        dl.moving.iter().any(|u| u.id == SAT_ID_BASE + 1),
        "show all draws the one below the horizon"
    );
    assert_eq!(
        label(&dl, SAT_ID_BASE + 1),
        None,
        "it is not a named station, so no label until it is selected"
    );
    let mut v2 = v.clone();
    v2.selected = Some(SAT_ID_BASE + 1);
    let dl = build_draw_list(&s, &v2, &Theme::default(), &tw);
    assert_eq!(label(&dl, SAT_ID_BASE + 1).as_deref(), Some("SOMETHING"));
    assert!(dl.selection.is_some(), "a selected satellite gets the ring");
}

#[test]
fn comets_are_drawn_with_a_ring_and_a_tail_and_the_faint_one_is_labelled_only_when_selected() {
    let (s, v) = scene_with_moving();
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    let comets: Vec<&UserDraw> = dl.moving.iter().filter(|u| u.id >= COMET_ID_BASE).collect();
    assert_eq!(comets.len(), 2);
    let rings = dl
        .marks
        .iter()
        .filter(|m| m.kind == MarkKind::Comet && m.closed)
        .count();
    let tails = dl
        .marks
        .iter()
        .filter(|m| m.kind == MarkKind::Comet && !m.closed)
        .count();
    assert_eq!((rings, tails), (2, 2));
    assert_eq!(
        dl.labels
            .iter()
            .find(|l| l.id == COMET_ID_BASE)
            .map(|l| l.text.as_str()),
        Some("Bright One")
    );
    assert!(
        dl.labels.iter().all(|l| l.id != COMET_ID_BASE + 1),
        "magnitude 16 is not labelled"
    );
    let mut v2 = v.clone();
    v2.selected = Some(COMET_ID_BASE + 1);
    let dl = build_draw_list(&s, &v2, &Theme::default(), &tw);
    assert_eq!(
        dl.labels
            .iter()
            .find(|l| l.id == COMET_ID_BASE + 1)
            .map(|l| l.text.as_str()),
        Some("C/2026 B2")
    );
    // the tail leaves the head in the direction of the tail point (up and to the right of east-ward: just check it is a real segment away)
    for m in dl
        .marks
        .iter()
        .filter(|m| m.kind == MarkKind::Comet && !m.closed)
    {
        let d = (m.pts[1][0] - m.pts[0][0]).hypot(m.pts[1][1] - m.pts[0][1]);
        assert!(d > 15.0 && d < 40.0, "tail length {d}");
    }
}

#[test]
fn a_tap_reaches_the_marker_only_while_its_layer_is_on_and_never_changes_another_layers_answer() {
    let (s, v) = scene_with_moving();
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    let sat = dl.moving.iter().find(|u| u.id == SAT_ID_BASE).unwrap();
    let hit = hit_test(&s, &dl, sat.x, sat.y, 22.0).unwrap();
    assert_eq!(hit.id, SAT_ID_BASE);
    let l = s.moving.sats[0].look.unwrap();
    assert!(
        (hit.ra.to_degrees() - l.ra_deg).abs() < 1e-9,
        "the tap reports the position now"
    );
    assert_eq!(s.host_id(hit.id).as_deref(), Some("sat:25544"));
    assert_eq!(s.resolve_host_id("sat:25544"), Some(SAT_ID_BASE));
    assert_eq!(s.resolve_host_id("comet:C/2026 A1"), Some(COMET_ID_BASE));
    assert_eq!(s.resolve_host_id("sat:1"), None);
    let (ra, dec) = s.position_of_host_id("sat:25544").unwrap();
    assert!(
        (ra.to_degrees() - l.ra_deg).abs() < 1e-9 && (dec.to_degrees() - l.dec_deg).abs() < 1e-9
    );
    for off in ["satellites", "comets"] {
        let mut v2 = v.clone();
        v2.layers.set(off, false);
        let d2 = build_draw_list(&s, &v2, &Theme::default(), &tw);
        // everywhere else on the screen the answer is the same with the layer on or off
        for (x, y) in [
            (10.0, 10.0),
            (160.0, 120.0),
            (300.0, 200.0),
            (50.0, 200.0),
            (250.0, 30.0),
        ] {
            let (a, b) = (hit_test(&s, &dl, x, y, 22.0), hit_test(&s, &d2, x, y, 22.0));
            if a.as_ref().is_none_or(|h| h.id < SAT_ID_BASE) {
                assert_eq!(
                    a.map(|h| h.id),
                    b.map(|h| h.id),
                    "{off} changed an answer that is not its own at {x},{y}"
                );
            }
        }
        let own = dl
            .moving
            .iter()
            .find(|u| {
                u.id >= if off == "satellites" {
                    SAT_ID_BASE
                } else {
                    COMET_ID_BASE
                }
            })
            .unwrap();
        let h = hit_test(&s, &d2, own.x, own.y, 4.0);
        assert!(
            h.is_none_or(|h| h.id < SAT_ID_BASE),
            "with {off} off its marker answers nothing"
        );
    }
    let mut off = v.clone();
    off.layers.satellites = false;
    off.layers.comets = false;
    let d = build_draw_list(&s, &off, &Theme::default(), &tw);
    assert!(
        d.moving.is_empty()
            && d.marks
                .iter()
                .all(|m| !matches!(m.kind, MarkKind::Satellite | MarkKind::Comet))
    );
    assert!(!d.to_json().contains("\"satellites\"") && !d.to_json().contains("\"comets\""));
}

#[test]
fn search_finds_them_by_name_designation_and_number_while_they_are_placed() {
    let (mut s, _) = scene_with_moving();
    let hit = |s: &Scene, q: &str| {
        s.search(q, 5)
            .into_iter()
            .find(|h| h.kind == "satellite" || h.kind == "comet")
    };
    assert_eq!(hit(&s, "zarya").unwrap().id, SAT_ID_BASE);
    assert_eq!(hit(&s, "25544").unwrap().kind, "satellite");
    assert_eq!(hit(&s, "bright one").unwrap().id, COMET_ID_BASE);
    assert_eq!(hit(&s, "C/2026 B2").unwrap().id, COMET_ID_BASE + 1);
    s.moving.time_ms = None;
    s.update_moving(true, true);
    assert!(
        hit(&s, "zarya").is_none(),
        "without a time nothing is placed, so nothing is found"
    );
}

#[test]
fn without_a_time_or_a_place_nothing_is_placed_and_a_layer_that_is_off_costs_nothing() {
    let (mut s, _) = scene_with_moving();
    s.moving.time_ms = Some(1_797_000_000_000.0);
    s.moving.place = None;
    s.update_moving(true, true);
    assert!(
        s.moving.sats.iter().all(|e| e.look.is_none()),
        "a satellite needs a place"
    );
    assert!(
        s.moving.comets.iter().all(|e| e.state.is_some()),
        "a comet needs only a time"
    );
    s.moving.place = Some(Place {
        lat_deg: 48.0,
        lon_deg: 11.0,
    });
    s.update_moving(true, false);
    assert!(
        s.moving.sats.iter().all(|e| e.look.is_some())
            && s.moving.comets.iter().all(|e| e.state.is_none())
    );
    s.update_moving(false, false);
    assert!(s.moving.sats.iter().all(|e| e.look.is_none()));
    s.moving.time_ms = None;
    s.update_moving(true, true);
    assert!(s.moving.comets.iter().all(|e| e.state.is_none()));
}

#[test]
fn every_theme_has_the_colours_and_the_night_theme_is_strictly_red() {
    let n = Theme::night();
    for c in [n.satellite, n.comet] {
        assert!(c[0] > 0 && c[1] == 0 && c[2] == 0, "{c:?}");
    }
    for t in [
        Theme::default(),
        Theme::high_contrast(),
        Theme::light(),
        Theme::night(),
    ] {
        assert!(
            t.satellite != t.background && t.comet != t.background,
            "{}",
            t.name
        );
        assert!(t.all_colours().contains(&t.satellite) && t.all_colours().contains(&t.comet));
    }
    // a theme from JSON may set them, and an unknown theme still reads without them
    let t = Theme::from_json(r##"{"extends":"night","satellite":"#ff0000"}"##).unwrap();
    assert_eq!(t.satellite, [255, 0, 0]);
    assert_eq!(t.comet, Theme::night().comet);
}
