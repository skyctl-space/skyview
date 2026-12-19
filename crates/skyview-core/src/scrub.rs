//! The maths of the time slider: a position on a short track (-1 to 1) and a time offset in seconds, both ways.
//!
//! The track reaches `SPAN_S` (3 days) each side of the anchor time. The offset grows with the cube of the position, so the middle of the
//! track is fine (one step is about a minute near the anchor) and the ends are coarse (an hour a step), which is what scrubbing "a few
//! hours or a couple of days around now" needs. The result is snapped to a step that depends on how far it is: 1 minute within an hour,
//! 10 minutes within a day, 1 hour beyond. Pure functions, the same on every platform (no clock, no float functions beyond `cbrt`).

/// How far the track reaches each side of the anchor, in seconds (3 days).
pub const SPAN_S: f64 = 3.0 * 86400.0;

/// The snap step in seconds for an offset of this size.
pub fn snap_step(offset_s: f64) -> f64 {
    let a = offset_s.abs();
    if a < 3600.0 {
        60.0
    } else if a < 86400.0 {
        600.0
    } else {
        3600.0
    }
}

/// The time offset (seconds, negative is the past) for a track position; the position is clamped to -1..=1, a non-finite one is 0.
pub fn offset_for(pos: f64) -> f64 {
    if !pos.is_finite() {
        return 0.0;
    }
    let p = pos.clamp(-1.0, 1.0);
    let raw = SPAN_S * p * p * p;
    let step = snap_step(raw);
    (raw / step).round() * step
}

/// The track position (-1..=1) for an offset in seconds (clamped to the track; a non-finite offset is the middle).
pub fn position_for(offset_s: f64) -> f64 {
    if !offset_s.is_finite() {
        return 0.0;
    }
    (offset_s.clamp(-SPAN_S, SPAN_S) / SPAN_S).cbrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_is_now_and_the_ends_are_three_days() {
        assert_eq!(offset_for(0.0), 0.0);
        assert_eq!(offset_for(1.0), SPAN_S);
        assert_eq!(offset_for(-1.0), -SPAN_S);
        assert_eq!(offset_for(7.0), SPAN_S, "clamped");
        assert_eq!(offset_for(f64::NAN), 0.0);
        assert_eq!(position_for(f64::INFINITY), 0.0);
    }
    #[test]
    fn it_is_odd_and_never_goes_backwards() {
        let mut last = f64::NEG_INFINITY;
        for k in -1000..=1000 {
            let p = k as f64 / 1000.0;
            let o = offset_for(p);
            assert_eq!(o, -offset_for(-p), "odd at {p}");
            assert!(o >= last, "monotonic at {p}");
            last = o;
        }
    }
    #[test]
    fn the_result_sits_on_its_step() {
        for k in -1000..=1000 {
            let o = offset_for(k as f64 / 1000.0);
            assert_eq!(o % snap_step(o), 0.0, "{o} is not on a step");
        }
        assert_eq!(snap_step(0.0), 60.0);
        assert_eq!(snap_step(7200.0), 600.0);
        assert_eq!(snap_step(-200000.0), 3600.0);
    }
    #[test]
    fn the_inverse_comes_back_to_the_same_step() {
        for h in [-72.0, -30.0, -5.0, -0.5, 0.0, 0.25, 2.0, 24.0, 71.0, 72.0] {
            let o = h * 3600.0;
            let back = offset_for(position_for(o));
            assert!(
                (back - o).abs() <= snap_step(o),
                "{h} h came back as {} s",
                back
            );
        }
        assert_eq!(position_for(10.0 * SPAN_S), 1.0, "past the end is the end");
    }
    #[test]
    fn near_the_middle_a_step_is_small() {
        // 0.05 of the track is 0.000125 of three days: 32 s, which snaps to the nearest minute
        assert!(offset_for(0.05).abs() <= 60.0);
        // half the track is an eighth of three days: 9 hours
        assert_eq!(offset_for(0.5), 9.0 * 3600.0);
    }
}
