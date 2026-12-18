//! User objects and the observation list (ADR 0014): the host hands in objects of its own (by name and J2000 coordinates) and the
//! ordered ids of the list it is working through; the component draws them, makes them searchable, selectable and hit-testable, and
//! reports what the person does. It stores nothing: a host that wants them kept keeps them.
//!
//! Host ids are strings and are stable across pack versions: `user:<uuid>` for a user object, `dso:<primary name>` for a bundled
//! deep-sky object, `star:<number>` for a star, `body:<name>` for a Sun, Moon or planet. The numeric ids of the draw list stay
//! internal (user objects use `USER_ID_BASE` and up, which no bundled id reaches).
use crate::{ang_sep, ObjectRec, Scene, BODY_ID_BASE, CON_ID_BASE, DSO_ID_BASE};
use serde::Deserialize;
use std::f64::consts::PI;

/// The numeric id of the first user object in the draw list, selection and hit tests (bundled ids stay below it).
pub const USER_ID_BASE: u32 = 4_000_000;
pub const MAX_USER_OBJECTS: usize = 20_000;
pub const MAX_LIST: usize = 5_000;

#[derive(Clone, Debug, PartialEq)]
pub struct UserObject {
    pub id: String,
    pub name: String,
    /// J2000, degrees
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub kind: String,
    pub size_arcmin: Option<f64>,
    pub mag: Option<f64>,
    pub note: String,
}

/// One object as the host writes it. Typed on purpose: a `serde_json::Value` of the whole text would cost about ten times the text
/// in memory before any check; a wrong type is an error that names the problem, and an unknown key is skipped.
#[derive(Deserialize)]
struct RawUserObject {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    ra_deg: Option<f64>,
    dec_deg: Option<f64>,
    #[serde(default)]
    kind: String,
    size_arcmin: Option<f64>,
    mag: Option<f64>,
    #[serde(default)]
    note: String,
}

/// Check and read the host's user objects: `[{id, name, ra_deg, dec_deg, kind?, size_arcmin?, mag?, note?}]`. An error names the
/// object; nothing is kept on an error. The text is at most `MAX_OBJECTS_JSON` bytes, checked before it is parsed.
pub fn parse_user_objects(json: &str) -> Result<Vec<UserObject>, String> {
    crate::limits::check_len("user objects", json, crate::limits::MAX_OBJECTS_JSON)?;
    let raw: Vec<RawUserObject> = serde_json::from_str(json).map_err(|e| {
        if json.trim_start().starts_with('[') {
            format!("user objects: {e}")
        } else {
            "user objects: an array is expected".to_string()
        }
    })?;
    if raw.len() > MAX_USER_OBJECTS {
        return Err(format!("user objects: at most {MAX_USER_OBJECTS}"));
    }
    let mut v = Vec::with_capacity(raw.len());
    for (i, o) in raw.into_iter().enumerate() {
        let (Some(ra_deg), Some(dec_deg)) = (o.ra_deg, o.dec_deg) else {
            return Err(format!("user object {i}: ra_deg and dec_deg are numbers"));
        };
        v.push(UserObject {
            id: o.id,
            name: o.name,
            ra_deg,
            dec_deg,
            kind: o.kind,
            size_arcmin: o.size_arcmin,
            mag: o.mag,
            note: o.note,
        });
    }
    let mut seen = std::collections::HashSet::new();
    for (i, o) in v.iter().enumerate() {
        let bad = |why: &str| Err(format!("user object {i}: {why}"));
        let tail = o.id.strip_prefix("user:").unwrap_or("");
        if tail.is_empty()
            || o.id.len() > 64
            || !tail
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
        {
            return bad("the id must be \"user:\" and up to 58 letters, digits, - _ : .");
        }
        if !seen.insert(o.id.clone()) {
            return bad("duplicate id");
        }
        if o.name.chars().count() > 120
            || o.note.chars().count() > 1000
            || o.kind.chars().count() > 40
        {
            return bad("name, kind or note too long");
        }
        if !o.ra_deg.is_finite()
            || !(0.0..360.0).contains(&o.ra_deg)
            || !o.dec_deg.is_finite()
            || !(-90.0..=90.0).contains(&o.dec_deg)
        {
            return bad("ra_deg must be in 0..360 and dec_deg in -90..90");
        }
        if o.size_arcmin
            .is_some_and(|s| !s.is_finite() || !(0.0..=600.0).contains(&s))
            || o.mag
                .is_some_and(|m| !m.is_finite() || !(-30.0..=60.0).contains(&m))
        {
            return bad("size_arcmin must be 0..600 and mag -30..60");
        }
    }
    Ok(v)
}

