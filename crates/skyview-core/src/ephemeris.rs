//! Time and the bodies of the solar system: the Julian date of a clock time, sidereal time, and the place in the sky of the Sun, the Moon and the
//! planets Mercury to Neptune, for a time and (optionally) an observer. Pure: no clock, no browser, nothing read.
//!
//! Where the numbers come from (clean-room: published algorithms only, written from the formulas; nothing is taken from Stellarium or any other
//! planetarium program):
//!
//! - Sidereal time: Meeus, "Astronomical Algorithms" (2nd ed.), chapter 12 (formula 12.4). The nutation, for the apparent sidereal time and the
//!   Moon's apparent place, is the four-term series of chapter 22 (about 0.5 arcsecond).
//! - The Sun and the planets: the JPL "Keplerian Elements for Approximate Positions of the Major Planets" (E. M. Standish, Solar System Dynamics Group,
//!   table 1, valid 1800 to 2050), a published table of orbital elements and their rates. The Sun is minus the Earth-Moon barycentre's heliocentric
//!   position. Light time is allowed for the planets; aberration, nutation and refraction are not.
//! - The Moon: Meeus chapter 47 (see `lunar`), with the topocentric parallax of chapter 40 when an observer is given.
//! - The illuminated fraction and the position angle of the bright limb: Meeus chapter 48.
//!
//! Accuracy (stated, and tested against published values in the tests below and in `tests/ephemeris.rs`): the positions are the astrometric J2000 place
//! (the frame of the star catalogue), geocentric unless an observer is given (then the Moon only is topocentric: its parallax is up to a degree, the
//! planets' at most 30 arcseconds). Sun: better than 0.01 degree (36 arcseconds). Moon: about 10 arcseconds in longitude before the time scale is
//! counted: the time (UT to dynamical time, delta T) is a polynomial good to a few seconds, which is 1 to 2 arcseconds for the Moon. Planets: the
//! table's own error, a few arcminutes at most for Mercury to Saturn and up to about 10 arcminutes for Uranus and Neptune in 1800 to 2050, which is far
//! below what a star chart shows (a pixel is about 3 arcminutes at a 30 degree field on a phone). Outside 1800 to 2050 the planets slowly get worse; the
//! functions still answer.

use crate::lunar;
use crate::Body;
pub(crate) const J2000: f64 = 2_451_545.0;
pub(crate) const AU_KM: f64 = 149_597_870.7;
const EARTH_RADIUS_KM: f64 = 6378.137;
const MOON_K: f64 = 0.2725076;
const SUN_RADIUS_KM: f64 = 695_700.0;
/// Obliquity of the ecliptic at J2000 (IAU 1976), degrees.
const EPS_J2000_DEG: f64 = 23.439_291_11;
/// Light time for one astronomical unit, in days.
const LIGHT_DAY_PER_AU: f64 = 0.005_775_518_3;

/// The Julian date (UT, the clock's UTC to within a second) of a time in milliseconds since 1970-01-01T00:00:00Z.
pub fn jd_from_ms(ms: f64) -> f64 {
    ms / 86_400_000.0 + 2_440_587.5
}

/// The time in milliseconds since 1970 of a Julian date.
pub fn ms_from_jd(jd: f64) -> f64 {
    (jd - 2_440_587.5) * 86_400_000.0
}

/// Dynamical time minus universal time, in seconds, for a Julian date. 1986 to 2005: the polynomial of Espenak and Meeus (NASA Eclipse Web Site,
/// "Polynomial expressions for delta T"). 2005 onwards: straight lines between the measured values published by the IERS and the USNO (64.7 s in
/// 2005, 66.1 in 2010, 67.6 in 2015, 69.4 in 2020, 69.2 in 2025), and a guess of +0.3 s a year after that (the Earth's rotation is not predictable
/// further: a few seconds either way by 2050). Before 1986: the long-term parabola of Morrison and Stephenson. For the Moon a second of time is half
/// an arcsecond: the error is invisible at any scale a star chart has.
pub fn delta_t_seconds(jd: f64) -> f64 {
    let y = 2000.0 + (jd - J2000) / 365.25;
    const KNOWN: [(f64, f64); 5] = [
        (2005.0, 64.7),
        (2010.0, 66.1),
        (2015.0, 67.6),
        (2020.0, 69.4),
        (2025.0, 69.2),
    ];
    if y >= 2025.0 {
        69.2 + 0.3 * (y - 2025.0)
    } else if y >= 2005.0 {
        let k = KNOWN
            .windows(2)
            .find(|w| y < w[1].0)
            .unwrap_or(&KNOWN[3..5]);
        k[0].1 + (k[1].1 - k[0].1) * (y - k[0].0) / (k[1].0 - k[0].0)
    } else if y >= 1986.0 {
        let t = y - 2000.0;
        63.86
            + t * (0.3345
                + t * (-0.060374 + t * (0.0017275 + t * (0.000651814 + t * 0.00002373599))))
    } else {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    }
}

/// Julian centuries of 36525 days since J2000 (the `T` of Meeus).
fn centuries(jd: f64) -> f64 {
    (jd - J2000) / 36525.0
}

/// The mean obliquity of the ecliptic of the date in degrees (Meeus 22.2; the arcseconds are the book's).
pub fn mean_obliquity_deg(jd: f64) -> f64 {
    let t = centuries(jd);
    (84381.448 + t * (-46.8150 + t * (-0.00059 + t * 0.001813))) / 3600.0
}

