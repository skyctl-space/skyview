//! Typed coordinates: the forms people type, the edges (0 h / 24 h, the poles, negative zero), garbage, and the round trip.
use proptest::prelude::*;
use skyview_core::coords::*;

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn right_ascension_in_the_forms_people_type() {
    // M 42: 5h35m17.3s = 83.822083 degrees
    for t in [
        "05h35m17.3s",
        "5h35m17.3s",
        "5h 35m 17.3s",
        "05:35:17.3",
        "5 35 17.3",
        "5h35m17.3",
        " 05h 35m 17.3s ",
        "5H35M17.3S",
        "05:35:17,3",
    ] {
        assert!(
            near(parse_ra(t).unwrap(), 83.822083333, 1e-6),
            "{t}: {:?}",
            parse_ra(t)
        );
    }
    assert!(near(parse_ra("83.82").unwrap(), 83.82, 1e-12));
    assert!(near(parse_ra("83.82d").unwrap(), 83.82, 1e-12));
    assert!(near(
        parse_ra("83\u{b0}49\u{2032}").unwrap(),
        83.0 + 49.0 / 60.0,
        1e-12
    ));
    assert!(near(parse_ra("5.5h").unwrap(), 82.5, 1e-12));
    assert!(near(parse_ra("5h30m").unwrap(), 82.5, 1e-12));
    assert!(near(
        parse_ra("5 30.5").unwrap(),
        (5.0 + 30.5 / 60.0) * 15.0,
        1e-12
    ));
}

#[test]
fn right_ascension_edges() {
    assert_eq!(parse_ra("0"), Ok(0.0));
    assert_eq!(parse_ra("00h00m00s"), Ok(0.0));
    assert_eq!(parse_ra("-0"), Ok(0.0));
    // 24 h and 360 degrees are the same place as 0
    assert_eq!(parse_ra("24h00m00s"), Ok(0.0));
    assert_eq!(parse_ra("24:00:00"), Ok(0.0));
    assert_eq!(parse_ra("360"), Ok(0.0));
    assert!(near(parse_ra("23h59m59.999s").unwrap(), 359.99999583, 1e-6));
    assert_eq!(parse_ra("24h00m00.1s"), Err(CoordError::OutOfRange));
    assert_eq!(parse_ra("24h30m"), Err(CoordError::OutOfRange));
    assert_eq!(parse_ra("360.001"), Err(CoordError::OutOfRange));
    assert_eq!(parse_ra("25"), Ok(25.0)); // 25 degrees
    assert_eq!(parse_ra("25h"), Err(CoordError::OutOfRange));
    assert_eq!(parse_ra("-5h"), Err(CoordError::Negative));
    assert_eq!(parse_ra("5h60m"), Err(CoordError::MinutesSeconds));
    assert_eq!(parse_ra("5 35 60"), Err(CoordError::MinutesSeconds));
    assert_eq!(parse_ra("5.5 35 17"), Err(CoordError::FractionNotLast));
}

#[test]
fn declination_in_the_forms_people_type() {
    // M 42: -5 23 28
    let want = -(5.0 + 23.0 / 60.0 + 28.0 / 3600.0);
    for t in [
        "-05:23:28",
        "-5 23 28",
        "-5d23m28s",
        "-5\u{b0}23\u{2032}28\u{2033}",
        "-05\u{b0} 23' 28\"",
        "\u{2212}5 23 28",
        "-5\u{b0}23'28''",
    ] {
        assert!(
            near(parse_dec(t).unwrap(), want, 1e-9),
            "{t}: {:?}",
            parse_dec(t)
        );
    }
    assert!(near(
        parse_dec("+41 16 09").unwrap(),
        41.0 + 16.0 / 60.0 + 9.0 / 3600.0,
        1e-9
    ));
    assert!(near(parse_dec("41.2692").unwrap(), 41.2692, 1e-12));
    assert!(near(parse_dec("-5.391").unwrap(), -5.391, 1e-12));
    assert!(near(
        parse_dec("-5 23.5").unwrap(),
        -(5.0 + 23.5 / 60.0),
        1e-12
    ));
}

