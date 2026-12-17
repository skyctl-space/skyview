//! Satellites: the host hands in orbital elements (OMM as JSON, the `GP` JSON of CelesTrak and Space-Track) and the component
//! propagates them with SGP4 (`sgp4.rs`) to the component's time. It never fetches anything and stores nothing.
//!
//! One input format: a JSON array of objects with the keys `OBJECT_NAME`, `NORAD_CAT_ID`, `EPOCH` (ISO 8601 in UTC, no zone or `Z`),
//! `MEAN_MOTION` (revolutions per day), `ECCENTRICITY`, `INCLINATION`, `RA_OF_ASC_NODE`, `ARG_OF_PERICENTER`, `MEAN_ANOMALY` (degrees)
//! and `BSTAR`. Any other key is ignored. Every number must be finite and in its range; a structural fault refuses the whole input
//! (nothing is kept), an orbit this model cannot do (deep space) is skipped and counted.
use crate::ephemeris::{self, Place};
use crate::sgp4::{Elements, Refused, Sgp4, RADIUS_EARTH_KM};
use serde::Deserialize;
use std::f64::consts::PI;

/// At most this many satellites, and this many bytes of JSON (checked before parsing).
pub const MAX_SATELLITES: usize = 2_000;
pub const MAX_SATELLITES_JSON: usize = 2 << 20;
/// An element set further than this many days from the time shown is marked stale.
pub const STALE_DAYS: f64 = 14.0;
/// WGS-72 flattening, as the propagator's Earth.
const FLATTENING: f64 = 1.0 / 298.26;

#[derive(Clone, Debug)]
pub struct Satellite {
    pub norad_id: u32,
    pub name: String,
    pub epoch_jd: f64,
    pub prop: Sgp4,
}

/// What `parse_satellites` kept and what it left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SatReport {
    pub accepted: usize,
    /// period of 225 minutes or more (geostationary, GPS, Molniya...): needs the deep-space model, not included
    pub skipped_deep_space: usize,
}

#[derive(Deserialize)]
struct Raw {
    #[serde(rename = "OBJECT_NAME")]
    name: Option<String>,
    #[serde(rename = "NORAD_CAT_ID")]
    norad: Option<u64>,
    #[serde(rename = "EPOCH")]
    epoch: Option<String>,
    #[serde(rename = "MEAN_MOTION")]
    mean_motion: Option<f64>,
    #[serde(rename = "ECCENTRICITY")]
    ecc: Option<f64>,
    #[serde(rename = "INCLINATION")]
    inc: Option<f64>,
    #[serde(rename = "RA_OF_ASC_NODE")]
    node: Option<f64>,
    #[serde(rename = "ARG_OF_PERICENTER")]
    argp: Option<f64>,
    #[serde(rename = "MEAN_ANOMALY")]
    ma: Option<f64>,
    #[serde(rename = "BSTAR")]
    bstar: Option<f64>,
}

/// The Julian date (UT) of a calendar date and time; None when it is not a real one or the year is outside 1957 to 2200.
pub fn jd_from_civil(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: f64) -> Option<f64> {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let dim = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1957..=2200).contains(&y)
        || !(1..=12).contains(&mo)
        || d < 1
        || d > dim[(mo - 1) as usize]
        || !(0..24).contains(&h)
        || !(0..60).contains(&mi)
        || !s.is_finite()
        || !(0.0..61.0).contains(&s)
    {
        return None;
    }
    // days from civil (Hinnant's algorithm), the Unix epoch is day 0
    let (yy, m) = if mo <= 2 {
        (y - 1, mo + 9)
    } else {
        (y, mo - 3)
    };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * m + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(2_440_587.5 + days as f64 + (h * 3600 + mi * 60) as f64 / 86_400.0 + s / 86_400.0)
}