/// The nutation in longitude and in obliquity, in arcseconds: the four largest terms of the series of Meeus chapter 22 (about 0.5 arcsecond).
pub fn nutation_arcsec(jd: f64) -> (f64, f64) {
    let t = centuries(jd);
    let om = (125.04452 - 1934.136261 * t).to_radians();
    let l = (280.4665 + 36000.7698 * t).to_radians();
    let lp = (218.3165 + 481267.8813 * t).to_radians();
    let dpsi = -17.20 * om.sin() - 1.32 * (2.0 * l).sin() - 0.23 * (2.0 * lp).sin()
        + 0.21 * (2.0 * om).sin();
    let deps = 9.20 * om.cos() + 0.57 * (2.0 * l).cos() + 0.10 * (2.0 * lp).cos()
        - 0.09 * (2.0 * om).cos();
    (dpsi, deps)
}

/// The mean sidereal time at Greenwich in degrees for a Julian date in UT (Meeus 12.4).
pub fn gmst_deg(jd_ut: f64) -> f64 {
    let d = jd_ut - J2000;
    let t = d / 36525.0;
    (280.460_618_37 + 360.985_647_366_29 * d + 0.000_387_933 * t * t - t * t * t / 38_710_000.0)
        .rem_euclid(360.0)
}

/// The apparent local sidereal time in degrees at a time (milliseconds since 1970) for an east longitude in degrees: the mean time plus the
/// equation of the equinoxes (the nutation in longitude times the cosine of the obliquity, about a second at most).
pub fn lst_deg(ms: f64, lon_east_deg: f64) -> f64 {
    let jd = jd_from_ms(ms);
    let jde = jd + delta_t_seconds(jd) / 86_400.0;
    let (dpsi, deps) = nutation_arcsec(jde);
    let eps = mean_obliquity_deg(jde) + deps / 3600.0;
    (gmst_deg(jd) + dpsi * eps.to_radians().cos() / 3600.0 + lon_east_deg).rem_euclid(360.0)
}

/// An observer: latitude north and longitude east, degrees (the height is taken as zero).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub lat_deg: f64,
    pub lon_deg: f64,
}

/// Orbital elements at J2000 and their change per Julian century: a (AU), e, I, L, long. perihelion, long. node (degrees). Standish, table 1.
struct Elements {
    a: [f64; 2],
    e: [f64; 2],
    i: [f64; 2],
    l: [f64; 2],
    w: [f64; 2],
    o: [f64; 2],
}

const EARTH: Elements = Elements {
    a: [1.00000261, 0.00000562],
    e: [0.01671123, -0.00004392],
    i: [-0.00001531, -0.01294668],
    l: [100.46457166, 35999.37244981],
    w: [102.93768193, 0.32327364],
    o: [0.0, 0.0],
};
const MERCURY: Elements = Elements {
    a: [0.38709927, 0.00000037],
    e: [0.20563593, 0.00001906],
    i: [7.00497902, -0.00594749],
    l: [252.25032350, 149472.67411175],
    w: [77.45779628, 0.16047689],
    o: [48.33076593, -0.12534081],
};
const VENUS: Elements = Elements {
    a: [0.72333566, 0.00000390],
    e: [0.00677672, -0.00004107],
    i: [3.39467605, -0.00078890],
    l: [181.97909950, 58517.81538729],
    w: [131.60246718, 0.00268329],
    o: [76.67984255, -0.27769418],
};
const MARS: Elements = Elements {
    a: [1.52371034, 0.00001847],
    e: [0.09339410, 0.00007882],
    i: [1.84969142, -0.00813131],
    l: [-4.55343205, 19140.30268499],
    w: [-23.94362959, 0.44441088],
    o: [49.55953891, -0.29257343],
};
const JUPITER: Elements = Elements {
    a: [5.20288700, -0.00011607],
    e: [0.04838624, -0.00013253],
    i: [1.30439695, -0.00183714],
    l: [34.39644051, 3034.74612775],
    w: [14.72847983, 0.21252668],
    o: [100.47390909, 0.20469106],
};
const SATURN: Elements = Elements {
    a: [9.53667594, -0.00125060],
    e: [0.05386179, -0.00050991],
    i: [2.48599187, 0.00193609],
    l: [49.95424423, 1222.49362201],
    w: [92.59887831, -0.41897216],
    o: [113.66242448, -0.28867794],
};
const URANUS: Elements = Elements {
    a: [19.18916464, -0.00196176],
    e: [0.04725744, -0.00004397],
    i: [0.77263783, -0.00242939],
    l: [313.23810451, 428.48202785],
    w: [170.95427630, 0.40805281],
    o: [74.01692503, 0.04240589],
};
const NEPTUNE: Elements = Elements {
    a: [30.06992276, 0.00026291],
    e: [0.00859048, 0.00005105],
    i: [1.77004347, 0.00035372],
    l: [-55.12002969, 218.45945325],
    w: [44.96476227, -0.32241464],
    o: [131.78422574, -0.00508664],
};

/// The planets in order from the Sun: name, elements, the equatorial radius of the globe (km, rings excluded).
const PLANETS: [(&str, &Elements, f64); 7] = [
    ("Mercury", &MERCURY, 2439.7),
    ("Venus", &VENUS, 6051.8),
    ("Mars", &MARS, 3396.2),
    ("Jupiter", &JUPITER, 71492.0),
    ("Saturn", &SATURN, 60268.0),
    ("Uranus", &URANUS, 25559.0),
    ("Neptune", &NEPTUNE, 24764.0),
];

