//! A legal list (5,000 ids) over a full catalogue must not make a frame slow (security review F6): each id used to scan every
//! catalogue object and allocate a normalised name for each, on every frame.
use skyview_core::packfmt::objects::ObjectRec;
use skyview_core::*;
use std::time::Instant;

fn tw(s: &str, px: f64) -> f64 {
    0.6 * px * s.chars().count() as f64
}

#[test]
fn a_list_of_5000_ids_draws_a_frame_in_budget() {
    let mut s = Scene::synthetic_rich();
    for k in 0..14_000u32 {
        s.objects.push(ObjectRec {
            ra_deg: (k as f64 * 0.0257) % 360.0,
            dec_deg: ((k % 170) as f64) - 85.0,
            mag: Some(8.0 + (k % 7) as f64),
            major_arcmin: Some(3.0),
            minor_arcmin: Some(2.0),
            pa_deg: Some(0.0),
            kind: 1,
            constellation: None,
            opacity: None,
            names: vec![format!("NGC {}", 10_000 + k)],
        });
    }
    let ids: Vec<String> = (0..5000)
        .map(|k| format!("dso:NGC {}", 10_000 + 2 * k))
        .collect();
    let json = format!(
        "{{\"ids\":{},\"path\":true,\"next\":3}}",
        serde_json::to_string(&ids).unwrap()
    );
    let mut v = s.fixture_view();
    v.layers.observation_list = true;
    v.list = ListState::parse(&json).unwrap();
    assert_eq!(v.list.ids.len(), 5000);
    let t = Instant::now();
    let dl = build_draw_list(&s, &v, &Theme::default(), &tw);
    let first = t.elapsed();
    let t = Instant::now();
    let _ = build_draw_list(&s, &v, &Theme::default(), &tw);
    let second = t.elapsed();
    assert!(!dl.marks.is_empty() || !dl.objects.is_empty());
    // the budget is generous (a debug build on a slow runner); the old scan took tens of seconds
    assert!(
        first.as_secs_f64() < 5.0 && second.as_secs_f64() < 5.0,
        "a frame with 5,000 listed ids took {first:?} then {second:?}"
    );
}
