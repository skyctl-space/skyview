//! Typed coordinates: parse and format right ascension (hours, minutes, seconds, or decimal degrees) and declination (degrees,
//! arc-minutes, arc-seconds, or decimal degrees). Pure and total: any text gives a value or a [`CoordError`], never a panic. The
//! host's form and the component use these same functions (through the wasm API), so a typed value means the same to both.
//!
//! Accepted for right ascension: `05h35m17.3s`, `5h 35m`, `5 35 17`, `05:35:17.3` (hours), `83.82`, `83.82d`, `83°49′` (degrees).
//! A bare number is degrees; two or three fields with spaces or colons, or any `h`, are hours. 24h and 360 degrees mean 0.
//! Accepted for declination: `-05:23:28`, `+41 16 09`, `-5°23′28.2″`, `-5d23m28s`, `-5.391`, `41.27`; the sign of a zero
//! declination is kept (`-00:30:00` is -0.5; `-00:00:00` is negative zero, `f64::is_sign_negative`), so a value just south of the
//! equator does not turn into one just north of it.

use std::fmt;

/// Why a text is not a coordinate. `code()` is stable and short, for the host's own messages and translations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoordError {
    Empty,
    TooLong,
    /// a character that is not part of a coordinate
    Garbage,
    /// more than three fields, a missing number, or units in the wrong order
    Shape,
    /// hours given for something that is an angle in degrees (a declination)
    MixedUnits,
    /// a fraction in a field that is not the last (`5.5 35 17`)
    FractionNotLast,
    /// minutes or seconds of 60 or more, or a number too large
    MinutesSeconds,
    /// outside 0 to 24 hours / 0 to 360 degrees (right ascension), or -90 to +90 degrees (declination)
    OutOfRange,
    /// a negative right ascension
    Negative,
    /// a bare number up to 24 for a right ascension: hours or degrees, the caller has to say (`parse_ra_with`)
    AmbiguousUnit,
}
impl CoordError {
    pub fn code(self) -> &'static str {
        match self {
            CoordError::Empty => "empty",
            CoordError::TooLong => "too_long",
            CoordError::Garbage => "garbage",
            CoordError::Shape => "shape",
            CoordError::MixedUnits => "mixed_units",
            CoordError::FractionNotLast => "fraction_not_last",
            CoordError::MinutesSeconds => "minutes_seconds",
            CoordError::OutOfRange => "out_of_range",
            CoordError::Negative => "negative",
            CoordError::AmbiguousUnit => "ambiguous_unit",
        }
    }
}
impl fmt::Display for CoordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CoordError::Empty => "nothing was typed",
            CoordError::TooLong => "too long for a coordinate",
            CoordError::Garbage => "a character that is not part of a coordinate",
            CoordError::Shape => "not a coordinate: use hours minutes seconds, degrees minutes seconds, or a decimal number",
            CoordError::MixedUnits => "hours and degrees are mixed",
            CoordError::FractionNotLast => "only the last number may have a fraction",
            CoordError::MinutesSeconds => "minutes and seconds are under 60",
            CoordError::OutOfRange => "out of range",
            CoordError::Negative => "a right ascension is not negative",
            CoordError::AmbiguousUnit => "a bare number up to 24 could be hours or degrees: add h or d, or choose the unit",
        })
    }
}
impl std::error::Error for CoordError {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Family {
    None,
    Hours,
    Degrees,
}
struct Parsed {
    negative: bool,
    nums: Vec<f64>,
    family: Family,
}

/// The unit mark at `c`, as (field slot it may follow, family it declares).
fn unit_mark(ch: char) -> Option<(usize, Family)> {
    match ch.to_ascii_lowercase() {
        'h' => Some((0, Family::Hours)),
        'd' | '\u{b0}' | '\u{ba}' | '\u{2da}' => Some((0, Family::Degrees)),
        'm' | '\'' | '\u{2032}' | '\u{b4}' | '\u{2019}' => Some((1, Family::None)),
        's' | '"' | '\u{2033}' | '\u{201d}' => Some((2, Family::None)),
        _ => None,
    }
}

fn scan(text: &str) -> Result<Parsed, CoordError> {
    let t = text.trim();
    if t.is_empty() {
        return Err(CoordError::Empty);
    }
    if t.len() > 64 {
        return Err(CoordError::TooLong);
    }
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    let mut negative = false;
    if matches!(c[0], '+' | '-' | '\u{2212}') {
        negative = c[0] != '+';
        i = 1;
    }
    let (mut nums, mut family) = (Vec::<f64>::new(), Family::None);
    let mut fraction_seen = false;
    loop {
        while i < c.len() && c[i].is_whitespace() {
            i += 1;
        }
        if i >= c.len() {
            break;
        }
        // a number: digits with at most one decimal point (a comma is accepted for it)
        let start = i;
        let (mut digits, mut points) = (0, 0);
        while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.' || c[i] == ',') {
            if c[i].is_ascii_digit() {
                digits += 1;
            } else {
                points += 1;
            }
            i += 1;
        }
        if i == start {
            return Err(CoordError::Garbage);
        }
        if digits == 0 || points > 1 {
            return Err(CoordError::Shape);
        }
        if fraction_seen {
            return Err(CoordError::FractionNotLast);
        }
        // digits to a number without the general float parser (which is large in the wasm): the mantissa is exact up to 15 digits
        let (mut mant, mut scale, mut after_point, mut used) = (0u64, 1.0f64, false, 0);
        for &ch in &c[start..i] {
            if ch.is_ascii_digit() {
                if used < 15 {
                    mant = mant * 10 + (ch as u64 - '0' as u64);
                    used += 1;
                    if after_point {
                        scale *= 10.0;
                    }
                } else if !after_point {
                    return Err(CoordError::MinutesSeconds);
                }
            } else {
                after_point = true;
            }
        }
        let v = mant as f64 / scale;
        fraction_seen = points == 1;
        let slot = nums.len();
        nums.push(v);
        if nums.len() > 3 {
            return Err(CoordError::Shape);
        }
        // an optional unit mark that belongs to this slot (`28''` with two primes closes the seconds, like `28"`)
        if i < c.len() {
            let prime = |k: usize| k < c.len() && matches!(c[k], '\'' | '\u{2032}');
            if slot == 2 && prime(i) && prime(i + 1) {
                i += 2;
            } else if let Some((at, fam)) = unit_mark(c[i]) {
                if at != slot {
                    return Err(CoordError::Shape);
                }
                if fam != Family::None {
                    family = fam;
                }
                i += 1;
            } else if !(c[i] == ':' || c[i].is_whitespace()) {
                return Err(CoordError::Garbage);
            }
        }
        if i < c.len() && c[i] == ':' {
            i += 1;
        }
    }
    if nums.is_empty() {
        return Err(CoordError::Shape);
    }
    Ok(Parsed {
        negative,
        nums,
        family,
    })
}