#[test]
fn declination_keeps_the_sign_of_zero_and_stops_at_the_poles() {
    assert!(parse_dec("-0 30 00").unwrap() == -0.5);
    assert!(parse_dec("-00:00:00").unwrap().is_sign_negative());
    assert!(parse_dec("-0").unwrap().is_sign_negative());
    assert!(!parse_dec("0").unwrap().is_sign_negative());
    assert!(!parse_dec("+0").unwrap().is_sign_negative());
    assert_eq!(parse_dec("90"), Ok(90.0));
    assert_eq!(parse_dec("-90:00:00"), Ok(-90.0));
    assert_eq!(parse_dec("+90 00 00.0"), Ok(90.0));
    assert_eq!(parse_dec("90 00 00.1"), Err(CoordError::OutOfRange));
    assert_eq!(parse_dec("90 30"), Err(CoordError::OutOfRange));
    assert_eq!(parse_dec("-90.0001"), Err(CoordError::OutOfRange));
    assert_eq!(parse_dec("89 60 00"), Err(CoordError::MinutesSeconds));
    assert_eq!(parse_dec("5h"), Err(CoordError::MixedUnits));
}

#[test]
fn garbage_is_refused_with_a_reason() {
    assert_eq!(parse_ra(""), Err(CoordError::Empty));
    assert_eq!(parse_dec("   "), Err(CoordError::Empty));
    for t in [
        "abc",
        "5x",
        "5h 35m 17s 3",
        "1 2 3 4",
        "h",
        "+",
        "-",
        ".",
        "5..5",
        "1.2.3",
        "NaN",
        "inf",
        "1e5",
        "5h35s",
        "5 m",
        "\u{1f600}",
        "5;35",
        "(5)",
    ] {
        assert!(
            parse_ra(t).is_err(),
            "{t:?} should be refused: {:?}",
            parse_ra(t)
        );
        assert!(parse_dec(t).is_err(), "{t:?}: {:?}", parse_dec(t));
    }
    assert_eq!(parse_ra(&"1".repeat(200)), Err(CoordError::TooLong));
    assert_eq!(
        parse_ra("99999999999999999999999"),
        Err(CoordError::MinutesSeconds)
    );
    // every error has a code and a message
    for e in [
        CoordError::Empty,
        CoordError::TooLong,
        CoordError::Garbage,
        CoordError::Shape,
        CoordError::MixedUnits,
        CoordError::FractionNotLast,
        CoordError::MinutesSeconds,
        CoordError::OutOfRange,
        CoordError::Negative,
    ] {
        assert!(!e.code().is_empty() && !e.to_string().is_empty());
    }
}

#[test]
fn the_formats() {
    assert_eq!(format_ra(83.822083333, 1), "05h35m17.3s");
    assert_eq!(format_ra(0.0, 0), "00h00m00s");
    assert_eq!(format_ra(359.9999999, 0), "00h00m00s"); // rounds up to 24 h, which is 0
    assert_eq!(format_ra(-15.0, 0), "23h00m00s");
    assert_eq!(format_ra(f64::NAN, 1), "");
    assert_eq!(format_dec(-5.391111, 1), "-05\u{b0}23\u{2032}28.0\u{2033}");
    assert_eq!(format_dec(41.269167, 0), "+41\u{b0}16\u{2032}09\u{2033}");
    assert_eq!(format_dec(-0.0, 0), "-00\u{b0}00\u{2032}00\u{2033}");
    assert_eq!(format_dec(0.0, 2), "+00\u{b0}00\u{2032}00.00\u{2033}");
    assert_eq!(format_dec(-0.00001, 0), "-00\u{b0}00\u{2032}00\u{2033}");
    assert_eq!(format_dec(90.0, 0), "+90\u{b0}00\u{2032}00\u{2033}");
    assert_eq!(format_dec(95.0, 0), "+90\u{b0}00\u{2032}00\u{2033}");
    assert_eq!(format_degrees(83.822083333, 3), "83.822");
    assert_eq!(format_degrees(-0.0, 1), "-0.0");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]
    // what is written can be read back, to the rounding of the written seconds
    #[test]
    fn right_ascension_round_trips(deg in 0.0..360.0f64, d in 0u32..=3) {
        let t = format_ra(deg, d);
        let back = parse_ra(&t).unwrap();
        let tol = 0.5 / 10f64.powi(d as i32) / 3600.0 * 15.0 + 1e-9;
        let diff = ((back - deg).abs()).min(360.0 - (back - deg).abs());
        prop_assert!(diff <= tol, "{deg} -> {t} -> {back}");
        prop_assert!((0.0..360.0).contains(&back));
    }
    #[test]
    fn declination_round_trips_with_its_sign(deg in -90.0..=90.0f64, d in 0u32..=2) {
        let t = format_dec(deg, d);
        let back = parse_dec(&t).unwrap();
        let tol = 0.5 / 10f64.powi(d as i32) / 3600.0 + 1e-9;
        prop_assert!((back - deg).abs() <= tol, "{deg} -> {t} -> {back}");
        prop_assert_eq!(back.is_sign_negative(), deg.is_sign_negative(), "{} -> {}", deg, t);
    }
    #[test]
    fn decimal_degrees_round_trip(deg in -90.0..=90.0f64) {
        let t = format_degrees(deg, 8);
        prop_assert!((parse_dec(&t).unwrap() - deg).abs() <= 1e-8);
        prop_assert!((parse_degrees(&t).unwrap() - deg).abs() <= 1e-8);
    }
    // the sexagesimal forms agree with the arithmetic
    #[test]
    fn the_fields_are_what_they_say(h in 0u32..24, m in 0u32..60, s in 0.0..59.999f64) {
        let s = (s * 1000.0).round() / 1000.0;
        let t = format!("{h:02}h{m:02}m{s:06.3}s");
        let want = (h as f64 + m as f64 / 60.0 + s / 3600.0) * 15.0;
        prop_assert!((parse_ra(&t).unwrap() - want).abs() < 1e-9, "{t}");
        let t2 = format!("{h}:{m}:{s}");
        prop_assert!((parse_ra(&t2).unwrap() - want).abs() < 1e-9, "{t2}");
    }
    // never a panic, whatever is typed; and an answer is always in range
    #[test]
    fn nothing_typed_panics(s in "\\PC{0,80}") {
        if let Ok(v) = parse_ra(&s) { prop_assert!((0.0..360.0).contains(&v)); }
        if let Ok(v) = parse_dec(&s) { prop_assert!((-90.0..=90.0).contains(&v)); }
        if let Ok(v) = parse_degrees(&s) { prop_assert!((-360.0..=360.0).contains(&v)); }
    }
    #[test]
    fn nothing_made_of_the_likely_characters_panics(s in "[0-9hHmMsSdD:.,+\\-\u{2212}\u{b0}\u{2032}\u{2033}'\" ]{0,40}") {
        if let Ok(v) = parse_ra(&s) { prop_assert!((0.0..360.0).contains(&v)); }
        if let Ok(v) = parse_dec(&s) { prop_assert!((-90.0..=90.0).contains(&v)); }
    }
    #[test]
    fn formatting_any_number_never_panics(x in prop::num::f64::ANY, d in 0u32..10) {
        let _ = (format_ra(x, d), format_dec(x, d), format_degrees(x, d));
    }
}