/// `2026-12-15T12:34:56.789012` (UTC; a trailing `Z` is allowed, any other zone is refused).
pub fn parse_epoch(s: &str) -> Option<f64> {
    let s = s.trim().strip_suffix('Z').unwrap_or(s.trim());
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-');
    let (y, mo, da) = (d.next()?, d.next()?, d.next()?);
    if d.next().is_some() || y.len() != 4 || mo.len() != 2 || da.len() != 2 {
        return None;
    }
    let mut t = time.split(':');
    let (h, mi, sec) = (t.next()?, t.next()?, t.next()?);
    if t.next().is_some() || h.len() != 2 || mi.len() != 2 || sec.len() < 2 || sec.len() > 20 {
        return None;
    }
    if !sec.chars().all(|c| c.is_ascii_digit() || c == '.') || sec.matches('.').count() > 1 {
        return None;
    }
    let n = |x: &str| x.parse::<i64>().ok();
    jd_from_civil(
        n(y)?,
        n(mo)?,
        n(da)?,
        n(h)?,
        n(mi)?,
        sec.parse::<f64>().ok()?,
    )
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Check and read the host's elements. An error names the object; nothing is kept on an error.
pub fn parse_satellites(json: &str) -> Result<(Vec<Satellite>, SatReport), String> {
    crate::limits::check_len("satellites", json, MAX_SATELLITES_JSON)?;
    // a bound on the number of objects BEFORE they are built: a short text of empty objects must not cost memory
    if json.bytes().filter(|&b| b == b'{').count() > 2 * MAX_SATELLITES {
        return Err(format!("satellites: at most {MAX_SATELLITES}"));
    }
    let raw: Vec<Raw> = serde_json::from_str(json).map_err(|e| {
        if json.trim_start().starts_with('[') {
            format!("satellites: {e}")
        } else {
            "satellites: an array is expected".to_string()
        }
    })?;
    if raw.len() > MAX_SATELLITES {
        return Err(format!("satellites: at most {MAX_SATELLITES}"));
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut report = SatReport::default();
    let mut seen = std::collections::HashSet::new();
    for (i, r) in raw.into_iter().enumerate() {
        let bad = |why: &str| Err(format!("satellite {i}: {why}"));
        let (
            Some(norad),
            Some(ep),
            Some(mm),
            Some(ecc),
            Some(inc),
            Some(node),
            Some(argp),
            Some(ma),
            Some(bstar),
        ) = (
            r.norad,
            r.epoch.as_deref(),
            r.mean_motion,
            r.ecc,
            r.inc,
            r.node,
            r.argp,
            r.ma,
            r.bstar,
        )
        else {
            return bad("NORAD_CAT_ID, EPOCH, MEAN_MOTION, ECCENTRICITY, INCLINATION, RA_OF_ASC_NODE, ARG_OF_PERICENTER, MEAN_ANOMALY and BSTAR are required numbers");
        };
        if norad == 0 || norad > 999_999_999 {
            return bad("NORAD_CAT_ID must be 1 to 999999999");
        }
        if !seen.insert(norad) {
            return bad("duplicate NORAD_CAT_ID");
        }
        let Some(epoch_jd) = parse_epoch(ep) else {
            return bad("EPOCH must be like 2026-12-15T12:34:56.789 (UTC)");
        };
        let nums = [mm, ecc, inc, node, argp, ma, bstar];
        if nums.iter().any(|v| !v.is_finite())
            || !(0.0..=30.0).contains(&mm)
            || mm == 0.0
            || !(0.0..1.0).contains(&ecc)
            || !(0.0..=180.0).contains(&inc)
            || ![node, argp, ma]
                .iter()
                .all(|a| (-360.0..=720.0).contains(a))
            || bstar.abs() > 1.0
        {
            return bad("a number is outside its range (MEAN_MOTION 0 to 30 rev/day, ECCENTRICITY 0 to under 1, INCLINATION 0 to 180, angles -360 to 720, |BSTAR| at most 1)");
        }
        let name = clean(r.name.as_deref().unwrap_or(""));
        if name.chars().count() > 80 {
            return bad("OBJECT_NAME is at most 80 characters");
        }
        let el = Elements {
            epoch_jd,
            bstar,
            inclo: inc.to_radians(),
            nodeo: node.to_radians(),
            ecco: ecc,
            argpo: argp.to_radians(),
            mo: ma.to_radians(),
            no_kozai: mm * 2.0 * PI / 1440.0,
        };
        match Sgp4::new(&el) {
            Ok(prop) => {
                out.push(Satellite {
                    norad_id: norad as u32,
                    name,
                    epoch_jd,
                    prop,
                });
                report.accepted += 1;
            }
            Err(Refused::DeepSpace) => report.skipped_deep_space += 1,
            Err(Refused::Invalid) => return bad("these numbers do not describe an orbit"),
        }
    }
    Ok((out, report))
}

/// The Sun for one instant: the unit vector in the frame of the date (TEME's axes, to the precision needed here).
#[derive(Clone, Copy, Debug)]
pub struct SunDir {
    pub unit: [f64; 3],
}
impl SunDir {
    pub fn at(jd_ut: f64) -> SunDir {
        let jde = jd_ut + ephemeris::delta_t_seconds(jd_ut) / 86_400.0;
        let v = ephemeris::sun_vector(jde);
        let (ra, dec) = ephemeris::ra_dec_deg(v);
        let (ra, dec) = crate::userobjects::precess(ra.to_radians(), dec.to_radians(), jd_ut, true);
        SunDir {
            unit: [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()],
        }
    }
}

/// Where a satellite is, seen from the observer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// J2000 right ascension and declination of the direction from the observer, degrees
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub alt_deg: f64,
    /// from north through east
    pub az_deg: f64,
    pub range_km: f64,
    /// out of the Earth's shadow (a cylinder of the Earth's radius)
    pub sunlit: bool,
    /// above the horizon, in sunlight, with the Sun more than 6 degrees below the horizon at the observer: a pass a person can see
    pub visible_pass: bool,
}

/// Where a satellite is at `jd_ut` for an observer; None when SGP4 gives no position (the orbit has decayed).
pub fn look(sat: &Satellite, jd_ut: f64, place: Place, sun: SunDir) -> Option<Look> {
    let tsince = (jd_ut - sat.epoch_jd) * 1440.0;
    let (r, _v) = sat.prop.propagate(tsince).ok()?;
    let theta = ephemeris::gmst_deg(jd_ut).to_radians();
    let (phi, lam) = (place.lat_deg.to_radians(), place.lon_deg.to_radians());
    let th_l = theta + lam;
    // the observer in the frame of the date (height zero)
    let (sp, cp) = phi.sin_cos();
    let c = 1.0 / (1.0 + FLATTENING * (FLATTENING - 2.0) * sp * sp).sqrt();
    let s = (1.0 - FLATTENING) * (1.0 - FLATTENING) * c;
    let (stl, ctl) = th_l.sin_cos();
    let obs = [
        RADIUS_EARTH_KM * c * cp * ctl,
        RADIUS_EARTH_KM * c * cp * stl,
        RADIUS_EARTH_KM * s * sp,
    ];
    let rho = [r[0] - obs[0], r[1] - obs[1], r[2] - obs[2]];
    let range = (rho[0] * rho[0] + rho[1] * rho[1] + rho[2] * rho[2]).sqrt();
    if range.is_nan() || range <= 0.0 {
        return None;
    }
    let top_s = sp * ctl * rho[0] + sp * stl * rho[1] - cp * rho[2];
    let top_e = -stl * rho[0] + ctl * rho[1];
    let top_z = cp * ctl * rho[0] + cp * stl * rho[1] + sp * rho[2];
    let alt = (top_z / range).clamp(-1.0, 1.0).asin();
    let az = top_e.atan2(-top_s).rem_euclid(2.0 * PI);
    let ra_date = rho[1].atan2(rho[0]).rem_euclid(2.0 * PI);
    let dec_date = (rho[2] / range).clamp(-1.0, 1.0).asin();
    let (ra, dec) = crate::userobjects::precess(ra_date, dec_date, jd_ut, false);
    // the shadow: behind the Earth as seen from the Sun, and inside the cylinder
    let along = r[0] * sun.unit[0] + r[1] * sun.unit[1] + r[2] * sun.unit[2];
    let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
    let sunlit = !(along < 0.0 && r2 - along * along < RADIUS_EARTH_KM * RADIUS_EARTH_KM);
    let zen = [cp * ctl, cp * stl, sp];
    let sun_alt = (zen[0] * sun.unit[0] + zen[1] * sun.unit[1] + zen[2] * sun.unit[2])
        .clamp(-1.0, 1.0)
        .asin()
        .to_degrees();
    let alt_deg = alt.to_degrees();
    Some(Look {
        ra_deg: ra.to_degrees(),
        dec_deg: dec.to_degrees(),
        alt_deg,
        az_deg: az.to_degrees(),
        range_km: range,
        sunlit,
        visible_pass: alt_deg > 0.0 && sunlit && sun_alt < -6.0,
    })
}

/// The stations and the telescope the component names on the chart: the ISS, the Chinese Space Station (Tianhe core module) and the
/// Hubble Space Telescope, by NORAD number or by the usual names of the element sets.
pub fn is_named_station(norad: u32, name: &str) -> bool {
    if matches!(norad, 25544 | 48274 | 20580) {
        return true;
    }
    let n = name.to_ascii_uppercase();
    n.starts_with("ISS")
        || n.contains("ZARYA")
        || n.starts_with("CSS")
        || n.contains("TIANHE")
        || n.starts_with("HST")
        || n.contains("HUBBLE")
}
