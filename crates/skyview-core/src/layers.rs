//! The layers of the view: one boolean per layer, a stable id string, a default and a group. The ids are a CONTRACT
//! (docs/layers.md, ADR 0010): they are only ever added, never renamed or removed once released. Unknown ids are ignored,
//! so a host written for a newer component still works with an older one.

pub struct LayerDef {
    pub id: &'static str,
    pub default: bool,
    /// "sky", "lines" or "overlays"
    pub group: &'static str,
    /// true when the layer draws nothing yet (it needs data or a feature that is not in the pack/component yet)
    pub later: bool,
    /// kept for hosts that already use the id (ADR 0010: never removed); it does what the layer named in its doc does
    pub deprecated: bool,
    pub doc: &'static str,
}

/// The ids kept for old hosts (ADR 0010: never removed); each does what the layer named in its doc does.
const fn is_deprecated(id: &str) -> bool {
    let (a, b) = (id.as_bytes(), "milky_way".as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

macro_rules! layers {
    ($( $f:ident : $def:expr, $group:expr, $later:expr, $doc:expr; )*) => {
        #[derive(Clone, Debug, PartialEq)]
        pub struct Layers { $(pub $f: bool,)* }
        impl Default for Layers {
            fn default() -> Self { Layers { $($f: $def,)* } }
        }
        /// Every layer, in display order.
        pub const LAYER_DEFS: &[LayerDef] = &[ $( LayerDef { id: stringify!($f), default: $def, group: $group, later: $later, deprecated: is_deprecated(stringify!($f)), doc: $doc }, )* ];
        impl Layers {
            pub fn get(&self, id: &str) -> Option<bool> {
                match id { $(stringify!($f) => Some(self.$f),)* _ => None }
            }
            fn set_exact(&mut self, id: &str, v: bool) -> bool {
                match id { $(stringify!($f) => { self.$f = v; true })* _ => false }
            }
        }
    };
}

layers! {
    stars: true, "sky", false, "the stars";
    star_labels: true, "sky", false, "proper names of stars";
    constellation_lines: true, "sky", false, "constellation figures";
    constellation_names: true, "sky", false, "constellation names (shown when the view is wide)";
    constellation_boundaries: false, "sky", false, "the IAU constellation boundaries";
    deep_sky_objects: true, "sky", false, "deep-sky objects as ellipses at their size and position angle";
    deep_sky_labels: true, "sky", false, "names of deep-sky objects (Messier, bright or large ones)";
    planets: true, "sky", false, "the Sun, Moon and planets given by the host, and their names";
    moon_large: false, "sky", false, "the Moon drawn at a readable size at every zoom (its true size when that is larger), with its lit share and apparent size, and the host's caption that says it is enlarged; needs planets (the Solar system view)";
    satellites: false, "sky", false, "satellites from the host's orbital elements (SGP4), above the horizon by default; needs a time and a place";
    comets: false, "sky", false, "comets from the host's orbital elements, with a magnitude estimate and a tail marker pointing away from the Sun; needs a time";
    milky_way: true, "sky", false, "DEPRECATED, the same switch as allsky: the Milky Way is part of the all-sky picture (kept for hosts that use the id)";
    meridian: false, "lines", false, "the local meridian (needs the site: lat and sidereal time)";
    equator: false, "lines", false, "the celestial equator";
    ecliptic: false, "lines", false, "the ecliptic";
    grid_equatorial: false, "lines", false, "the RA and Dec grid";
    grid_altaz: false, "lines", false, "the altitude and azimuth grid (needs the site)";
    horizon: true, "lines", false, "the horizon line (needs the site)";
    horizon_fill: false, "lines", false, "the ground below the horizon, filled (needs the site)";
    landscape: false, "lines", false, "the ground and skyline around the horizon: procedural, or a panorama the host loads (needs the site)";
    cardinals: false, "lines", false, "N, E, S, W on the horizon (needs the site)";
    fov: true, "overlays", false, "the field-of-view rectangle around the mount";
    fov_compass: false, "overlays", false, "north and east arrows at the rectangle";
    mount_crosshair: true, "overlays", false, "the mount crosshair";
    selection: true, "overlays", false, "the ring around the selected object";
    user_objects: true, "overlays", false, "the host's own objects (by name and J2000 coordinates), as diamonds, searchable and selectable";
    observation_list: true, "overlays", false, "the host's observation list: numbered rings in order, an optional path between them and the next target highlighted";
    allsky: true, "sky", false, "the continuous all-sky picture (HiPS tiles: the pack's offline map, finer tiles when the host supplies them), under everything; a coarser tile shows until the finer one has loaded";
}

/// Old ids, accepted on input only; each stands for the layers it used to switch.
const ALIASES: &[(&str, &[&str])] = &[
    ("constellations", &["constellation_lines"]),
    ("boundaries", &["constellation_boundaries"]),
    ("objects", &["deep_sky_objects"]),
    ("bodies", &["planets"]),
    ("grid", &["grid_equatorial"]),
    ("crosshair", &["mount_crosshair"]),
    (
        "labels",
        &["star_labels", "deep_sky_labels", "constellation_names"],
    ),
];

impl Layers {
    /// Set one layer. Returns false (and changes nothing) for an unknown id.
    pub fn set(&mut self, id: &str, v: bool) -> bool {
        // `milky_way` is deprecated and is `allsky` under another name: the two always read the same (ADR 0010: the id stays)
        if id == "milky_way" || id == "allsky" {
            self.milky_way = v;
            self.allsky = v;
            return true;
        }
        if self.set_exact(id, v) {
            return true;
        }
        match ALIASES.iter().find(|a| a.0 == id) {
            Some((_, to)) => {
                for t in *to {
                    self.set_exact(t, v);
                }
                true
            }
            None => false,
        }
    }
    /// `{"id": bool, ...}` applied on top of the current state: unknown ids and non-boolean values are ignored.
    pub fn merge_json(&mut self, json: &str) -> Result<(), String> {
        crate::limits::check_len("layers", json, crate::limits::MAX_SMALL_JSON)?;
        let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let o = v.as_object().ok_or("layers must be a JSON object")?;
        for (k, val) in o {
            if let Some(b) = val.as_bool() {
                self.set(k, b);
            }
        }
        Ok(())
    }
    /// The defaults with `json` applied.
    pub fn from_json(json: &str) -> Result<Layers, String> {
        let mut l = Layers::default();
        l.merge_json(json)?;
        Ok(l)
    }
    /// The whole state as a JSON object in display order.
    pub fn to_json(&self) -> String {
        let mut s = String::from("{");
        for (i, d) in LAYER_DEFS.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("\"{}\":{}", d.id, self.get(d.id).unwrap_or(false)));
        }
        s.push('}');
        s
    }
}
