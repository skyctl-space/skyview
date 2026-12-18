//! The two moving layers, `satellites` and `comets`: what the host fed (`Scene::set_satellites`, `set_comets`), where each object is
//! at the component's time (`update_moving`), and the ids, info and search that go with them. The component never fetches the elements.
use crate::comets::{CometElements, CometState};
use crate::ephemeris::{self, Place};
use crate::satellites::STALE_DAYS;
use crate::satellites::{self, Look, Satellite, SunDir};
use crate::Scene;
use serde_json::{json, Value};

/// Numeric ids in the draw list, the selection and hit tests (above the user objects, which stop at `USER_ID_BASE` + 20,000).
pub const SAT_ID_BASE: u32 = 5_000_000;
pub const COMET_ID_BASE: u32 = 5_100_000;
/// The planets' moons (the `planet_moons` layer): this plus the index in [`crate::moons::MOONS`].
pub const MOON_ID_BASE: u32 = 5_200_000;
/// Comets fainter than this (estimated) are labelled only when selected.
pub const COMET_LABEL_MAG: f64 = 12.0;

#[derive(Clone, Debug)]
pub struct SatEntry {
    pub sat: Satellite,
    pub look: Option<Look>,
}
#[derive(Clone, Debug)]
pub struct CometEntry {
    pub el: CometElements,
    pub state: Option<CometState>,
}

/// The fed elements, the clock they follow and what they are now.
#[derive(Clone, Debug, Default)]
pub struct Moving {
    pub sats: Vec<SatEntry>,
    pub comets: Vec<CometEntry>,
    /// the component's time (milliseconds since 1970) and place; without both, no satellite is placed, without the time no comet
    pub time_ms: Option<f64>,
    pub place: Option<Place>,
    /// draw the satellites below the horizon too
    pub show_all_sats: bool,
    /// where the planets' moons are at the time (empty while the layer is off or there is no time)
    pub moons: Vec<crate::moons::MoonState>,
    /// the host's names for the moons by key (`io`, `titan`...); a moon without one is shown by its English name
    pub moon_names: std::collections::HashMap<String, String>,
}