/// The ids the component gives its own bodies (`BODY_ID_BASE` is added by the draw list): the Sun, the Moon, then the planets in the order above.
pub const ID_SUN: u32 = 1;
pub const ID_MOON: u32 = 2;
pub const ID_FIRST_PLANET: u32 = 3;

pub(crate) type Vec3 = [f64; 3];

pub(crate) fn norm(v: Vec3) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Heliocentric rectangular coordinates, ecliptic and equinox J2000, AU, at `t` Julian centuries since J2000.
fn heliocentric(el: &Elements, t: f64) -> Vec3 {
    let at = |p: [f64; 2]| p[0] + p[1] * t;
    let (a, e, inc, l, w, o) = (
        at(el.a),
        at(el.e),
        at(el.i).to_radians(),
        at(el.l),
        at(el.w),
        at(el.o).to_radians(),
    );
    // the mean anomaly in -180..180 degrees, Kepler's equation by Newton's method (e is below 0.21 for all of them)
    let mut m = (l - w).rem_euclid(360.0);
    if m > 180.0 {
        m -= 360.0;
    }
    let m = m.to_radians();
    let mut ea = m + e * m.sin();
    for _ in 0..12 {
        let d = (ea - e * ea.sin() - m) / (1.0 - e * ea.cos());
        ea -= d;
        if d.abs() < 1e-13 {
            break;
        }
    }
    let (xp, yp) = (a * (ea.cos() - e), a * (1.0 - e * e).sqrt() * ea.sin());
    let om = (w - at(el.o)).to_radians(); // argument of the perihelion
    let (co, so, ci, si, cw, sw) = (o.cos(), o.sin(), inc.cos(), inc.sin(), om.cos(), om.sin());
    [
        (cw * co - sw * so * ci) * xp + (-sw * co - cw * so * ci) * yp,
        (cw * so + sw * co * ci) * xp + (-sw * so + cw * co * ci) * yp,
        sw * si * xp + cw * si * yp,
    ]
}

/// A vector from ecliptic J2000 to equatorial J2000 axes.
pub(crate) fn ecl_to_eq(v: Vec3) -> Vec3 {
    let (s, c) = EPS_J2000_DEG.to_radians().sin_cos();
    [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c]
}

pub(crate) fn ra_dec_deg(v: Vec3) -> (f64, f64) {
    (
        v[1].atan2(v[0]).to_degrees().rem_euclid(360.0),
        v[2].atan2(v[0].hypot(v[1])).to_degrees(),
    )
}

/// The geocentric equatorial J2000 vector (AU) of the Sun at the dynamical Julian date `jde`.
pub fn sun_vector(jde: f64) -> Vec3 {
    let e = heliocentric(&EARTH, centuries(jde));
    ecl_to_eq([-e[0], -e[1], -e[2]])
}

/// The Moon's geocentric equatorial J2000 vector (AU) at `jde`: the series' longitude is of the mean equinox of the date, so the general precession in
/// longitude is taken off (the ecliptic's own slow tilt, about 12 arcseconds by 2026, is left out).
pub fn moon_vector(jde: f64) -> Vec3 {
    let (lon, lat, dist_km) = lunar::ecliptic_of_date(jde);
    let t = centuries(jde);
    let p = (5028.796195 * t + 1.1054348 * t * t) / 3600.0;
    let (lo, la) = ((lon - p).to_radians(), lat.to_radians());
    let r = dist_km / AU_KM;
    ecl_to_eq([
        r * la.cos() * lo.cos(),
        r * la.cos() * lo.sin(),
        r * la.sin(),
    ])
}

/// A planet: the geocentric equatorial J2000 vector (AU, light time allowed for), and the distances (heliocentric r, geocentric delta) in AU.
fn planet_vector(el: &Elements, jde: f64) -> (Vec3, f64, f64, f64) {
    let t = centuries(jde);
    let e = heliocentric(&EARTH, t);
    let r_earth = norm(e);
    let mut tau = 0.0; // light time, days
    let mut g = [0.0; 3];
    let mut p = [0.0; 3];
    for _ in 0..3 {
        p = heliocentric(el, t - tau / 36525.0);
        g = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
        tau = norm(g) * LIGHT_DAY_PER_AU;
    }
    (ecl_to_eq(g), norm(p), norm(g), r_earth)
}

/// Where planet `k` of `PLANETS` is and which way the Sun lies from it, for the satellites that circle it (`moons`): the geocentric equatorial J2000
/// vector (AU, light time allowed for), the unit vector from the planet toward the Sun, the light time in days and the globe's equatorial radius (km).
pub(crate) struct PlanetGeom {
    pub geo: Vec3,
    pub to_sun: Vec3,
    pub tau_days: f64,
    pub radius_km: f64,
}
pub(crate) fn planet_geom(k: usize, jde: f64) -> PlanetGeom {
    let (_, el, radius_km) = PLANETS[k];
    let t = centuries(jde);
    let e = heliocentric(&EARTH, t);
    let mut tau = 0.0;
    let mut g = [0.0; 3];
    let mut p = [0.0; 3];
    for _ in 0..3 {
        p = heliocentric(el, t - tau / 36525.0);
        g = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
        tau = norm(g) * LIGHT_DAY_PER_AU;
    }
    let n = norm(p);
    PlanetGeom {
        geo: ecl_to_eq(g),
        to_sun: ecl_to_eq([-p[0] / n, -p[1] / n, -p[2] / n]),
        tau_days: tau,
        radius_km,
    }
}

