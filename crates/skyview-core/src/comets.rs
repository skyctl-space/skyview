//! Comets: the host hands in heliocentric orbital elements (the kind the Minor Planet Center and JPL publish) as JSON and the
//! component computes a two-body position for the component's time. It never fetches anything and stores nothing.
//!
//! One input format: a JSON array of objects with `designation` (text, the id), optional `name`, `epoch_jd` (the epoch of the
//! elements, Julian date), `perihelion_jd` (the time of perihelion passage T, Julian date TT), `q_au`, `e`, `incl_deg`, `node_deg`
//! (ascending node), `peri_deg` (argument of perihelion), `h_mag`, and optional `k` (default 10). Angles are referred to the ecliptic
//! and equinox of J2000, as the MPC publishes them. The magnitude estimate is `m = H + 5 log10(Delta) + K log10(r)`.
//!
//! Orbits: an ellipse (e below 1, solved with Kepler's equation) and a parabola (e within 1e-8 of 1, Barker's equation, exact) are
//! computed. A hyperbola (e above 1 + 1e-8) is refused with the reason `hyperbolic`: its two-body motion needs the hyperbolic form of
//! Kepler's equation, which is not included, and the comet is skipped and counted, not drawn. Not applied: planetary perturbations
//! (a position from old elements drifts: that is what the 14 day stale mark is for), light time, the observer's parallax.
use crate::ephemeris::{self, Vec3};
use serde::Deserialize;

pub const MAX_COMETS: usize = 2_000;
pub const MAX_COMETS_JSON: usize = 1 << 20;
/// Gaussian gravitational constant, radians per day (the Sun's, with the AU and the day).
const GAUSS_K: f64 = 0.017_202_098_95;
/// An orbit this close to e = 1 is treated as a parabola.
const PARABOLIC_TOL: f64 = 1.0e-8;

