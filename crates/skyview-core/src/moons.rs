//! The major natural satellites of Mars, Jupiter, Saturn, Uranus and Neptune (the `planet_moons` layer): where each moon stands around its
//! planet for a time, as seen from the Earth. Pure: no clock, nothing read.
//!
//! Where the numbers come from. The coefficients in `moons_data.rs` are NOT copied from a book or from any program: they are fitted
//! (tools/moons/fit.py, least squares) to the satellite ephemerides of NASA/JPL, which Horizons serves (public domain: JUP365, SAT441,
//! MAR099, URA111, NEP097; R. A. Jacobson, M. Brozovic and others, see docs/ephemeris.md). Each moon is a Kepler ellipse round the pole of
//! its own mean orbit plane with a mean longitude that has a quadratic and a cubic term (the slow drift of the resonances and of the
//! tides), an apsis and a node that turn at constant rates, and a few periodic terms in kilometres (radial, along the orbit, normal to
//! it) built from the system's own mean longitudes, the moon's apsis and node and the planet's longitude round the Sun. The fit is
//! valid for the years 2000 to 2050 (the window of the training data); outside them the error grows, slowly for most moons and fast for
//! Mimas and Phobos (see docs/ephemeris.md and the tests).
//!
//! What is computed: the geometric position of the moon relative to the planet at the light time of the planet, in the J2000
//! equatorial frame, as the angular offset (east and north, the gnomonic coordinates at the planet's direction) the planet's displayed
//! place is shifted by, the depth along the line of sight (behind the globe or in front of it), and whether the planet's shadow (a
//! cylinder of the equatorial radius) covers the moon. Not computed: the shadow of a moon on the globe, Saturn's rings in front of or
//! behind a moon, the moons' mutual events, the planet's displacement during the light time of the moon.
use crate::ephemeris::{self, AU_KM, J2000};

/// A periodic term: `sin` and `cos` amplitudes (km) of `f * t + p`, for the radial, along-track and normal corrections.
pub struct Term {
    pub f: f64,
    pub p: f64,
    pub rs: f32,
    pub rc: f32,
    pub as_: f32,
    pub ac: f32,
    pub ns: f32,
    pub nc: f32,
}

/// One moon's theory (angles in radians, rates per day, `t` in days since J2000.0 TDB).
pub struct MoonTheory {
    pub pole_ra: f64,
    pub pole_dec: f64,
    pub a: f64,
    pub n: f64,
    pub l0: f64,
    pub c2: f64,
    pub c3: f64,
    pub e: f64,
    pub w0: f64,
    pub wd: f64,
    pub inc: f64,
    pub om0: f64,
    pub omd: f64,
    pub terms: &'static [Term],
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / n, v[1] / n, v[2] / n]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl MoonTheory {
    /// The moon's position relative to its planet's centre in km, J2000 equatorial axes, at `t` days since J2000.0 (TDB).
    pub fn offset_km(&self, t: f64) -> [f64; 3] {
        let l = self.l0 + t * (self.n + t * (self.c2 + t * self.c3));
        let w = self.w0 + self.wd * t;
        let om = self.om0 + self.omd * t;
        let m = (l - w).rem_euclid(std::f64::consts::TAU);
        let mut ea = m + self.e * m.sin();
        for _ in 0..8 {
            let d = (ea - self.e * ea.sin() - m) / (1.0 - self.e * ea.cos());
            ea -= d;
            if d.abs() < 1e-14 {
                break;
            }
        }
        let (xp, yp) = (
            self.a * (ea.cos() - self.e),
            self.a * (1.0 - self.e * self.e).sqrt() * ea.sin(),
        );
        let (co, so) = (om.cos(), om.sin());
        let (sw, cw) = (w - om).sin_cos();
        let (si, ci) = self.inc.sin_cos();
        let x = xp * (co * cw - so * sw * ci) - yp * (co * sw + so * cw * ci);
        let y = xp * (so * cw + co * sw * ci) - yp * (so * sw - co * cw * ci);
        let z = xp * sw * si + yp * cw * si;
        let (sd, cd) = self.pole_dec.sin_cos();
        let pole = [cd * self.pole_ra.cos(), cd * self.pole_ra.sin(), sd];
        let x0 = unit(cross([0.0, 0.0, 1.0], pole));
        let y0 = cross(pole, x0);
        let mut r = [0.0; 3];
        for k in 0..3 {
            r[k] = x * x0[k] + y * y0[k] + z * pole[k];
        }
        if !self.terms.is_empty() {
            let (mut dr, mut da, mut dn) = (0.0, 0.0, 0.0);
            for q in self.terms {
                let (s, c) = (q.f * t + q.p).sin_cos();
                dr += s * q.rs as f64 + c * q.rc as f64;
                da += s * q.as_ as f64 + c * q.ac as f64;
                dn += s * q.ns as f64 + c * q.nc as f64;
            }
            let rh = unit(r);
            let ah = unit(cross(pole, rh));
            for k in 0..3 {
                r[k] += dr * rh[k] + da * ah[k] + dn * pole[k];
            }
        }
        r
    }
}

/// A moon in the catalogue: its stable key (the id in `moon:<key>` and in the host's name table), its English name, the planet (an index
/// into the ephemeris' planets: 2 Mars, 3 Jupiter, 4 Saturn, 5 Uranus, 6 Neptune), the mean opposition V magnitude (only to choose the dot's
/// size) and the theory.
pub struct MoonDef {
    pub key: &'static str,
    pub name: &'static str,
    pub planet: usize,
    pub mag: f32,
    pub theory: &'static MoonTheory,
}