/// The position angle of the bright limb of a body (degrees, from north through east) for the body and the Sun (right ascension and declination in
/// degrees): Meeus 48.5.
fn bright_limb_deg(ra: f64, dec: f64, sun_ra: f64, sun_dec: f64) -> f64 {
    let (a, d, a0, d0) = (
        ra.to_radians(),
        dec.to_radians(),
        sun_ra.to_radians(),
        sun_dec.to_radians(),
    );
    let y = d0.cos() * (a0 - a).sin();
    let x = d0.sin() * d.cos() - d0.cos() * d.sin() * (a0 - a).cos();
    y.atan2(x).to_degrees().rem_euclid(360.0)
}

/// The shift of the Moon's right ascension and declination (degrees) that an observer's parallax makes (Meeus chapter 40), from the Moon's apparent place
/// of the date (degrees), its distance (km) and the observer's apparent local sidereal time (degrees).
fn parallax_shift_deg(
    ra_date: f64,
    dec_date: f64,
    dist_km: f64,
    place: Place,
    lst: f64,
) -> (f64, f64) {
    let (lat, d, h) = (
        place.lat_deg.to_radians(),
        dec_date.to_radians(),
        (lst - ra_date).to_radians(),
    );
    let u = (0.996_647_19 * lat.tan()).atan(); // the reduced latitude (the Earth's flattening is 1/298.26)
    let (rs, rc) = (0.996_647_19 * u.sin(), u.cos());
    let sin_pi = (EARTH_RADIUS_KM / dist_km).min(1.0);
    let da = (-rc * sin_pi * h.sin()).atan2(d.cos() - rc * sin_pi * h.cos());
    let d2 = ((d.sin() - rs * sin_pi) * da.cos()).atan2(d.cos() - rc * sin_pi * h.cos());
    (da.to_degrees(), (d2 - d).to_degrees())
}

/// The Sun, the Moon and the planets Mercury to Neptune at a time (milliseconds since 1970, UTC) for an optional observer.
///
/// Right ascension and declination are J2000 (the frame of the pack's stars); `size_deg` is the apparent diameter; `phase` the illuminated fraction;
/// `limb_deg` the position angle of the bright limb (from north through east; not given for the Sun). The Moon is topocentric when `place` is given.
pub fn bodies_at(ms: f64, place: Option<Place>) -> Vec<Body> {
    let jd = jd_from_ms(ms);
    let jde = jd + delta_t_seconds(jd) / 86_400.0;
    bodies_at_jde(jde, jd, place)
}

/// `bodies_at` for a Julian ephemeris day (dynamical time) and the matching universal time (`jd_ut`, needed only for the observer's sidereal time).
pub fn bodies_at_jde(jde: f64, jd_ut: f64, place: Option<Place>) -> Vec<Body> {
    let mut out = Vec::with_capacity(9);
    let sun = sun_vector(jde);
    let sun_dist_au = norm(sun);
    let (sun_ra, sun_dec) = ra_dec_deg(sun);
    out.push(Body {
        id: ID_SUN,
        name: "Sun".into(),
        kind: "sun".into(),
        ra_deg: sun_ra,
        dec_deg: sun_dec,
        size_deg: 2.0 * (SUN_RADIUS_KM / (sun_dist_au * AU_KM)).asin().to_degrees(),
        phase: 1.0,
        limb_deg: None,
        image: None,
    });
    // the Moon
    let mv = moon_vector(jde);
    let (mut m_ra, mut m_dec) = ra_dec_deg(mv);
    let dist_km = norm(mv) * AU_KM;
    if let Some(pl) = place {
        // the apparent place of the date (true equinox: nutation added) is what the hour angle and the parallax need
        let (lon, lat, _) = lunar::ecliptic_of_date(jde);
        let (dpsi, deps) = nutation_arcsec(jde);
        let eps = (mean_obliquity_deg(jde) + deps / 3600.0).to_radians();
        let (l, b) = ((lon + dpsi / 3600.0).to_radians(), lat.to_radians());
        let ra_d = (l.sin() * eps.cos() - b.tan() * eps.sin())
            .atan2(l.cos())
            .to_degrees()
            .rem_euclid(360.0);
        let dec_d = (b.sin() * eps.cos() + b.cos() * eps.sin() * l.sin())
            .asin()
            .to_degrees();
        let lst = lst_deg(ms_from_jd(jd_ut), pl.lon_deg);
        let (da, dd) = parallax_shift_deg(ra_d, dec_d, dist_km, pl, lst);
        m_ra = (m_ra + da).rem_euclid(360.0);
        m_dec = (m_dec + dd).clamp(-90.0, 90.0);
    }
    // the elongation and phase angle from the geocentric directions (Meeus 48.2 and 48.3)
    let cos_psi = (mv[0] * sun[0] + mv[1] * sun[1] + mv[2] * sun[2]) / (norm(mv) * sun_dist_au);
    let psi = cos_psi.clamp(-1.0, 1.0).acos();
    let i = (sun_dist_au * AU_KM * psi.sin()).atan2(dist_km - sun_dist_au * AU_KM * psi.cos());
    let (g_ra, g_dec) = ra_dec_deg(mv);
    out.push(Body {
        id: ID_MOON,
        name: "Moon".into(),
        kind: "moon".into(),
        ra_deg: m_ra,
        dec_deg: m_dec,
        size_deg: 2.0 * (MOON_K * EARTH_RADIUS_KM / dist_km).asin().to_degrees(),
        phase: (1.0 + i.cos()) / 2.0,
        limb_deg: Some(bright_limb_deg(g_ra, g_dec, sun_ra, sun_dec)),
        image: None,
    });
    for (k, (name, el, radius_km)) in PLANETS.iter().enumerate() {
        let (g, r, delta, r_earth) = planet_vector(el, jde);
        let (ra, dec) = ra_dec_deg(g);
        let cos_i =
            ((r * r + delta * delta - r_earth * r_earth) / (2.0 * r * delta)).clamp(-1.0, 1.0);
        out.push(Body {
            id: ID_FIRST_PLANET + k as u32,
            name: (*name).into(),
            kind: "planet".into(),
            ra_deg: ra,
            dec_deg: dec,
            size_deg: 2.0 * (radius_km / (delta * AU_KM)).atan().to_degrees(),
            phase: (1.0 + cos_i) / 2.0,
            limb_deg: Some(bright_limb_deg(ra, dec, sun_ra, sun_dec)),
            image: None,
        });
    }
    out
}

