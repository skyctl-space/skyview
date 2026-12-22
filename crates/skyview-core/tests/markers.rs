//! Target markers: the host's list, drawn as rings by state, hit-tested, with the label as text only.
use skyview_core::markers::{parse, MarkerAt};
use skyview_core::*;

fn tw(s: &str, px: f64) -> f64 {
    0.6 * px * s.chars().count() as f64
}

fn view_and_scene() -> (View, Scene) {
    (
        Scene::synthetic_rich().fixture_view(),
        Scene::synthetic_rich(),
    )
}

/// four markers well apart around the middle of the view, one of each state
fn four(v: &View) -> String {
    let (ra, dec) = v.centre_eq();
    let (ra, dec) = (ra.to_degrees(), dec.to_degrees());
    let s = ["planned", "running", "done", "skipped"];
    let items: Vec<String> = s
        .iter()
        .enumerate()
        .map(|(i, st)| {
            format!(
                r#"{{"id":"t{i}","ra_deg":{},"dec_deg":{},"label":"{}","state":"{st}","selected":{}}}"#,
                ra + 12.0 * (i as f64 - 1.5),
                dec + 6.0 * (i as f64 - 1.5),
                i + 1,
                i == 1
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

#[test]
fn bad_markers_are_refused_with_the_marker_named() {
    for (json, word) in [
        (r#"[{"id":"","ra_deg":1,"dec_deg":1}]"#, "id"),
        (r#"[{"id":"a","ra_deg":400,"dec_deg":1}]"#, "ra_deg"),
        (r#"[{"id":"a","ra_deg":1}]"#, "not both"),
        (
            r#"[{"id":"a","ra_deg":1,"dec_deg":1,"object":"dso:M 31"}]"#,
            "not both",
        ),
        (
            r#"[{"id":"a","ra_deg":1,"dec_deg":1,"state":"red"}]"#,
            "state",
        ),
        (
            r#"[{"id":"a","ra_deg":1,"dec_deg":1},{"id":"a","ra_deg":2,"dec_deg":2}]"#,
            "duplicate",
        ),
        (
            r#"[{"id":"a","ra_deg":1,"dec_deg":1,"label":"abcdefghijklmnopqrstuvwxyz"}]"#,
            "label",
        ),
        (r#"{"id":"a"}"#, "array"),
    ] {
        let e = parse(json).unwrap_err();
        assert!(e.contains(word), "{json}: {e}");
    }
    assert!(parse(&format!(
        "[{}]",
        [r#"{"id":"a","ra_deg":1,"dec_deg":1}"#; 3].join(",")
    ))
    .is_err());
    let big = format!(
        "[{}]",
        (0..=skyview_core::markers::MAX_MARKERS)
            .map(|i| format!(r#"{{"id":"m{i}","ra_deg":1,"dec_deg":1}}"#))
            .collect::<Vec<_>>()
            .join(",")
    );
    assert!(parse(&big).unwrap_err().contains("at most"));
}

#[test]
fn a_label_is_text_only_and_a_marker_defaults_to_planned() {
    let m = parse(r#"[{"id":"a","object":"dso:M 31","label":"<b>1\u0007</b>"}]"#).unwrap();
    assert_eq!(
        m[0].label, "<b>1</b>",
        "control characters go, nothing is interpreted"
    );
    assert_eq!(m[0].state, skyview_core::markers::MarkerState::Planned);
    assert_eq!(m[0].at, MarkerAt::Object("dso:M 31".into()));
}

#[test]
fn each_state_has_its_own_shape_and_the_selected_one_has_brackets() {
    let (mut v, s) = view_and_scene();
    v.markers = parse(&four(&v)).unwrap();
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    let n = |k: MarkKind| dl.marks.iter().filter(|m| m.kind == k).count();
    assert_eq!(n(MarkKind::TargetPlanned), 1);
    assert_eq!(n(MarkKind::TargetRunning), 2, "running is a double ring");
    assert_eq!(n(MarkKind::TargetDone), 1);
    assert_eq!(
        n(MarkKind::TargetSkipped),
        2,
        "skipped is a ring and a slash"
    );
    assert_eq!(n(MarkKind::TargetSelected), 4, "four corner brackets");
    let shape = |k: MarkKind| dl.marks.iter().find(|m| m.kind == k).unwrap().pts.len();
    assert_eq!(
        shape(MarkKind::TargetDone),
        4,
        "done is a square, not a circle"
    );
    assert!(shape(MarkKind::TargetPlanned) > 8);
    assert_eq!(dl.targets.len(), 4);
    let nums: Vec<&str> = dl
        .labels
        .iter()
        .filter(|l| l.id >= skyview_core::markers::MARKER_LABEL_BASE && l.id < u32::MAX - 100)
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(nums.len(), 4, "every label is shown: {nums:?}");
    assert!(dl.to_json().contains("\"markers\":["));
}

#[test]
fn nothing_is_built_without_markers_and_the_json_is_as_it_was() {
    let (v, s) = view_and_scene();
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert!(dl.targets.is_empty());
    assert!(!dl.to_json().contains("\"markers\""));
    assert!(dl.marks.iter().all(|m| !matches!(
        m.kind,
        MarkKind::TargetPlanned
            | MarkKind::TargetRunning
            | MarkKind::TargetDone
            | MarkKind::TargetSkipped
            | MarkKind::TargetSelected
    )));
}

#[test]
fn a_tap_near_a_marker_hits_it_first_and_empty_sky_hits_none() {
    let (mut v, s) = view_and_scene();
    v.markers = parse(&four(&v)).unwrap();
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    for t in &dl.targets {
        // inside the 44 px finger target (22 px)
        assert_eq!(hit_marker(&dl, t.x + 3.0, t.y - 2.0), Some(t.idx as usize));
        assert_ne!(
            hit_marker(&dl, t.x + 80.0, t.y + 80.0),
            Some(t.idx as usize)
        );
    }
    assert_eq!(hit_marker(&dl, -500.0, -500.0), None);
}

#[test]
fn an_object_marker_follows_its_object_and_an_unknown_one_is_skipped() {
    let (mut v, mut s) = view_and_scene();
    let (ra, dec) = v.centre_eq();
    s.set_user_objects(
        userobjects::parse_user_objects(&format!(
            r#"[{{"id":"user:a","name":"A","ra_deg":{},"dec_deg":{}}}]"#,
            ra.to_degrees(),
            dec.to_degrees()
        ))
        .unwrap(),
    );
    v.markers = parse(
        r#"[{"id":"x","object":"user:a","label":"1"},{"id":"y","object":"user:gone","label":"2"}]"#,
    )
    .unwrap();
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    assert_eq!(dl.targets.len(), 1);
    assert_eq!(dl.targets[0].idx, 0);
}

#[test]
fn the_tap_area_is_44_px_and_the_ring_scales_with_the_density() {
    let (mut v, s) = view_and_scene();
    v.markers = parse(&four(&v)).unwrap();
    let r_at = |d: f64| {
        let th = Theme {
            density: d,
            ..Theme::default()
        };
        let dl = build_draw_list(&s, &v, &th, &tw);
        dl.targets[0].r
    };
    assert!((r_at(1.3) / r_at(1.0) - 1.3).abs() < 0.02);
    let th = Theme {
        density: 1.3,
        ..Theme::default()
    };
    let dl = build_draw_list(&s, &v, &th, &tw);
    let t = &dl.targets[0];
    assert_eq!(
        hit_marker(&dl, t.x + 21.0, t.y),
        Some(0),
        "a finger 21 px off still taps it"
    );
}

#[test]
fn the_night_theme_colours_of_the_markers_are_red_only() {
    let t = Theme::night();
    for c in [
        t.marker_planned,
        t.marker_running,
        t.marker_done,
        t.marker_skipped,
    ] {
        assert_eq!((c[1], c[2]), (0, 0));
    }
}