#[test]
fn a_bare_ra_up_to_24_is_ambiguous_and_the_caller_chooses_the_unit() {
    // 5.5 is 82.5 degrees as hours and 5.5 degrees as degrees: never guessed
    assert_eq!(parse_ra("5.5"), Err(CoordError::AmbiguousUnit));
    assert_eq!(parse_ra("24"), Err(CoordError::AmbiguousUnit));
    assert_eq!(parse_ra("0.0001"), Err(CoordError::AmbiguousUnit));
    assert!(near(
        parse_ra_with("5.5", BareUnit::Hours).unwrap(),
        82.5,
        1e-12
    ));
    assert!(near(
        parse_ra_with("5.5", BareUnit::Degrees).unwrap(),
        5.5,
        1e-12
    ));
    assert_eq!(parse_ra_with("24", BareUnit::Hours), Ok(0.0));
    assert_eq!(
        parse_ra_with("25", BareUnit::Hours),
        Err(CoordError::OutOfRange)
    );
    // what is not ambiguous stays as it was: zero, above 24 (only degrees), a unit mark, several fields
    assert_eq!(parse_ra("0"), Ok(0.0));
    assert!(near(parse_ra("24.5").unwrap(), 24.5, 1e-12));
    assert!(near(parse_ra("5.5h").unwrap(), 82.5, 1e-12));
    assert!(near(parse_ra("5.5d").unwrap(), 5.5, 1e-12));
    assert!(near(parse_ra("5 30").unwrap(), 82.5, 1e-12));
    // the error has a code and a message for the host
    assert_eq!(CoordError::AmbiguousUnit.code(), "ambiguous_unit");
}

#[test]
fn a_bare_number_in_hours_is_always_fifteen_times_the_same_number_in_degrees() {
    let mut v = 0.05;
    while v <= 23.95 {
        let text = format!("{v:.3}");
        let (h, d) = (
            parse_ra_with(&text, BareUnit::Hours).unwrap(),
            parse_ra_with(&text, BareUnit::Degrees).unwrap(),
        );
        assert!(near(h, d * 15.0, 1e-9), "{text}");
        assert_eq!(parse_ra(&text), Err(CoordError::AmbiguousUnit), "{text}");
        v += 0.37;
    }
}