/// `bodies_at` as the JSON the component's `set_bodies` reads (`[{id, name, kind, ra_deg, dec_deg, size_deg, phase, limb_deg}]`).
pub fn bodies_json(ms: f64, place: Option<Place>) -> String {
    serde_json::to_string(&bodies_at(ms, place)).unwrap_or_else(|_| "[]".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Angular separation in degrees.
    fn sep(a: (f64, f64), b: (f64, f64)) -> f64 {
        let (r1, d1, r2, d2) = (
            a.0.to_radians(),
            a.1.to_radians(),
            b.0.to_radians(),
            b.1.to_radians(),
        );
        (d1.sin() * d2.sin() + d1.cos() * d2.cos() * (r1 - r2).cos())
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    }

    fn ms_utc(y: i64, mo: i64, d: i64, h: i64, mi: i64) -> f64 {
        let (y2, m2) = if mo <= 2 {
            (y - 1, mo + 9)
        } else {
            (y, mo - 3)
        };
        let era = y2.div_euclid(400);
        let yoe = y2 - era * 400;
        let doy = (153 * m2 + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        (((era * 146097 + doe - 719468) * 86400 + h * 3600 + mi * 60) * 1000) as f64
    }

    fn by_name(v: &[Body], n: &str) -> Body {
        v.iter().find(|b| b.name == n).cloned().unwrap()
    }

    /// The position of a body of the date's equinox (to compare with an almanac's apparent place): precession from J2000.
    fn of_date(b: &Body, jd: f64) -> (f64, f64) {
        let (r, d) =
            crate::userobjects::precess(b.ra_deg.to_radians(), b.dec_deg.to_radians(), jd, true);
        (r.to_degrees(), d.to_degrees())
    }

    /// Meeus, example 12.a: 1987 April 10 at 0h UT: mean sidereal time at Greenwich 13h 10m 46.3668s, apparent 13h 10m 46.1351s.
    #[test]
    fn sidereal_time_meeus_12a() {
        let jd = 2_446_895.5;
        assert!(
            (gmst_deg(jd) - 197.693195).abs() < 2e-5,
            "mean {}",
            gmst_deg(jd)
        );
        let apparent = 15.0 * (13.0 + 10.0 / 60.0 + 46.1351 / 3600.0);
        // the time is 1987, delta T is a polynomial: the nutation changes by far less than a second of time in a minute
        assert!(
            (lst_deg(ms_from_jd(jd), 0.0) - apparent).abs() < 3e-4,
            "apparent {}",
            lst_deg(ms_from_jd(jd), 0.0)
        );
    }

    /// Meeus, example 12.b: 1987 April 10 at 19h 21m 00s UT: mean sidereal time 8h 34m 57.0896s.
    #[test]
    fn sidereal_time_meeus_12b() {
        let jd = 2_446_895.5 + (19.0 + 21.0 / 60.0) / 24.0;
        assert!((gmst_deg(jd) - 15.0 * (8.0 + 34.0 / 60.0 + 57.0896 / 3600.0)).abs() < 2e-5);
    }

    /// The local sidereal time runs 360.98564736629 degrees a day and follows the longitude one for one.
    #[test]
    fn local_sidereal_time_follows_time_and_longitude() {
        let t = ms_utc(2026, 12, 21, 4, 0);
        let a = lst_deg(t, 0.0);
        assert!(((lst_deg(t, 10.0) - a).rem_euclid(360.0) - 10.0).abs() < 1e-9);
        let day = (lst_deg(t + 86_400_000.0, 0.0) - a).rem_euclid(360.0);
        assert!((day - 0.985_647_366).abs() < 1e-3, "{day}");
        let hour = (lst_deg(t + 3_600_000.0, 0.0) - a).rem_euclid(360.0);
        assert!((hour - 15.041_068_6).abs() < 1e-3, "{hour}");
    }

    /// Meeus, example 22.a: 1987 April 10 0h TD: nutation in longitude -3.788", in obliquity +9.443"; mean obliquity 23 deg 26' 27.407".
    #[test]
    fn nutation_meeus_22a() {
        let (dpsi, deps) = nutation_arcsec(2_446_895.5);
        assert!((dpsi + 3.788).abs() < 0.5, "{dpsi}");
        assert!((deps - 9.443).abs() < 0.5, "{deps}");
        assert!(
            (mean_obliquity_deg(2_446_895.5) * 3600.0 - (23.0 * 3600.0 + 26.0 * 60.0 + 27.407))
                .abs()
                < 0.01
        );
    }

    /// Delta T: 58.3 s in 1992 (Meeus), 69.4 s in 2020 and about 69 s in the 2020s (IERS).
    #[test]
    fn delta_t_is_the_known_one() {
        assert!((delta_t_seconds(2_448_724.5) - 58.3).abs() < 1.0);
        let d = delta_t_seconds(jd_from_ms(ms_utc(2026, 12, 16, 0, 0)));
        assert!((d - 69.3).abs() < 1.5, "{d}");
    }

    /// Meeus, example 47.a: the Moon on 1992 April 12 at 0h TD: longitude 133.162655, latitude -3.229126, distance 368409.7 km (mean equinox of the
    /// date); the apparent right ascension 134.688470 and declination +13.768368 (nutation 16.595" in longitude) and the illuminated fraction 0.68
    /// (the book's example 48.a: 0.6786, bright limb at 285.0 degrees).
    #[test]
    fn the_moon_meeus_47a() {
        let (lon, lat, dist) = lunar::ecliptic_of_date(2_448_724.5);
        assert!(
            (lon - 133.162655).abs() < 2e-5
                && (lat + 3.229126).abs() < 2e-5
                && (dist - 368409.7).abs() < 0.2,
            "{lon} {lat} {dist}"
        );
        let (dpsi, deps) = nutation_arcsec(2_448_724.5);
        assert!((dpsi - 16.595).abs() < 0.5);
        let (l, b) = ((lon + dpsi / 3600.0).to_radians(), lat.to_radians());
        let eps = (mean_obliquity_deg(2_448_724.5) + deps / 3600.0).to_radians();
        let ra = (l.sin() * eps.cos() - b.tan() * eps.sin())
            .atan2(l.cos())
            .to_degrees()
            .rem_euclid(360.0);
        let dec = (b.sin() * eps.cos() + b.cos() * eps.sin() * l.sin())
            .asin()
            .to_degrees();
        assert!(
            sep((ra, dec), (134.688470, 13.768368)) < 0.001,
            "{ra} {dec}"
        );
    }

    /// Meeus, example 48.a: the Moon of 1992 April 12 0h TD is 0.6786 illuminated and its bright limb is at position angle 285.0 degrees (the book's
    /// values use the apparent places; ours the J2000 ones, so a little tolerance: 0.01 in the fraction, 1 degree in the angle).
    #[test]
    fn moon_phase_meeus_48a() {
        let jde = 2_448_724.5;
        let v = bodies_at_jde(jde, jde - delta_t_seconds(jde) / 86_400.0, None);
        let m = by_name(&v, "Moon");
        assert!((m.phase - 0.6786).abs() < 0.01, "phase {}", m.phase);
        assert!(
            (m.limb_deg.unwrap() - 285.0).abs() < 1.0,
            "limb {:?}",
            m.limb_deg
        );
    }

    /// Meeus, example 25.a: the Sun on 1992 October 13 at 0h TD: apparent right ascension 198.38083 degrees, declination -7.78507, distance 0.99766 AU.
    /// Ours is the astrometric place of the J2000 frame precessed to the date: no aberration (20.5") and no nutation (15"): 0.02 degree allowed.
    #[test]
    fn the_sun_meeus_25a() {
        let jde = 2_448_908.5;
        let v = bodies_at_jde(jde, jde - delta_t_seconds(jde) / 86_400.0, None);
        let s = by_name(&v, "Sun");
        let e = sep(of_date(&s, jde), (198.38083, -7.78507));
        assert!(e < 0.02, "{e} degrees");
        assert!((norm(sun_vector(jde)) - 0.99766).abs() < 3e-4);
        assert!((s.size_deg - 0.5355).abs() < 0.002, "{}", s.size_deg);
    }

    /// The equinoxes and solstices of 2026 (U.S. Naval Observatory, "Earth's Seasons"; to the minute): the Sun's ecliptic longitude of the date is 0,
    /// 90, 180 and 270 degrees. 0.02 degree is 29 minutes of the Sun's motion.
    #[test]
    fn the_seasons_of_2026() {
        for (when, lon) in [
            (ms_utc(2026, 3, 20, 14, 46), 0.0),
            (ms_utc(2026, 6, 21, 8, 24), 90.0),
            (ms_utc(2026, 9, 23, 0, 5), 180.0),
            (ms_utc(2026, 12, 21, 20, 50), 270.0),
        ] {
            let jd = jd_from_ms(when);
            let s = by_name(&bodies_at(when, None), "Sun");
            let (ra, dec) = of_date(&s, jd);
            let eps = mean_obliquity_deg(jd).to_radians();
            let (r, d) = (ra.to_radians(), dec.to_radians());
            let l = (r.sin() * eps.cos() + d.tan() * eps.sin())
                .atan2(r.cos())
                .to_degrees()
                .rem_euclid(360.0);
            let diff = ((l - lon + 180.0).rem_euclid(360.0)) - 180.0;
            assert!(diff.abs() < 0.02, "longitude {l} at the {lon} point");
        }
    }

    /// Meeus, example 33.a: Venus on 1992 December 20 at 0h TD: apparent right ascension 21h 04m 41.454s, declination -18 deg 53' 16.84". The table's
    /// own error is a few arcminutes: 0.1 degree allowed.
    #[test]
    fn venus_meeus_33a() {
        let jde = 2_448_976.5;
        let v = bodies_at_jde(jde, jde - delta_t_seconds(jde) / 86_400.0, None);
        let e = sep(
            of_date(&by_name(&v, "Venus"), jde),
            (
                15.0 * (21.0 + 4.0 / 60.0 + 41.454 / 3600.0),
                -(18.0 + 53.0 / 60.0 + 16.84 / 3600.0),
            ),
        );
        assert!(e < 0.1, "{e} degrees");
    }

    /// New Moon on 2000 January 6 at 18:14 UTC and full Moon on 2000 January 21 at 04:40 UTC (Meeus, chapter 49, and every almanac): the lit fraction
    /// is near 0 and near 1 within ten minutes of them, a day later it is a thin crescent and a thin gibbous.
    #[test]
    fn the_moon_phases_of_january_2000() {
        let at = |t: f64| by_name(&bodies_at(t, None), "Moon").phase;
        let new = ms_utc(2000, 1, 6, 18, 14);
        let full = ms_utc(2000, 1, 21, 4, 40);
        assert!(at(new) < 0.003, "new {}", at(new));
        assert!(at(full) > 0.997, "full {}", at(full));
        assert!(
            (0.003..0.05).contains(&at(new + 86_400_000.0)),
            "day 1 {}",
            at(new + 86_400_000.0)
        );
        assert!((0.95..1.0).contains(&at(full - 86_400_000.0)));
        // waxing: the Sun is west of the Moon, so the bright limb faces west (position angle 180 to 360, 285 degrees in Meeus' waxing example); waning: east
        let waxing = by_name(&bodies_at(new + 3.0 * 86_400_000.0, None), "Moon")
            .limb_deg
            .unwrap();
        let waning = by_name(&bodies_at(full + 3.0 * 86_400_000.0, None), "Moon")
            .limb_deg
            .unwrap();
        assert!(waxing > 180.0 && waning < 180.0, "{waxing} {waning}");
    }

    /// The Moon is 0.49 to 0.56 degrees across, the Sun 0.52 to 0.55, Jupiter 30 to 50 arcseconds, Venus 10 to 66.
    #[test]
    fn apparent_sizes_are_in_the_known_ranges() {
        for day in 0..120 {
            let v = bodies_at(ms_utc(2026, 1, 1, 0, 0) + day as f64 * 86_400_000.0, None);
            let (m, s, j, ve) = (
                by_name(&v, "Moon"),
                by_name(&v, "Sun"),
                by_name(&v, "Jupiter"),
                by_name(&v, "Venus"),
            );
            assert!((0.48..0.57).contains(&m.size_deg), "moon {}", m.size_deg);
            assert!((0.52..0.55).contains(&s.size_deg), "sun {}", s.size_deg);
            assert!(
                (29.0..51.0).contains(&(j.size_deg * 3600.0)),
                "jupiter {}",
                j.size_deg * 3600.0
            );
            assert!(
                (9.0..67.0).contains(&(ve.size_deg * 3600.0)),
                "venus {}",
                ve.size_deg * 3600.0
            );
        }
    }

    /// An observer's Moon is shifted by the parallax: up to about a degree, none overhead, nearly one degree at the horizon, always toward the horizon.
    #[test]
    fn the_topocentric_moon_is_shifted_toward_the_horizon() {
        let when = ms_utc(2026, 12, 21, 4, 0);
        let geo = by_name(&bodies_at(when, None), "Moon");
        let (lat, lon) = (40.0, -100.0);
        let topo = by_name(
            &bodies_at(
                when,
                Some(Place {
                    lat_deg: lat,
                    lon_deg: lon,
                }),
            ),
            "Moon",
        );
        let shift = sep((geo.ra_deg, geo.dec_deg), (topo.ra_deg, topo.dec_deg));
        assert!(shift < 1.1, "{shift}");
        // altitude of the geocentric and topocentric Moon: the topocentric one is lower
        let alt = |ra: f64, dec: f64| {
            let h = (lst_deg(when, lon) - ra).to_radians();
            (lat.to_radians().sin() * dec.to_radians().sin()
                + lat.to_radians().cos() * dec.to_radians().cos() * h.cos())
            .asin()
            .to_degrees()
        };
        let (a0, a1) = (alt(geo.ra_deg, geo.dec_deg), alt(topo.ra_deg, topo.dec_deg));
        let expected = 0.95 * a0.to_radians().cos(); // the horizontal parallax is about 0.95 degree (distance 385 000 km): p cos(altitude)
        assert!(
            a1 < a0 && ((a0 - a1) - expected).abs() < 0.08,
            "altitude {a0} -> {a1}, expected a drop of {expected}"
        );
    }

    /// The conjunction of Venus and Jupiter, 2023 March 1 (closest about 0.5 degree), and the greatest elongations: Venus up to 47.8 degrees from the
    /// Sun, Mercury up to 27.8 degrees, never more (published figures).
    #[test]
    fn conjunction_and_elongation_limits() {
        let at = ms_utc(2023, 3, 1, 22, 0);
        let v = bodies_at(at, None);
        let e = sep(
            (by_name(&v, "Venus").ra_deg, by_name(&v, "Venus").dec_deg),
            (
                by_name(&v, "Jupiter").ra_deg,
                by_name(&v, "Jupiter").dec_deg,
            ),
        );
        assert!((0.3..0.8).contains(&e), "{e}");
        for (name, lo, hi) in [("Venus", 44.0, 48.0), ("Mercury", 17.0, 28.0)] {
            let far = (0..700)
                .map(|d| {
                    let v = bodies_at(ms_utc(2025, 1, 1, 12, 0) + d as f64 * 86_400_000.0, None);
                    let (b, s) = (by_name(&v, name), by_name(&v, "Sun"));
                    sep((b.ra_deg, b.dec_deg), (s.ra_deg, s.dec_deg))
                })
                .fold(0.0f64, f64::max);
            assert!(
                (lo..hi).contains(&far),
                "{name} gets {far} degrees from the Sun at most"
            );
        }
    }

    /// Transits cross the Sun's disc (NASA, Espenak): Venus 2012-06-05 22:29 UTC, 554" from the centre; Mercury 2019-11-11 15:20, 76"; Mercury
    /// 2016-05-09 14:57, 319". Geocentric: 0.12 degree allowed (the table's error and the planet's parallax of at most 30").
    #[test]
    fn the_transits_put_the_planet_on_the_suns_disc() {
        for (name, when, arcsec) in [
            ("Venus", ms_utc(2012, 6, 5, 22, 29), 554.0),
            ("Mercury", ms_utc(2019, 11, 11, 15, 20), 76.0),
            ("Mercury", ms_utc(2016, 5, 9, 14, 57), 319.0),
        ] {
            let v = bodies_at(when, None);
            let (b, s) = (by_name(&v, name), by_name(&v, "Sun"));
            let e = sep((b.ra_deg, b.dec_deg), (s.ra_deg, s.dec_deg));
            assert!((e - arcsec / 3600.0).abs() < 0.12, "{name} {e}");
        }
    }

    /// Oppositions (the planet's ecliptic longitude 180 degrees from the Sun's), from the almanacs: Mars 2025-01-16, Saturn 2025-09-21, Neptune
    /// 2025-09-23, Uranus 2025-11-21, Jupiter 2026-01-10. 1.5 degrees allowed (the opposition date is of one day: 0.05 to 0.5 degree; Uranus and
    /// Neptune are the table's weakest).
    #[test]
    fn oppositions_of_the_outer_planets() {
        let lon = |b: &Body, jd: f64| {
            let (ra, dec) = of_date(b, jd);
            let eps = mean_obliquity_deg(jd).to_radians();
            let (r, d) = (ra.to_radians(), dec.to_radians());
            (r.sin() * eps.cos() + d.tan() * eps.sin())
                .atan2(r.cos())
                .to_degrees()
                .rem_euclid(360.0)
        };
        for (name, when) in [
            ("Mars", ms_utc(2025, 1, 16, 12, 0)),
            ("Saturn", ms_utc(2025, 9, 21, 12, 0)),
            ("Neptune", ms_utc(2025, 9, 23, 12, 0)),
            ("Uranus", ms_utc(2025, 11, 21, 12, 0)),
            ("Jupiter", ms_utc(2026, 1, 10, 12, 0)),
        ] {
            let v = bodies_at(when, None);
            let jd = jd_from_ms(when);
            let d = (lon(&by_name(&v, name), jd) - lon(&by_name(&v, "Sun"), jd)).rem_euclid(360.0);
            assert!((d - 180.0).abs() < 1.5, "{name}: {d}");
        }
    }

    /// Where the late-2026 sky has them (any almanac): Uranus in Taurus (RA about 3.8 to 4.3 h, declination +18 to +22), Neptune on the Pisces and
    /// Aries border (RA about 23.7 to 0.8 h).
    #[test]
    fn uranus_and_neptune_in_late_2026() {
        let v = bodies_at(ms_utc(2026, 12, 16, 0, 0), None);
        let u = by_name(&v, "Uranus");
        assert!(
            (3.8 * 15.0..4.3 * 15.0).contains(&u.ra_deg) && (18.0..22.0).contains(&u.dec_deg),
            "{} {}",
            u.ra_deg,
            u.dec_deg
        );
        let n = by_name(&v, "Neptune");
        assert!(
            (n.ra_deg > 23.7 * 15.0 || n.ra_deg < 0.8 * 15.0) && (-5.0..3.0).contains(&n.dec_deg),
            "{} {}",
            n.ra_deg,
            n.dec_deg
        );
    }

    /// The list: nine bodies, the Sun and the Moon first, the stable ids, JSON the component reads back, nothing not finite.
    #[test]
    fn the_list_and_its_json() {
        let v = bodies_at(
            ms_utc(2026, 12, 16, 0, 0),
            Some(Place {
                lat_deg: 40.0,
                lon_deg: -100.0,
            }),
        );
        let names: Vec<_> = v.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            names,
            ["Sun", "Moon", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune"]
        );
        assert_eq!(
            v.iter().map(|b| b.id).collect::<Vec<_>>(),
            (1..=9).collect::<Vec<_>>()
        );
        for b in &v {
            assert!(
                b.ra_deg.is_finite()
                    && (0.0..360.0).contains(&b.ra_deg)
                    && (-90.0..=90.0).contains(&b.dec_deg)
                    && b.size_deg > 0.0
                    && (0.0..=1.0).contains(&b.phase),
                "{b:?}"
            );
        }
        let back: Vec<Body> =
            serde_json::from_str(&bodies_json(ms_utc(2026, 12, 16, 0, 0), None)).unwrap();
        assert_eq!(back.len(), 9);
    }

    /// Time far from now still answers without a panic or a NaN (the planets are only as good as the table, which is 1800 to 2050).
    #[test]
    fn extreme_times_do_not_break() {
        for ms in [-2.0e13, -1.0e12, 0.0, 4.0e12, 1.0e13] {
            for b in bodies_at(
                ms,
                Some(Place {
                    lat_deg: -89.9,
                    lon_deg: 179.9,
                }),
            ) {
                assert!(
                    b.ra_deg.is_finite()
                        && b.dec_deg.is_finite()
                        && b.size_deg.is_finite()
                        && b.phase.is_finite(),
                    "{ms} {b:?}"
                );
            }
        }
    }
}