/// Host id to numeric id, for the ids that need a search (see `Scene::with_host_index`).
#[derive(Clone, Debug, Default)]
pub struct HostIndex {
    built: bool,
    n_dso: usize,
    n_user: usize,
    user: std::collections::HashMap<String, u32>,
    dso: std::collections::HashMap<String, u32>,
}

/// The list the host is working through: ordered host ids, whether to draw the path between them, and which one is next.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListState {
    pub ids: Vec<String>,
    pub path: bool,
    /// the index in `ids` of the next target
    pub next: Option<usize>,
}
impl ListState {
    /// At most `MAX_LIST_JSON` bytes (checked before parsing), `MAX_LIST` ids of at most 80 characters.
    pub fn parse(json: &str) -> Result<ListState, String> {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            ids: Vec<serde_json::Value>,
            path: Option<serde_json::Value>,
            next: Option<serde_json::Value>,
        }
        crate::limits::check_len("list", json, crate::limits::MAX_LIST_JSON)?;
        let r: Raw = serde_json::from_str(json).map_err(|e| format!("list: {e}"))?;
        if r.ids.len() > MAX_LIST {
            return Err(format!(
                "list: at most {MAX_LIST} ids of at most 80 characters"
            ));
        }
        let ids: Vec<String> = r
            .ids
            .into_iter()
            .filter_map(|x| match x {
                serde_json::Value::String(s) => Some(s),
                _ => None,
            })
            .collect();
        if ids.iter().any(|i| i.len() > 80) {
            return Err(format!(
                "list: at most {MAX_LIST} ids of at most 80 characters"
            ));
        }
        Ok(ListState {
            ids,
            path: r.path.and_then(|p| p.as_bool()).unwrap_or(false),
            next: r.next.and_then(|n| n.as_u64()).map(|n| n as usize),
        })
    }
}

fn key(s: &str) -> String {
    crate::search::key(s)
}

impl Scene {
    pub fn set_user_objects(&mut self, v: Vec<UserObject>) {
        self.user_objects = v;
        self.host_index.borrow_mut().built = false;
    }
    /// Run `f` on the map of host ids to numeric ids, built once (and again only when the number of objects changes): a list of
    /// 5,000 ids is resolved on every frame, so each lookup must not scan the catalogue.
    fn with_host_index<R>(&self, f: impl FnOnce(&HostIndex) -> R) -> R {
        let mut ix = self.host_index.borrow_mut();
        if !ix.built || ix.n_dso != self.objects.len() || ix.n_user != self.user_objects.len() {
            ix.n_dso = self.objects.len();
            ix.n_user = self.user_objects.len();
            ix.user.clear();
            ix.dso.clear();
            for (i, o) in self.user_objects.iter().enumerate() {
                ix.user
                    .entry(o.id.clone())
                    .or_insert(USER_ID_BASE + i as u32);
            }
            for (i, o) in self.objects.iter().enumerate() {
                if let Some(first) = o.names.first() {
                    ix.dso.entry(key(first)).or_insert(DSO_ID_BASE + i as u32);
                }
            }
            ix.built = true;
        }
        f(&ix)
    }
    fn dso_name(&self, i: usize) -> String {
        self.objects[i].names.first().cloned().unwrap_or_default()
    }
    /// The stable host id of a numeric draw-list id.
    pub fn host_id(&self, id: u32) -> Option<String> {
        if id >= crate::moving::SAT_ID_BASE {
            return self.moving_host_id(id);
        }
        if id >= USER_ID_BASE {
            return self
                .user_objects
                .get((id - USER_ID_BASE) as usize)
                .map(|o| o.id.clone());
        }
        if id >= CON_ID_BASE {
            return None;
        }
        if id >= DSO_ID_BASE {
            let i = (id - DSO_ID_BASE) as usize;
            return (i < self.objects.len()).then(|| format!("dso:{}", self.dso_name(i)));
        }
        if id >= BODY_ID_BASE {
            let b = self.bodies.iter().find(|b| BODY_ID_BASE + b.id == id)?;
            return Some(format!("body:{}", b.name));
        }
        self.index_of(id).map(|_| format!("star:{id}"))
    }
    /// The numeric id of a host id (None when it is unknown now: an object of a pack that is not loaded, a deleted user object).
    pub fn resolve_host_id(&self, hid: &str) -> Option<u32> {
        if hid.starts_with("sat:") || hid.starts_with("comet:") || hid.starts_with("moon:") {
            return self.resolve_moving_host_id(hid);
        }
        if let Some(rest) = hid.strip_prefix("user:") {
            let _ = rest;
            return self.with_host_index(|ix| ix.user.get(hid).copied());
        }
        if let Some(n) = hid.strip_prefix("star:") {
            let id: u32 = n.parse().ok()?;
            return self.index_of(id).map(|_| id);
        }
        if let Some(n) = hid.strip_prefix("dso:") {
            let k = key(n);
            return self.with_host_index(|ix| ix.dso.get(&k).copied());
        }
        if let Some(n) = hid.strip_prefix("body:") {
            return self
                .bodies
                .iter()
                .find(|b| b.name == n)
                .map(|b| BODY_ID_BASE + b.id);
        }
        None
    }
    /// J2000 (ra, dec) in radians of a host id.
    pub fn position_of_host_id(&self, hid: &str) -> Option<(f64, f64)> {
        let id = self.resolve_host_id(hid)?;
        if id >= crate::moving::SAT_ID_BASE {
            let (ra, dec) = self.moving_position(id)?;
            return Some((ra.to_radians(), dec.to_radians()));
        }
        if id >= USER_ID_BASE {
            let o = &self.user_objects[(id - USER_ID_BASE) as usize];
            return Some((o.ra_deg.to_radians(), o.dec_deg.to_radians()));
        }
        if id >= DSO_ID_BASE {
            let o: &ObjectRec = &self.objects[(id - DSO_ID_BASE) as usize];
            return Some((o.ra_deg.to_radians(), o.dec_deg.to_radians()));
        }
        if id >= BODY_ID_BASE {
            let b = self.bodies.iter().find(|b| BODY_ID_BASE + b.id == id)?;
            return Some((b.ra_deg.to_radians(), b.dec_deg.to_radians()));
        }
        self.index_of(id).map(|i| (self.ra[i], self.dec[i]))
    }
}

