//! Text that other people wrote goes into the JSON the page parses (security review F3): a quote, a backslash, a newline, a control
//! character, U+2028, a very long string or a name that looks like JSON must come out as that text, and never break or add to the
//! document. Unpaired surrogates cannot exist in a Rust string (the boundary replaces them), so the test uses their replacement.
use skyview_core::*;

fn hostile() -> Vec<String> {
    vec![
        "plain".into(),
        "a\"b".into(),
        "a\\b".into(),
        "line\nbreak\rreturn\ttab".into(),
        "\u{0}\u{1}\u{1f}\u{7f}".into(),
        "sep\u{2028}\u{2029}".into(),
        "\u{fffd}lone".into(),
        "x".repeat(100_000),
        "\"},{\"id\":999,\"text\":\"injected".into(),
        "</script><img src=x onerror=alert(1)>".into(),
        "emoji \u{1F52D} and \u{e9}".into(),
    ]
}

#[test]
fn json_str_round_trips_every_hostile_text() {
    for t in hostile() {
        let j = json_str(&t);
        let back: String = serde_json::from_str(&j).unwrap();
        assert_eq!(back, t);
    }
}

#[test]
fn the_draw_list_json_stays_valid_and_carries_the_texts_as_they_are() {
    for t in hostile() {
        let mut dl = DrawList::default();
        dl.labels.push(LabelDraw {
            id: 7,
            text: t.clone(),
            x: 1.0,
            y: 2.0,
            w: 3.0,
            h: 4.0,
        });
        dl.bodies.push(BodyDraw {
            id: 8,
            name: t.clone(),
            kind: "planet".into(),
            x: 1.0,
            y: 2.0,
            r: 3.0,
            phase: 0.0,
            limb_px: None,
            image: None,
            north_px: 0.0,
            ring: None,
            enlarged: false,
        });
        let v: serde_json::Value = serde_json::from_str(&dl.to_json()).expect("valid JSON");
        assert_eq!(
            v["labels"].as_array().unwrap().len(),
            1,
            "an injected entry must not appear"
        );
        assert_eq!(v["labels"][0]["text"].as_str().unwrap(), t);
        assert_eq!(v["bodies"].as_array().unwrap().len(), 1);
        assert_eq!(v["bodies"][0]["name"].as_str().unwrap(), t);
    }
}