/// Hours, minutes, seconds (or degrees, arc-minutes, arc-seconds) to the first unit's decimal value, checking the inner fields.
fn sexagesimal(nums: &[f64]) -> Result<f64, CoordError> {
    let mut v = 0.0;
    let mut div = 1.0;
    for (k, &n) in nums.iter().enumerate() {
        if k > 0 && n >= 60.0 {
            return Err(CoordError::MinutesSeconds);
        }
        if k + 1 < nums.len() && n.fract() != 0.0 {
            return Err(CoordError::FractionNotLast);
        }
        v += n / div;
        div *= 60.0;
    }
    Ok(v)
}

/// What a bare number (no unit mark, one field) means for a right ascension. The caller decides: a CSV column's header says it, a
/// typed field has its own convention. Nothing here guesses (security review F4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BareUnit {
    Degrees,
    Hours,
}

/// A right ascension in decimal degrees, 0 up to but not including 360 (24h and 360 degrees give 0). A bare number from 0 (exclusive)
/// to 24 is `Err(AmbiguousUnit)`: `5.5` may be hours or degrees, 77 degrees apart, and both are valid coordinates. A bare number
/// above 24 can only be degrees; `0` is the same either way; a field with a unit mark or several fields is never ambiguous.
pub fn parse_ra(text: &str) -> Result<f64, CoordError> {
    parse_ra_inner(text, None)
}