#[derive(Clone, Debug, PartialEq)]
pub struct CometElements {
    pub designation: String,
    pub name: String,
    pub epoch_jd: f64,
    pub perihelion_jd: f64,
    pub q_au: f64,
    pub e: f64,
    pub incl_deg: f64,
    pub node_deg: f64,
    pub peri_deg: f64,
    pub h_mag: f64,
    pub k: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CometReport {
    pub accepted: usize,
    /// e above 1: not computed (see the module notes)
    pub skipped_hyperbolic: usize,
}

#[derive(Deserialize)]
struct Raw {
    designation: Option<String>,
    name: Option<String>,
    epoch_jd: Option<f64>,
    perihelion_jd: Option<f64>,
    q_au: Option<f64>,
    e: Option<f64>,
    incl_deg: Option<f64>,
    node_deg: Option<f64>,
    peri_deg: Option<f64>,
    h_mag: Option<f64>,
    k: Option<f64>,
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Check and read the host's comets. An error names the comet; nothing is kept on an error.
pub fn parse_comets(json: &str) -> Result<(Vec<CometElements>, CometReport), String> {
    crate::limits::check_len("comets", json, MAX_COMETS_JSON)?;
    if json.bytes().filter(|&b| b == b'{').count() > 2 * MAX_COMETS {
        return Err(format!("comets: at most {MAX_COMETS}"));
    }
    let raw: Vec<Raw> = serde_json::from_str(json).map_err(|e| {
        if json.trim_start().starts_with('[') {
            format!("comets: {e}")
        } else {
            "comets: an array is expected".to_string()
        }
    })?;
    if raw.len() > MAX_COMETS {
        return Err(format!("comets: at most {MAX_COMETS}"));
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut report = CometReport::default();
    let mut seen = std::collections::HashSet::new();
    for (i, r) in raw.into_iter().enumerate() {
        let bad = |why: &str| Err(format!("comet {i}: {why}"));
        let (
            Some(des),
            Some(epoch_jd),
            Some(perihelion_jd),
            Some(q),
            Some(e),
            Some(inc),
            Some(node),
            Some(peri),
            Some(h),
        ) = (
            r.designation.as_deref(),
            r.epoch_jd,
            r.perihelion_jd,
            r.q_au,
            r.e,
            r.incl_deg,
            r.node_deg,
            r.peri_deg,
            r.h_mag,
        )
        else {
            return bad("designation, epoch_jd, perihelion_jd, q_au, e, incl_deg, node_deg, peri_deg and h_mag are required");
        };
        let k = r.k.unwrap_or(10.0);
        let des = clean(des);
        if des.is_empty() || des.chars().count() > 40 {
            return bad("designation is 1 to 40 characters");
        }
        if !seen.insert(des.clone()) {
            return bad("duplicate designation");
        }
        let name = clean(r.name.as_deref().unwrap_or(""));
        if name.chars().count() > 120 {
            return bad("name is at most 120 characters");
        }
        let jd_ok = |v: f64| v.is_finite() && (2_000_000.0..=3_000_000.0).contains(&v);
        let ang_ok = |v: f64| v.is_finite() && (-360.0..=720.0).contains(&v);
        if !jd_ok(epoch_jd) || !jd_ok(perihelion_jd) {
            return bad("epoch_jd and perihelion_jd are Julian dates between 2000000 and 3000000");
        }
        if !q.is_finite()
            || !(1.0e-4..=1000.0).contains(&q)
            || !e.is_finite()
            || !(0.0..=10.0).contains(&e)
        {
            return bad("q_au must be 0.0001 to 1000 and e 0 to 10");
        }
        if !(inc.is_finite() && (0.0..=180.0).contains(&inc)) || !ang_ok(node) || !ang_ok(peri) {
            return bad("incl_deg must be 0 to 180, node_deg and peri_deg -360 to 720");
        }
        if !h.is_finite()
            || !(-10.0..=40.0).contains(&h)
            || !k.is_finite()
            || !(0.0..=50.0).contains(&k)
        {
            return bad("h_mag must be -10 to 40 and k 0 to 50");
        }
        if e > 1.0 + PARABOLIC_TOL {
            report.skipped_hyperbolic += 1;
            continue;
        }
        out.push(CometElements {
            designation: des,
            name,
            epoch_jd,
            perihelion_jd,
            q_au: q,
            e,
            incl_deg: inc,
            node_deg: node,
            peri_deg: peri,
            h_mag: h,
            k,
        });
        report.accepted += 1;
    }
    Ok((out, report))
}

/// Solve Kepler's equation `E - e sin E = M` for 0 <= e < 1 and M in [-pi, pi]: Newton's method held inside a bracket, so that it
/// cannot leave the root however close to 1 the eccentricity is.
pub fn solve_kepler(m: f64, e: f64) -> f64 {
    let (mut lo, mut hi) = (-std::f64::consts::PI, std::f64::consts::PI);
    let mut ea = if e < 0.8 {
        m
    } else {
        std::f64::consts::PI.copysign(m)
    };
    for _ in 0..100 {
        let f = ea - e * ea.sin() - m;
        if f > 0.0 {
            hi = ea;
        } else {
            lo = ea;
        }
        let df = 1.0 - e * ea.cos();
        let mut next = ea - f / df;
        if !(next > lo && next < hi) {
            next = 0.5 * (lo + hi);
        }
        if (next - ea).abs() < 1.0e-14 {
            return next;
        }
        ea = next;
    }
    ea
}

/// Barker's equation: the tangent of half the true anomaly `s` for a parabola, from `W = 3 k dt / (sqrt(2) q^1.5)`; `s^3 + 3 s = W`.
fn solve_barker(w: f64) -> f64 {
    let a = w.abs();
    let y = (a / 2.0 + (a * a / 4.0 + 1.0).sqrt()).cbrt();
    (y - 1.0 / y).copysign(w)
}

/// What a comet is at one time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CometState {
    /// geocentric J2000 right ascension and declination, degrees
    pub ra_deg: f64,
    pub dec_deg: f64,
    /// distance from the Sun and from the Earth, AU
    pub r_au: f64,
    pub delta_au: f64,
    /// estimated total magnitude `H + 5 log10(Delta) + K log10(r)`
    pub mag: f64,
    /// a sky point a little beyond the comet along the line from the Sun through it (the tail points to it), degrees; None when the
    /// comet is at the Sun's place in the sky
    pub tail_ra_deg: Option<f64>,
    pub tail_dec_deg: Option<f64>,
}

/// The total magnitude estimate `H + 5 log10(Delta) + K log10(r)` (r from the Sun, Delta from the Earth, both in AU).
pub fn total_magnitude(h: f64, k: f64, r_au: f64, delta_au: f64) -> f64 {
    h + 5.0 * delta_au.log10() + k * r_au.log10()
}

impl CometElements {
    /// The heliocentric position, equatorial J2000 axes, AU, at the Julian date `jde` (dynamical time).
    pub fn heliocentric(&self, jde: f64) -> Option<Vec3> {
        let dt = jde - self.perihelion_jd;
        let (x, y) = if self.e < 1.0 - PARABOLIC_TOL {
            let a = self.q_au / (1.0 - self.e);
            let n = GAUSS_K / a.powf(1.5);
            // the mean anomaly in -pi..pi; a small one is kept as it is (adding pi to it would throw its digits away)
            let x = n * dt;
            let m = if x.abs() <= std::f64::consts::PI {
                x
            } else {
                x - 2.0 * std::f64::consts::PI * (x / (2.0 * std::f64::consts::PI)).round()
            };
            let ea = solve_kepler(m, self.e);
            (
                a * (ea.cos() - self.e),
                a * (1.0 - self.e * self.e).sqrt() * ea.sin(),
            )
        } else if self.e <= 1.0 + PARABOLIC_TOL {
            let s =
                solve_barker(3.0 * GAUSS_K * dt / (std::f64::consts::SQRT_2 * self.q_au.powf(1.5)));
            (self.q_au * (1.0 - s * s), 2.0 * self.q_au * s)
        } else {
            return None;
        };
        let (so, co) = self.node_deg.to_radians().sin_cos();
        let (sw, cw) = self.peri_deg.to_radians().sin_cos();
        let (si, ci) = self.incl_deg.to_radians().sin_cos();
        let v = [
            (co * cw - so * sw * ci) * x + (-co * sw - so * cw * ci) * y,
            (so * cw + co * sw * ci) * x + (-so * sw + co * cw * ci) * y,
            sw * si * x + cw * si * y,
        ];
        if v.iter().all(|c| c.is_finite()) {
            Some(ephemeris::ecl_to_eq(v))
        } else {
            None
        }
    }