use crate::moons_data as d;
/// Every moon, grouped by planet, from the inner one out.
pub const MOONS: [MoonDef; 19] = [
    MoonDef {
        key: "phobos",
        name: "Phobos",
        planet: 2,
        mag: 11.4,
        theory: &d::PHOBOS,
    },
    MoonDef {
        key: "deimos",
        name: "Deimos",
        planet: 2,
        mag: 12.5,
        theory: &d::DEIMOS,
    },
    MoonDef {
        key: "io",
        name: "Io",
        planet: 3,
        mag: 5.0,
        theory: &d::IO,
    },
    MoonDef {
        key: "europa",
        name: "Europa",
        planet: 3,
        mag: 5.3,
        theory: &d::EUROPA,
    },
    MoonDef {
        key: "ganymede",
        name: "Ganymede",
        planet: 3,
        mag: 4.6,
        theory: &d::GANYMEDE,
    },
    MoonDef {
        key: "callisto",
        name: "Callisto",
        planet: 3,
        mag: 5.7,
        theory: &d::CALLISTO,
    },
    MoonDef {
        key: "mimas",
        name: "Mimas",
        planet: 4,
        mag: 12.9,
        theory: &d::MIMAS,
    },
    MoonDef {
        key: "enceladus",
        name: "Enceladus",
        planet: 4,
        mag: 11.7,
        theory: &d::ENCELADUS,
    },
    MoonDef {
        key: "tethys",
        name: "Tethys",
        planet: 4,
        mag: 10.2,
        theory: &d::TETHYS,
    },
    MoonDef {
        key: "dione",
        name: "Dione",
        planet: 4,
        mag: 10.4,
        theory: &d::DIONE,
    },
    MoonDef {
        key: "rhea",
        name: "Rhea",
        planet: 4,
        mag: 9.7,
        theory: &d::RHEA,
    },
    MoonDef {
        key: "titan",
        name: "Titan",
        planet: 4,
        mag: 8.4,
        theory: &d::TITAN,
    },
    MoonDef {
        key: "iapetus",
        name: "Iapetus",
        planet: 4,
        mag: 11.0,
        theory: &d::IAPETUS,
    },
    MoonDef {
        key: "miranda",
        name: "Miranda",
        planet: 5,
        mag: 15.8,
        theory: &d::MIRANDA,
    },
    MoonDef {
        key: "ariel",
        name: "Ariel",
        planet: 5,
        mag: 14.2,
        theory: &d::ARIEL,
    },
    MoonDef {
        key: "umbriel",
        name: "Umbriel",
        planet: 5,
        mag: 14.8,
        theory: &d::UMBRIEL,
    },
    MoonDef {
        key: "titania",
        name: "Titania",
        planet: 5,
        mag: 13.9,
        theory: &d::TITANIA,
    },
    MoonDef {
        key: "oberon",
        name: "Oberon",
        planet: 5,
        mag: 14.1,
        theory: &d::OBERON,
    },
    MoonDef {
        key: "triton",
        name: "Triton",
        planet: 6,
        mag: 13.5,
        theory: &d::TRITON,
    },
];

/// The picture cell (`BODY_IMAGES`) of an ephemeris planet index, and back.
pub fn planet_picture(planet: usize) -> usize {
    planet + 1
}

/// Where one moon is at a time, relative to its planet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoonState {
    /// index into [`MOONS`]
    pub def: usize,
    /// standard (gnomonic) offset from the planet, radians: east and north
    pub xi: f64,
    pub eta: f64,
    /// km behind the planet's centre along the line of sight (negative: nearer to us than the centre)
    pub behind_km: f64,
    /// in the planet's shadow
    pub eclipsed: bool,
    /// the distance from us to the planet, AU
    pub delta_au: f64,
}

/// Every moon at the Julian ephemeris day `jde`, for the planets given by the `planets` mask (indices 2..=6 of the ephemeris).
pub fn moons_at(jde: f64, want: impl Fn(usize) -> bool) -> Vec<MoonState> {
    let mut out = Vec::with_capacity(MOONS.len());
    let mut geom: [Option<ephemeris::PlanetGeom>; 7] = Default::default();
    for (i, m) in MOONS.iter().enumerate() {
        if !want(m.planet) {
            continue;
        }
        let g = geom[m.planet].get_or_insert_with(|| ephemeris::planet_geom(m.planet, jde));
        let t = jde - g.tau_days - J2000;
        let off = m.theory.offset_km(t);
        let gk = [g.geo[0] * AU_KM, g.geo[1] * AU_KM, g.geo[2] * AU_KM];
        let dist = dot(gk, gk).sqrt();
        let los = [gk[0] / dist, gk[1] / dist, gk[2] / dist]; // from us to the planet
        let east = unit(cross([0.0, 0.0, 1.0], los));
        let north = cross(los, east);
        let mv = [gk[0] + off[0], gk[1] + off[1], gk[2] + off[2]];
        let depth = dot(mv, los); // along the line of sight, the planet's centre is at `dist`
        let (xi, eta) = (dot(mv, east) / depth, dot(mv, north) / depth);
        // the planet's shadow: a cylinder of its equatorial radius, away from the Sun
        let along = dot(off, g.to_sun);
        let perp2 = dot(off, off) - along * along;
        let eclipsed = along < 0.0 && perp2 < g.radius_km * g.radius_km;
        out.push(MoonState {
            def: i,
            xi,
            eta,
            behind_km: dot(off, los),
            eclipsed,
            delta_au: dist / AU_KM,
        });
    }
    out
}

/// `moons_at` for a time in milliseconds since 1970 (UTC), the unit of the component's clock.
pub fn moons_at_ms(ms: f64) -> Vec<MoonState> {
    let jd = ephemeris::jd_from_ms(ms);
    moons_at(jd + ephemeris::delta_t_seconds(jd) / 86_400.0, |_| true)
}