/// As `parse_ra`, with the unit of a bare number given by the caller.
pub fn parse_ra_with(text: &str, bare: BareUnit) -> Result<f64, CoordError> {
    parse_ra_inner(text, Some(bare))
}

fn parse_ra_inner(text: &str, bare: Option<BareUnit>) -> Result<f64, CoordError> {
    let p = scan(text)?;
    if p.negative {
        // `-0` is still zero: only a real negative number is refused
        if p.nums.iter().any(|&n| n != 0.0) {
            return Err(CoordError::Negative);
        }
    }
    let hours = match p.family {
        Family::Hours => true,
        Family::Degrees => false,
        Family::None if p.nums.len() > 1 => true,
        Family::None => match bare {
            Some(u) => u == BareUnit::Hours,
            None => {
                let v = p.nums[0];
                if v > 0.0 && v <= 24.0 {
                    return Err(CoordError::AmbiguousUnit);
                }
                false
            }
        },
    };
    let v = sexagesimal(&p.nums)?;
    let deg = if hours { v * 15.0 } else { v };
    if !(0.0..=360.0).contains(&deg) {
        return Err(CoordError::OutOfRange);
    }
    Ok(if deg >= 360.0 { 0.0 } else { deg })
}

/// A declination in decimal degrees, -90 to +90. The sign of a zero is kept (`-0.0`).
pub fn parse_dec(text: &str) -> Result<f64, CoordError> {
    let p = scan(text)?;
    if p.family == Family::Hours {
        return Err(CoordError::MixedUnits);
    }
    let v = sexagesimal(&p.nums)?;
    if v > 90.0 {
        return Err(CoordError::OutOfRange);
    }
    Ok(if p.negative { -v } else { v })
}

/// Any angle in decimal degrees (a latitude, a longitude, a field angle): `+41.27`, `-5°23′28″`, `83 49 12`. -360 to 360 is accepted.
pub fn parse_degrees(text: &str) -> Result<f64, CoordError> {
    let p = scan(text)?;
    if p.family == Family::Hours {
        return Err(CoordError::MixedUnits);
    }
    let v = sexagesimal(&p.nums)?;
    if v > 360.0 {
        return Err(CoordError::OutOfRange);
    }
    Ok(if p.negative { -v } else { v })
}

/// `05h35m17.3s` for a right ascension in degrees (any value: it is wrapped to 0..360), `decimals` of a second (0 to 3). Not a
/// number gives an empty string.
pub fn format_ra(deg: f64, decimals: u32) -> String {
    if !deg.is_finite() {
        return String::new();
    }
    let d = decimals.min(3);
    let scale = 10u64.pow(d);
    let day = 24 * 3600 * scale;
    let n = ((deg.rem_euclid(360.0) / 15.0 * 3600.0 * scale as f64).round() as u64) % day;
    let (secs, frac) = (n / scale, n % scale);
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if d == 0 {
        format!("{h:02}h{m:02}m{s:02}s")
    } else {
        format!("{h:02}h{m:02}m{s:02}.{frac:0w$}s", w = d as usize)
    }
}

/// `+41°16′09.0″` for a declination in degrees (held to -90..90), `decimals` of an arc-second (0 to 2). The sign is always written,
/// `-` for a negative number and for negative zero.
pub fn format_dec(deg: f64, decimals: u32) -> String {
    if !deg.is_finite() {
        return String::new();
    }
    let d = decimals.min(2);
    let scale = 10u64.pow(d);
    let neg = deg.is_sign_negative();
    let n = (deg.abs().min(90.0) * 3600.0 * scale as f64).round() as u64;
    let (secs, frac) = (n / scale, n % scale);
    let (g, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    let sign = if neg { '-' } else { '+' };
    if d == 0 {
        format!("{sign}{g:02}\u{b0}{m:02}\u{2032}{s:02}\u{2033}")
    } else {
        format!(
            "{sign}{g:02}\u{b0}{m:02}\u{2032}{s:02}.{frac:0w$}\u{2033}",
            w = d as usize
        )
    }
}

/// Decimal degrees with `decimals` places (0 to 8): `83.82207`.
pub fn format_degrees(deg: f64, decimals: u32) -> String {
    if !deg.is_finite() {
        return String::new();
    }
    format!("{:.*}", decimals.min(8) as usize, deg)
}
