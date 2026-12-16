//! User objects, the observation list and the pick helpers (ADR 0014).
use skyview_core::userobjects::{great_circle, parse_user_objects, precess};
use skyview_core::*;

fn tw(s: &str, px: f64) -> f64 {
    0.6 * px * s.chars().count() as f64
}
fn obj(id: &str, name: &str, ra: f64, dec: f64) -> String {
    format!(r#"{{"id":"{id}","name":"{name}","ra_deg":{ra},"dec_deg":{dec},"size_arcmin":20}}"#)
}
fn scene_with(view: &View) -> Scene {
    let mut s = Scene::synthetic_rich();
    let (ra, dec) = view.centre_eq();
    let (ra, dec) = (ra.to_degrees(), dec.to_degrees());
    let json = format!(
        "[{},{}]",
        obj("user:a", "Backyard Cluster", ra, dec),
        obj("user:b", "Second", ra + 1.0, dec + 0.5)
    );
    s.set_user_objects(parse_user_objects(&json).unwrap());
    s
}

#[test]
fn bad_user_objects_are_refused_with_the_object_named() {
    for (json, word) in [
        (r#"[{"id":"x","name":"n","ra_deg":1,"dec_deg":1}]"#, "id"),
        (
            r#"[{"id":"user:a","name":"n","ra_deg":400,"dec_deg":1}]"#,
            "ra_deg",
        ),
        (
            r#"[{"id":"user:a","name":"n","ra_deg":1,"dec_deg":91}]"#,
            "dec_deg",
        ),
        (r#"[{"id":"user:a","name":"n","ra_deg":1}]"#, "ra_deg"),
        (
            r#"[{"id":"user:a","name":"n","ra_deg":1,"dec_deg":1},{"id":"user:a","name":"m","ra_deg":2,"dec_deg":2}]"#,
            "duplicate",
        ),
        ("{}", "array"),
    ] {
        let e = parse_user_objects(json).unwrap_err();
        assert!(e.contains(word), "{json}: {e}");
    }
    assert_eq!(parse_user_objects("[]").unwrap().len(), 0);
}

#[test]
fn user_ids_never_collide_with_bundled_ones_and_host_ids_round_trip() {
    let v = Scene::synthetic_rich().fixture_view();
    let s = scene_with(&v);
    let max_bundled = CON_ID_BASE + s.con_labels.len() as u32;
    assert!(USER_ID_BASE > max_bundled && USER_ID_BASE > DSO_ID_BASE + s.objects.len() as u32);
    for (i, u) in s.user_objects.iter().enumerate() {
        let id = USER_ID_BASE + i as u32;
        assert_eq!(s.host_id(id).as_deref(), Some(u.id.as_str()));
        assert_eq!(s.resolve_host_id(&u.id), Some(id));
    }
    let star = s.ids[0];
    assert_eq!(s.resolve_host_id(&s.host_id(star).unwrap()), Some(star));
    assert_eq!(s.resolve_host_id("user:missing"), None);
    assert_eq!(s.resolve_host_id("dso:no such thing"), None);
    if !s.objects.is_empty() {
        let h = s.host_id(DSO_ID_BASE).unwrap();
        assert_eq!(s.resolve_host_id(&h), Some(DSO_ID_BASE));
    }
}

#[test]
fn a_user_object_is_found_by_name_drawn_labelled_selected_and_hit() {
    let v = Scene::synthetic_rich().fixture_view();
    let s = scene_with(&v);
    let hits = s.search("backyard", 5);
    assert_eq!(hits[0].kind, "user");
    assert_eq!(hits[0].id, USER_ID_BASE);
    let info = s.info(USER_ID_BASE).unwrap();
    assert_eq!(info["host_id"], "user:a");
    let mut v = v;
    v.layers.user_objects = true;
    v.selected = Some(USER_ID_BASE);
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert_eq!(dl.user.len(), 2, "both are in the view");
    assert!(dl.marks.iter().any(|m| m.kind == MarkKind::User));
    assert!(dl.selection.is_some(), "the selection ring follows it");
    assert!(
        dl.labels.iter().any(|l| l.id == USER_ID_BASE),
        "its name is a label"
    );
    let u = &dl.user[0];
    let h = hit_test(&s, &dl, u.x, u.y, 10.0).expect("a tap on it hits it");
    assert_eq!(h.id, USER_ID_BASE);
    v.layers.user_objects = false;
    let off = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert!(off.user.is_empty() && off.marks.is_empty());
}

#[test]
fn the_list_draws_numbered_rings_a_path_and_the_next_target_and_skips_unknown_ids() {
    let v = Scene::synthetic_rich().fixture_view();
    let s = scene_with(&v);
    let mut v = v;
    v.layers.observation_list = true;
    v.list = ListState {
        ids: vec!["user:a".into(), "user:gone".into(), "user:b".into()],
        path: true,
        next: Some(2),
    };
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    let n = |k: MarkKind| dl.marks.iter().filter(|m| m.kind == k).count();
    assert_eq!(n(MarkKind::List), 1);
    assert_eq!(n(MarkKind::Next), 1, "the next target is highlighted");
    assert!(n(MarkKind::Path) >= 1);
    // the numbers keep the list's own order: the unknown id leaves a gap, it does not renumber
    let nums: Vec<&str> = dl
        .labels
        .iter()
        .filter(|l| l.id > u32::MAX - 10)
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(nums, vec!["1", "3"]);
    v.list.path = false;
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert_eq!(
        dl.marks.iter().filter(|m| m.kind == MarkKind::Path).count(),
        0
    );
}

#[test]
fn the_pick_preview_is_a_crosshair_only_while_picking() {
    let mut v = Scene::synthetic_rich().fixture_view();
    let s = Scene::synthetic_rich();
    assert!(build_draw_list(&s, &v, &Theme::default(), &tw)
        .marks
        .is_empty());
    v.pick = Some(v.centre_eq());
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert_eq!(
        dl.marks.iter().filter(|m| m.kind == MarkKind::Pick).count(),
        4
    );
}

#[test]
fn precession_is_the_identity_at_j2000_round_trips_and_moves_by_the_known_amount() {
    let (ra, dec) = (1.234_f64, 0.5_f64);
    let (a, d) = precess(ra, dec, 2_451_545.0, true);
    assert!((a - ra).abs() < 1e-12 && (d - dec).abs() < 1e-12);
    let jd = 2_451_545.0 + 36525.0 * 0.3; // 2030
    let (a, d) = precess(ra, dec, jd, true);
    let (b, e) = precess(a, d, jd, false);
    assert!((b - ra).abs() < 1e-9 && (e - dec).abs() < 1e-9, "{b} {e}");
    // the general precession is about 50.3 arcseconds a year: 30 years, a point on the equator at RA 0 moves about 25 arcminutes
    let (a, _) = precess(0.0, 0.0, jd, true);
    let moved = a.to_degrees() * 60.0;
    assert!(
        (moved - 0.3 * 100.0 * 46.1 / 60.0).abs() < 1.0,
        "moved {moved} arcmin"
    );
    // Polaris-ish: the declination of a point near the pole changes by about 20 arcseconds a year * cos(ra)
    let (_, d0) = precess(0.7, 1.55, 2_451_545.0 + 36525.0 * 0.5, true);
    assert!((d0 - 1.55).abs() > 1e-4);
}

#[test]
fn a_great_circle_path_stays_on_the_sphere_and_ends_where_it_should() {
    let (a, b) = ((0.2, 0.1), (0.9, -0.3));
    let p = great_circle(a, b);
    assert!(p.len() >= 3);
    assert!((p[0].0 - a.0).abs() < 1e-9 && (p.last().unwrap().1 - b.1).abs() < 1e-9);
    assert_eq!(
        great_circle(a, a).len(),
        2,
        "a zero-length hop is two equal points, not a division by zero"
    );
}

#[test]
fn the_night_theme_draws_the_new_marks_in_red_only() {
    let t = Theme::night();
    for c in [
        t.user_object,
        t.list_marker,
        t.list_next,
        t.list_path,
        t.pick,
    ] {
        assert!(c[1] == 0 && c[2] == 0 && c[0] > 0, "{c:?}");
    }
}