/// Points along the great circle from a to b (radians), at most every 2 degrees, 2 to 49 points.
pub fn great_circle(a: (f64, f64), b: (f64, f64)) -> Vec<(f64, f64)> {
    let d = ang_sep(a.0, a.1, b.0, b.1);
    let n = ((d.to_degrees() / 2.0).ceil() as usize).clamp(1, 48);
    let v = |p: (f64, f64)| [p.1.cos() * p.0.cos(), p.1.cos() * p.0.sin(), p.1.sin()];
    let (va, vb) = (v(a), v(b));
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let (s0, s1) = if d.sin().abs() < 1e-9 {
                (1.0 - t, t)
            } else {
                (((1.0 - t) * d).sin() / d.sin(), (t * d).sin() / d.sin())
            };
            let p = [
                s0 * va[0] + s1 * vb[0],
                s0 * va[1] + s1 * vb[1],
                s0 * va[2] + s1 * vb[2],
            ];
            (
                p[1].atan2(p[0]).rem_euclid(2.0 * PI),
                p[2].atan2(p[0].hypot(p[1])),
            )
        })
        .collect()
}

/// IAU 1976 precession of (ra, dec) radians from J2000 to the mean equator of the date `jd` (Julian date), and back.
pub fn precess(ra: f64, dec: f64, jd: f64, to_date: bool) -> (f64, f64) {
    let t = (jd - 2_451_545.0) / 36525.0;
    let asec = PI / 648_000.0;
    let zeta = (2306.2181 * t + 0.30188 * t * t + 0.017998 * t * t * t) * asec;
    let z = (2306.2181 * t + 1.09468 * t * t + 0.018203 * t * t * t) * asec;
    let theta = (2004.3109 * t - 0.42665 * t * t - 0.041833 * t * t * t) * asec;
    let (a, b, c) = if to_date {
        (zeta, z, theta)
    } else {
        (-z, -zeta, -theta)
    };
    // forward: ra' = z + atan2(cos d sin(ra+zeta), cos th cos d cos(ra+zeta) - sin th sin d); the inverse swaps and negates
    let (sd, cd) = dec.sin_cos();
    let (sr, cr) = (ra + a).sin_cos();
    let (st, ct) = c.sin_cos();
    let x = cd * sr;
    let y = ct * cd * cr - st * sd;
    let zz = st * cd * cr + ct * sd;
    (
        (b + x.atan2(y)).rem_euclid(2.0 * PI),
        zz.clamp(-1.0, 1.0).asin(),
    )
}
