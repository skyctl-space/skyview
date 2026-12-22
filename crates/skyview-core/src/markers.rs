//! Target markers: the host hands in a short list of markers (a night's plan: id, a place or an object id, a label, a state from a fixed
//! palette, a selected flag); the component draws them as rings with a second cue besides colour, and reports a tap on one as a
//! `sky-marker` event. It stores nothing and never moves a mount: the host decides what a marker means.
//!
//! The label is the host's text and is only ever drawn as text (control characters are dropped, at most `MAX_LABEL` characters).
use crate::Scene;
use serde::Deserialize;

/// Most markers (a night's plan is a few dozen).
pub const MAX_MARKERS: usize = 500;
/// The text of the markers: 256 KiB, checked before it is parsed.
pub const MAX_MARKERS_JSON: usize = 256 << 10;
/// Longest label, in characters (a number or a short name).
pub const MAX_LABEL: usize = 24;
/// The label ids in the draw list start here (above every object id, below the observation list's numbers).
pub const MARKER_LABEL_BASE: u32 = 0xFFF0_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerState {
    Planned,
    Running,
    Done,
    Skipped,
}

impl MarkerState {
    pub fn name(self) -> &'static str {
        match self {
            MarkerState::Planned => "planned",
            MarkerState::Running => "running",
            MarkerState::Done => "done",
            MarkerState::Skipped => "skipped",
        }
    }
}

/// Where a marker is: a point of the sky (J2000, radians) or a host id (`dso:M 31`, `user:..`, `star:..`, `body:..`) resolved every frame.
#[derive(Clone, Debug, PartialEq)]
pub enum MarkerAt {
    Sky(f64, f64),
    Object(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub id: String,
    pub at: MarkerAt,
    pub label: String,
    pub state: MarkerState,
    pub selected: bool,
}

#[derive(Deserialize)]
struct Raw {
    #[serde(default)]
    id: String,
    ra_deg: Option<f64>,
    dec_deg: Option<f64>,
    object: Option<String>,
    #[serde(default)]
    label: String,
    state: Option<String>,
    #[serde(default)]
    selected: bool,
}

/// Check and read the host's markers: `[{id, ra_deg, dec_deg | object, label?, state?, selected?}]`. An error names the marker and
/// nothing is kept; an unknown key is skipped.
pub fn parse(json: &str) -> Result<Vec<Marker>, String> {
    crate::limits::check_len("markers", json, MAX_MARKERS_JSON)?;
    let raw: Vec<Raw> = serde_json::from_str(json).map_err(|e| {
        if json.trim_start().starts_with('[') {
            format!("markers: {e}")
        } else {
            "markers: an array is expected".to_string()
        }
    })?;
    if raw.len() > MAX_MARKERS {
        return Err(format!("markers: at most {MAX_MARKERS}"));
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(raw.len());
    for (i, r) in raw.into_iter().enumerate() {
        let bad = |why: &str| Err(format!("marker {i}: {why}"));
        if r.id.is_empty() || r.id.chars().count() > 64 || r.id.chars().any(char::is_control) {
            return bad("the id is 1 to 64 characters");
        }
        if !seen.insert(r.id.clone()) {
            return bad("duplicate id");
        }
        let at = match (r.ra_deg, r.dec_deg, r.object) {
            (Some(ra), Some(dec), None) => {
                if !ra.is_finite()
                    || !(0.0..360.0).contains(&ra)
                    || !dec.is_finite()
                    || !(-90.0..=90.0).contains(&dec)
                {
                    return bad("ra_deg must be in 0..360 and dec_deg in -90..90");
                }
                MarkerAt::Sky(ra.to_radians(), dec.to_radians())
            }
            (None, None, Some(o)) => {
                if o.is_empty() || o.len() > 80 {
                    return bad("object is a host id of at most 80 bytes");
                }
                MarkerAt::Object(o)
            }
            _ => return bad("give ra_deg and dec_deg, or object, not both"),
        };
        let state = match r.state.as_deref() {
            None | Some("planned") => MarkerState::Planned,
            Some("running") => MarkerState::Running,
            Some("done") => MarkerState::Done,
            Some("skipped") => MarkerState::Skipped,
            Some(_) => return bad("state is planned, running, done or skipped"),
        };
        if r.label.chars().count() > MAX_LABEL {
            return bad(&format!("label at most {MAX_LABEL} characters"));
        }
        // the host's text is only drawn: no control character gets to the canvas
        let label: String = r.label.chars().filter(|c| !c.is_control()).collect();
        out.push(Marker {
            id: r.id,
            at,
            label,
            state,
            selected: r.selected,
        });
    }
    Ok(out)
}

/// The J2000 place (radians) of a marker now: its own point, or where its object is (None while the object is unknown).
pub fn position(scene: &Scene, m: &Marker) -> Option<(f64, f64)> {
    match &m.at {
        MarkerAt::Sky(ra, dec) => Some((*ra, *dec)),
        MarkerAt::Object(h) => scene.position_of_host_id(h),
    }
}