    /// The comet as seen from the Earth at the UT Julian date `jd_ut`.
    pub fn state(&self, jd_ut: f64) -> Option<CometState> {
        let jde = jd_ut + ephemeris::delta_t_seconds(jd_ut) / 86_400.0;
        let h = self.heliocentric(jde)?;
        let sun = ephemeris::sun_vector(jde); // geocentric Sun = minus the Earth's heliocentric position
        let g = [h[0] + sun[0], h[1] + sun[1], h[2] + sun[2]];
        let (r, delta, sun_d) = (ephemeris::norm(h), ephemeris::norm(g), ephemeris::norm(sun));
        if !(r > 0.0 && delta > 0.0 && sun_d > 0.0) {
            return None;
        }
        let (ra, dec) = ephemeris::ra_dec_deg(g);
        let mag = total_magnitude(self.h_mag, self.k, r, delta);
        // the direction on the sky away from the Sun: along the great circle from the Sun through the comet
        let d = [g[0] / delta, g[1] / delta, g[2] / delta];
        let s = [sun[0] / sun_d, sun[1] / sun_d, sun[2] / sun_d];
        let dots = d[0] * s[0] + d[1] * s[1] + d[2] * s[2];
        // the direction at the comet, along the sky, pointing away from the Sun: minus the Sun's direction without its part along the comet's
        let t = [dots * d[0] - s[0], dots * d[1] - s[1], dots * d[2] - s[2]];
        let tn = ephemeris::norm(t);
        let (tail_ra, tail_dec) = if tn > 1.0e-9 {
            let ang: f64 = 1.0f64.to_radians();
            let p = [
                d[0] * ang.cos() + t[0] / tn * ang.sin(),
                d[1] * ang.cos() + t[1] / tn * ang.sin(),
                d[2] * ang.cos() + t[2] / tn * ang.sin(),
            ];
            let (a, b) = ephemeris::ra_dec_deg(p);
            (Some(a), Some(b))
        } else {
            (None, None)
        };
        if !(mag.is_finite() && ra.is_finite() && dec.is_finite()) {
            return None;
        }
        Some(CometState {
            ra_deg: ra,
            dec_deg: dec,
            r_au: r,
            delta_au: delta,
            mag,
            tail_ra_deg: tail_ra,
            tail_dec_deg: tail_dec,
        })
    }
}