fn iso(jd: f64) -> String {
    let ms = ephemeris::ms_from_jd(jd).round();
    // civil date from days since 1970 (Hinnant)
    let days = (ms / 86_400_000.0).floor();
    let secs = ((ms - days * 86_400_000.0) / 1000.0).floor() as i64;
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

/// A name the host gave a moon: control characters become spaces, at most 40 characters.
pub fn clean_moon_name(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(40)
        .collect()
}

impl Scene {
    /// Replace the satellites (checked by `satellites::parse_satellites`).
    pub fn set_satellites(&mut self, v: Vec<Satellite>) {
        self.moving.sats = v
            .into_iter()
            .map(|sat| SatEntry { sat, look: None })
            .collect();
    }
    pub fn set_comets(&mut self, v: Vec<CometElements>) {
        self.moving.comets = v
            .into_iter()
            .map(|el| CometEntry { el, state: None })
            .collect();
    }
    /// Where every satellite and comet is now, for the component's clock. `want_*` says which layer is on: a layer that is off costs
    /// nothing and leaves nothing behind. Without a time nothing is placed; satellites also need a place (they are close: the
    /// direction depends on where you stand).
    pub fn update_moving(&mut self, want_sats: bool, want_comets: bool) {
        let m = &mut self.moving;
        let jd = m.time_ms.map(ephemeris::jd_from_ms);
        match (want_sats, jd, m.place) {
            (true, Some(jd), Some(place)) if !m.sats.is_empty() => {
                let sun = SunDir::at(jd);
                for e in &mut m.sats {
                    e.look = satellites::look(&e.sat, jd, place, sun);
                }
            }
            _ => m.sats.iter_mut().for_each(|e| e.look = None),
        }
        match jd {
            Some(jd) if want_comets => {
                for e in &mut m.comets {
                    e.state = e.el.state(jd);
                }
            }
            _ => m.comets.iter_mut().for_each(|e| e.state = None),
        }
    }

    /// Where the planets' moons are for the component's time. Off or without a time: none, and nothing is kept.
    pub fn update_moons(&mut self, want: bool) {
        self.moving.moons = match (want, self.moving.time_ms) {
            (true, Some(ms)) => crate::moons::moons_at_ms(ms),
            _ => Vec::new(),
        };
    }
    /// The name shown for a moon: the host's, else the English one.
    pub fn moon_name(&self, def: usize) -> String {
        let m = &crate::moons::MOONS[def];
        self.moving
            .moon_names
            .get(m.key)
            .cloned()
            .unwrap_or_else(|| m.name.to_string())
    }
    /// The planet a moon circles, as drawn now (the host's own body list may replace the computed one).
    pub fn moon_planet(&self, def: usize) -> Option<&crate::Body> {
        let pic = crate::moons::planet_picture(crate::moons::MOONS[def].planet);
        self.bodies.iter().find(|b| b.picture() == Some(pic))
    }
    /// J2000 (ra, dec) in degrees of a moon: the planet as drawn, shifted by the moon's offset.
    pub fn moon_sky(&self, st: &crate::moons::MoonState) -> Option<(f64, f64)> {
        let b = self.moon_planet(st.def)?;
        let (ra, dec) = crate::tangent_to_sky(
            (b.ra_deg.to_radians(), b.dec_deg.to_radians()),
            st.xi,
            st.eta,
        );
        Some((ra.to_degrees(), dec.to_degrees()))
    }
    fn moon_state(&self, id: u32) -> Option<&crate::moons::MoonState> {
        let i = (id - MOON_ID_BASE) as usize;
        self.moving.moons.iter().find(|m| m.def == i)
    }

    /// Age in days of an element set at the component's time (negative: the time is before the epoch), and whether it is stale.
    fn age_days(&self, epoch_jd: f64) -> Option<(f64, bool)> {
        let jd = ephemeris::jd_from_ms(self.moving.time_ms?);
        let age = jd - epoch_jd;
        Some((age, age.abs() > STALE_DAYS))
    }

    pub(crate) fn moving_info(&self, id: u32) -> Option<Value> {
        if id >= MOON_ID_BASE {
            let st = self.moon_state(id)?;
            let m = &crate::moons::MOONS[st.def];
            let sky = self.moon_sky(st);
            let planet_key = crate::BODY_IMAGES[crate::moons::planet_picture(m.planet)];
            return Some(json!({
                "id": id, "host_id": format!("moon:{}", m.key), "kind": "moon", "names": [self.moon_name(st.def)], "planet": planet_key,
                "mag": m.mag, "ra_deg": sky.map(|s| s.0), "dec_deg": sky.map(|s| s.1),
                "east_arcsec": st.xi.to_degrees() * 3600.0, "north_arcsec": st.eta.to_degrees() * 3600.0,
                "separation_arcsec": st.xi.hypot(st.eta).to_degrees() * 3600.0,
                "behind_planet_side": st.behind_km > 0.0, "eclipsed": st.eclipsed
            }));
        }
        if id >= COMET_ID_BASE {
            let e = self.moving.comets.get((id - COMET_ID_BASE) as usize)?;
            let (age, stale) = self
                .age_days(e.el.epoch_jd)
                .map_or((None, None), |(a, s)| (Some(a), Some(s)));
            let mut names = vec![e.el.designation.clone()];
            if !e.el.name.is_empty() {
                names.insert(0, e.el.name.clone());
            }
            return Some(json!({
                "id": id, "host_id": format!("comet:{}", e.el.designation), "kind": "comet", "names": names,
                "mag": e.state.map(|s| s.mag), "r_au": e.state.map(|s| s.r_au), "delta_au": e.state.map(|s| s.delta_au),
                "epoch_jd": e.el.epoch_jd, "epoch": iso(e.el.epoch_jd), "age_days": age, "stale": stale,
                "ra_deg": e.state.map(|s| s.ra_deg), "dec_deg": e.state.map(|s| s.dec_deg)
            }));
        }
        let e = self.moving.sats.get((id - SAT_ID_BASE) as usize)?;
        let (age, stale) = self
            .age_days(e.sat.epoch_jd)
            .map_or((None, None), |(a, s)| (Some(a), Some(s)));
        let l = e.look;
        Some(json!({
            "id": id, "host_id": format!("sat:{}", e.sat.norad_id), "kind": "satellite",
            "names": if e.sat.name.is_empty() { vec![e.sat.norad_id.to_string()] } else { vec![e.sat.name.clone()] },
            "norad_id": e.sat.norad_id, "epoch_jd": e.sat.epoch_jd, "epoch": iso(e.sat.epoch_jd), "age_days": age, "stale": stale,
            "ra_deg": l.map(|l| l.ra_deg), "dec_deg": l.map(|l| l.dec_deg), "alt_deg": l.map(|l| l.alt_deg), "az_deg": l.map(|l| l.az_deg),
            "range_km": l.map(|l| l.range_km), "sunlit": l.map(|l| l.sunlit), "visible_pass": l.map(|l| l.visible_pass)
        }))
    }

    /// J2000 (ra, dec) in degrees of a moving object now, None when it is not placed.
    pub fn moving_position(&self, id: u32) -> Option<(f64, f64)> {
        if id >= MOON_ID_BASE {
            return self.moon_sky(self.moon_state(id)?);
        }
        if id >= COMET_ID_BASE {
            let s = self
                .moving
                .comets
                .get((id - COMET_ID_BASE) as usize)?
                .state?;
            Some((s.ra_deg, s.dec_deg))
        } else {
            let l = self.moving.sats.get((id - SAT_ID_BASE) as usize)?.look?;
            Some((l.ra_deg, l.dec_deg))
        }
    }

    pub(crate) fn moving_host_id(&self, id: u32) -> Option<String> {
        if id >= MOON_ID_BASE {
            return Some(format!(
                "moon:{}",
                crate::moons::MOONS.get((id - MOON_ID_BASE) as usize)?.key
            ));
        }
        if id >= COMET_ID_BASE {
            let e = self.moving.comets.get((id - COMET_ID_BASE) as usize)?;
            Some(format!("comet:{}", e.el.designation))
        } else {
            let e = self.moving.sats.get((id - SAT_ID_BASE) as usize)?;
            Some(format!("sat:{}", e.sat.norad_id))
        }
    }

    pub(crate) fn resolve_moving_host_id(&self, hid: &str) -> Option<u32> {
        if let Some(k) = hid.strip_prefix("moon:") {
            let i = crate::moons::MOONS.iter().position(|m| m.key == k)?;
            self.moving.moons.iter().find(|m| m.def == i)?;
            return Some(MOON_ID_BASE + i as u32);
        }
        if let Some(n) = hid.strip_prefix("sat:") {
            let n: u32 = n.parse().ok()?;
            return self
                .moving
                .sats
                .iter()
                .position(|e| e.sat.norad_id == n)
                .map(|i| SAT_ID_BASE + i as u32);
        }
        let d = hid.strip_prefix("comet:")?;
        self.moving
            .comets
            .iter()
            .position(|e| e.el.designation == d)
            .map(|i| COMET_ID_BASE + i as u32)
    }

    /// Search hits among the moving objects by name (and designation, NORAD number): only those that are placed now.
    pub(crate) fn moving_search(
        &self,
        q: &str, /* the search key */
        mut push: impl FnMut(u8, SearchTarget),
    ) {
        for st in &self.moving.moons {
            let Some((ra, dec)) = self.moon_sky(st) else {
                continue;
            };
            let m = &crate::moons::MOONS[st.def];
            let shown = self.moon_name(st.def);
            for n in [shown.as_str(), m.name, m.key] {
                if let Some(sc) = crate::search::score(&crate::search::key(n), q) {
                    push(
                        sc,
                        SearchTarget {
                            id: MOON_ID_BASE + st.def as u32,
                            kind: "moon",
                            matched: n.to_string(),
                            label: shown.clone(),
                            ra_deg: ra,
                            dec_deg: dec,
                        },
                    );
                    break;
                }
            }
        }
        for (i, e) in self.moving.sats.iter().enumerate() {
            let Some(l) = e.look else { continue };
            for n in [e.sat.name.as_str(), &e.sat.norad_id.to_string()] {
                if let Some(sc) = crate::search::score(&crate::search::key(n), q) {
                    push(
                        sc,
                        SearchTarget {
                            id: SAT_ID_BASE + i as u32,
                            kind: "satellite",
                            matched: n.to_string(),
                            label: if e.sat.name.is_empty() {
                                e.sat.norad_id.to_string()
                            } else {
                                e.sat.name.clone()
                            },
                            ra_deg: l.ra_deg,
                            dec_deg: l.dec_deg,
                        },
                    );
                    break;
                }
            }
        }
        for (i, e) in self.moving.comets.iter().enumerate() {
            let Some(s) = e.state else { continue };
            for n in [e.el.name.as_str(), e.el.designation.as_str()] {
                if n.is_empty() {
                    continue;
                }
                if let Some(sc) = crate::search::score(&crate::search::key(n), q) {
                    push(
                        sc,
                        SearchTarget {
                            id: COMET_ID_BASE + i as u32,
                            kind: "comet",
                            matched: n.to_string(),
                            label: if e.el.name.is_empty() {
                                e.el.designation.clone()
                            } else {
                                e.el.name.clone()
                            },
                            ra_deg: s.ra_deg,
                            dec_deg: s.dec_deg,
                        },
                    );
                    break;
                }
            }
        }
    }
}

/// One search hit before it is ranked.
pub struct SearchTarget {
    pub id: u32,
    pub kind: &'static str,
    pub matched: String,
    pub label: String,
    pub ra_deg: f64,
    pub dec_deg: f64,
}
