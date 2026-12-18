//! Search by name or identifier ("M13", "NGC 224", "Vega", "Orion") and the info of one object, as plain data for a host.
use crate::{Scene, BODY_ID_BASE, CON_ID_BASE, DSO_ID_BASE, USER_ID_BASE};
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    pub id: u32,
    /// "star", "object", "constellation" or "user" (the host's own object)
    pub kind: &'static str,
    /// the name that matched
    pub matched: String,
    /// the object's primary name
    pub label: String,
    pub ra_deg: f64,
    pub dec_deg: f64,
}

/// lower case, letters and digits only: "M 13", "m13" and "M-13" are the same key
pub fn key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) fn score(name_key: &str, q: &str) -> Option<u8> {
    if name_key == q {
        Some(0)
    } else if name_key.starts_with(q) {
        Some(1)
    } else if q.len() >= 3 && name_key.contains(q) {
        Some(2)
    } else {
        None
    }
}

impl Scene {
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        let q = key(query);
        if q.is_empty() || limit == 0 {
            return vec![];
        }
        // (score, magnitude, hit)
        let mut found: Vec<(u8, f64, SearchHit)> = Vec::new();
        for (i, n) in self.names.iter().enumerate() {
            if let Some(n) = n {
                if let Some(sc) = score(&key(n), &q) {
                    found.push((
                        sc,
                        self.mag[i],
                        SearchHit {
                            id: self.ids[i],
                            kind: "star",
                            matched: n.clone(),
                            label: n.clone(),
                            ra_deg: self.ra[i].to_degrees(),
                            dec_deg: self.dec[i].to_degrees(),
                        },
                    ));
                }
            }
        }
        for (i, o) in self.objects.iter().enumerate() {
            let best = o
                .names
                .iter()
                .filter_map(|n| score(&key(n), &q).map(|s| (s, n)))
                .min_by_key(|(s, _)| *s);
            if let Some((sc, n)) = best {
                found.push((
                    sc,
                    o.mag.unwrap_or(99.0),
                    SearchHit {
                        id: DSO_ID_BASE + i as u32,
                        kind: "object",
                        matched: n.clone(),
                        label: self.object_label(i),
                        ra_deg: o.ra_deg,
                        dec_deg: o.dec_deg,
                    },
                ));
            }
        }
        for (i, c) in self.con_labels.iter().enumerate() {
            let sc =
                score(&key(&c.name), &q).or_else(|| score(&key(&c.abbr), &q).filter(|s| *s == 0));
            if let Some(sc) = sc {
                found.push((
                    sc,
                    50.0,
                    SearchHit {
                        id: CON_ID_BASE + i as u32,
                        kind: "constellation",
                        matched: c.name.clone(),
                        label: c.name.clone(),
                        ra_deg: c.ra.to_degrees(),
                        dec_deg: c.dec.to_degrees(),
                    },
                ));
            }
        }
        for (i, u) in self.user_objects.iter().enumerate() {
            if let Some(sc) = score(&key(&u.name), &q) {
                found.push((
                    sc,
                    u.mag.unwrap_or(0.0) - 100.0,
                    SearchHit {
                        id: USER_ID_BASE + i as u32,
                        kind: "user",
                        matched: u.name.clone(),
                        label: u.name.clone(),
                        ra_deg: u.ra_deg,
                        dec_deg: u.dec_deg,
                    },
                ));
            }
        }
        // the Sun, the Moon and the planets, computed by the component or fed by the host (`scene.bodies` holds whichever is in
        // force), by name and with the common aliases; ranked ahead of anything else with the same match
        for b in &self.bodies {
            let aliases: &[&str] = match b.name.as_str() {
                "Sun" => &["Sol"],
                "Moon" => &["Luna"],
                _ => &[],
            };
            let best = std::iter::once(b.name.as_str())
                .chain(aliases.iter().copied())
                .filter_map(|n| score(&key(n), &q).map(|s| (s, n)))
                .min_by_key(|(s, _)| *s);
            if let Some((sc, n)) = best {
                found.push((
                    sc,
                    -100.0,
                    SearchHit {
                        id: BODY_ID_BASE + b.id,
                        kind: "body",
                        matched: n.to_string(),
                        label: b.name.clone(),
                        ra_deg: b.ra_deg,
                        dec_deg: b.dec_deg,
                    },
                ));
            }
        }
        self.moving_search(&q, |sc, t| {
            found.push((
                sc,
                -50.0,
                SearchHit {
                    id: t.id,
                    kind: t.kind,
                    matched: t.matched,
                    label: t.label,
                    ra_deg: t.ra_deg,
                    dec_deg: t.dec_deg,
                },
            ));
        });
        found.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(a.2.id.cmp(&b.2.id))
        });
        found.into_iter().take(limit).map(|f| f.2).collect()
    }

    /// The name a label shows: the Messier number when there is one, else the primary id.
    pub fn object_label(&self, i: usize) -> String {
        let o = &self.objects[i];
        o.names
            .iter()
            .find(|n| n.starts_with("M "))
            .or(o.names.first())
            .cloned()
            .unwrap_or_default()
    }

    /// Everything a host needs for an info card. `type_code` is the pack's object type (see `docs/pack-format.md`).
    pub fn info(&self, id: u32) -> Option<Value> {
        if id >= crate::moving::SAT_ID_BASE {
            return self.moving_info(id);
        }
        if id >= USER_ID_BASE {
            let u = self.user_objects.get((id - USER_ID_BASE) as usize)?;
            return Some(json!({
                "id": id, "host_id": u.id, "kind": "user", "names": [u.name], "type_code": u.kind, "mag": u.mag,
                "major_arcmin": u.size_arcmin, "note": u.note, "ra_deg": u.ra_deg, "dec_deg": u.dec_deg
            }));
        }
        if (DSO_ID_BASE..CON_ID_BASE).contains(&id) {
            let o = self.objects.get((id - DSO_ID_BASE) as usize)?;
            let mut v = json!({
                "id": id, "kind": "object", "names": o.names, "type_code": o.kind, "mag": o.mag,
                "major_arcmin": o.major_arcmin, "minor_arcmin": o.minor_arcmin, "pa_deg": o.pa_deg,
                "constellation": o.constellation, "ra_deg": o.ra_deg, "dec_deg": o.dec_deg
            });
            // only a dark nebula of Lynds' catalogue has one (1 lightest to 6 darkest); other objects answer as they always did
            if let (Some(q), Some(m)) = (o.opacity, v.as_object_mut()) {
                m.insert("opacity".into(), q.into());
            }
            return Some(v);
        }
        if (BODY_ID_BASE..DSO_ID_BASE).contains(&id) {
            let b = self.bodies.iter().find(|b| BODY_ID_BASE + b.id == id)?;
            return Some(json!({
                "id": id, "host_id": format!("body:{}", b.name), "kind": "body", "body_kind": b.kind, "names": [b.name],
                "major_arcmin": b.size_deg * 60.0, "phase": b.phase, "ra_deg": b.ra_deg, "dec_deg": b.dec_deg
            }));
        }
        if id >= CON_ID_BASE {
            let c = self.con_labels.get((id - CON_ID_BASE) as usize)?;
            return Some(
                json!({"id": id, "kind": "constellation", "names": [c.name], "constellation": c.abbr, "ra_deg": c.ra.to_degrees(), "dec_deg": c.dec.to_degrees()}),
            );
        }
        let i = self.index_of(id)?;
        Some(json!({
            "id": id, "kind": "star", "names": self.names[i].iter().collect::<Vec<_>>(), "mag": self.mag[i], "class": self.class[i],
            "ra_deg": self.ra[i].to_degrees(), "dec_deg": self.dec[i].to_degrees()
        }))
    }
}
