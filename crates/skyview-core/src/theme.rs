//! Theme: every colour and size a backend needs, as plain data. Comes from JSON (or CSS custom properties read by the
//! web wrapper and turned into this JSON). Four built-ins: default, night (red only), high contrast, light.
use serde::{Deserialize, Serialize};

pub type Rgb = [u8; 3];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub name: String,
    pub background: Rgb,
    /// "mono": every star uses `star_mono`; "spectral": colour by class O B A F G K M (index 0..6)
    pub star_mode: String,
    pub star_mono: Rgb,
    pub star_spectral: [Rgb; 7],
    pub constellation_line: Rgb,
    pub constellation_alpha: f64,
    pub label: Rgb,
    pub horizon: Rgb,
    pub grid: Rgb,
    pub fov: Rgb,
    pub crosshair: Rgb,
    pub selection: Rgb,
    pub body: Rgb,
    /// deep-sky object outlines and constellation boundaries
    pub object: Rgb,
    pub boundary: Rgb,
    pub meridian: Rgb,
    pub equator: Rgb,
    pub ecliptic: Rgb,
    pub altaz_grid: Rgb,
    /// the ground below the horizon (drawn translucent)
    pub ground: Rgb,
    pub cardinal: Rgb,
    /// the landscape: with `landscape_mono` its luminance is multiplied by this colour (red only at night), else its own colours show
    pub landscape_tint: Rgb,
    pub landscape_mono: bool,
    /// the picture colour of a cutout's brightest value (a grey picture is multiplied by it): white by day, red only at night
    pub image_tint: Rgb,
    /// pictures are ink on paper (they darken a light background: the light theme) instead of light added to a dark sky
    pub image_ink: bool,
    /// pictures are grey-converted and tinted by `image_tint` (the night theme: red only), instead of showing their own colours
    pub image_mono: bool,
    /// the host's own objects, the observation list's rings, its next target and its path, the pick preview
    pub user_object: Rgb,
    pub list_marker: Rgb,
    pub list_next: Rgb,
    pub list_path: Rgb,
    pub pick: Rgb,
    /// the satellites' squares and the comets' rings and tails
    pub satellite: Rgb,
    pub comet: Rgb,
    /// the host's target markers by state (the selected one uses `selection`); a shape tells them apart too, so colour is never alone
    pub marker_planned: Rgb,
    pub marker_running: Rgb,
    pub marker_done: Rgb,
    pub marker_skipped: Rgb,
    /// the label font (the host loads it; the CPU raster uses the pinned font file)
    pub font_family: String,
    /// label size in CSS px before `density`
    pub font_px: f64,
    /// 1.0 desktop, about 1.3 phone: scales star sizes, line widths, tap radius and label size
    pub density: f64,
}

fn h(s: &str) -> Rgb {
    let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap();
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

impl Default for Theme {
    fn default() -> Theme {
        Theme {
            name: "default".into(),
            background: h("#080a18"),
            star_mode: "spectral".into(),
            star_mono: h("#ffffff"),
            star_spectral: [
                h("#9bb0ff"),
                h("#aabfff"),
                h("#cad7ff"),
                h("#f8f7ff"),
                h("#fff4ea"),
                h("#ffd2a1"),
                h("#ffa95c"),
            ],
            constellation_line: h("#3c6eaa"),
            constellation_alpha: 0.7,
            label: h("#b4c8e6"),
            horizon: h("#785a3c"),
            grid: h("#243049"),
            fov: h("#ffc800"),
            crosshair: h("#50ff78"),
            selection: h("#ffffff"),
            body: h("#ffe9a8"),
            object: h("#c8a0ff"),
            boundary: h("#3a4a2a"),
            meridian: h("#4a8a6a"),
            equator: h("#4a6a8a"),
            ecliptic: h("#aa8a3a"),
            altaz_grid: h("#3a2a4a"),
            ground: h("#1a1410"),
            cardinal: h("#c8a078"),
            landscape_tint: [255, 255, 255],
            landscape_mono: false,
            image_tint: [255, 246, 236],
            image_ink: false,
            image_mono: false,
            user_object: h("#ff9a4a"),
            list_marker: h("#4ad0c8"),
            list_next: h("#ffd23a"),
            list_path: h("#4a8ab0"),
            pick: h("#ff5a9a"),
            satellite: h("#7fd8ff"),
            comet: h("#9dffb4"),
            marker_planned: h("#6cc4ff"),
            marker_running: h("#ffd23a"),
            marker_done: h("#6ee08a"),
            marker_skipped: h("#9a9fb0"),
            font_family: "SkyviewMono".into(),
            font_px: 9.0,
            density: 1.0,
        }
    }
}

impl Theme {
    pub fn night() -> Theme {
        let r = |v: u8| [v, 0, 0];
        Theme {
            name: "night".into(),
            background: r(8),
            star_mode: "mono".into(),
            star_mono: r(230),
            star_spectral: [r(230); 7],
            constellation_line: r(110),
            label: r(190),
            horizon: r(150),
            grid: r(60),
            fov: r(255),
            crosshair: r(255),
            selection: r(255),
            body: r(230),
            object: r(170),
            boundary: r(50),
            meridian: r(90),
            equator: r(70),
            ecliptic: r(80),
            altaz_grid: r(45),
            ground: r(20),
            cardinal: r(170),
            landscape_tint: [255, 0, 0],
            landscape_mono: true,
            image_tint: [255, 0, 0],
            image_mono: true,
            user_object: [255, 0, 0],
            list_marker: [200, 0, 0],
            list_next: [255, 0, 0],
            list_path: [130, 0, 0],
            pick: [255, 0, 0],
            satellite: [220, 0, 0],
            comet: [255, 0, 0],
            marker_planned: r(150),
            marker_running: r(255),
            marker_done: r(110),
            marker_skipped: r(70),
            ..Theme::default()
        }
    }
    pub fn high_contrast() -> Theme {
        Theme {
            name: "high-contrast".into(),
            background: [0, 0, 0],
            star_mode: "mono".into(),
            constellation_line: [255, 255, 255],
            constellation_alpha: 1.0,
            label: [255, 255, 0],
            horizon: [255, 255, 255],
            grid: [128, 128, 128],
            fov: [0, 255, 255],
            crosshair: [255, 0, 255],
            selection: [255, 255, 0],
            body: [255, 255, 255],
            object: [255, 128, 255],
            boundary: [160, 160, 0],
            meridian: [0, 255, 0],
            equator: [0, 160, 255],
            ecliptic: [255, 160, 0],
            altaz_grid: [96, 96, 96],
            ground: [40, 40, 40],
            cardinal: [255, 255, 255],
            satellite: [0, 255, 255],
            comet: [0, 255, 0],
            marker_planned: [0, 255, 255],
            marker_running: [255, 255, 0],
            marker_done: [0, 255, 0],
            marker_skipped: [200, 200, 200],
            font_px: 11.0,
            ..Theme::default()
        }
    }
    pub fn light() -> Theme {
        Theme {
            name: "light".into(),
            image_ink: true,
            background: h("#f4f1ea"),
            star_mode: "mono".into(),
            star_mono: h("#1a1a2e"),
            constellation_line: h("#7c8db5"),
            label: h("#2b2b44"),
            horizon: h("#8a6d3b"),
            grid: h("#d8d3c4"),
            fov: h("#c25400"),
            crosshair: h("#007a33"),
            selection: h("#c2185b"),
            body: h("#8a5a00"),
            object: h("#6a3fa0"),
            boundary: h("#a9b48a"),
            meridian: h("#3a8a5a"),
            equator: h("#3a6ab0"),
            ecliptic: h("#b07a10"),
            altaz_grid: h("#cfc3d8"),
            ground: h("#d9d2c0"),
            cardinal: h("#6a4a20"),
            satellite: h("#0b6a8f"),
            comet: h("#1b7a3a"),
            marker_planned: h("#1b6ab0"),
            marker_running: h("#b07a10"),
            marker_done: h("#1b7a3a"),
            marker_skipped: h("#6b6f80"),
            ..Theme::default()
        }
    }
    pub fn builtin(name: &str) -> Option<Theme> {
        match name {
            "default" => Some(Theme::default()),
            "night" => Some(Theme::night()),
            "high-contrast" => Some(Theme::high_contrast()),
            "light" => Some(Theme::light()),
            _ => None,
        }
    }
    /// Colours may be written "#rrggbb" in JSON: this accepts either `[r,g,b]` arrays or hex strings by pre-normalising.
    pub fn from_json(s: &str) -> Result<Theme, String> {
        crate::limits::check_len("theme", s, crate::limits::MAX_SMALL_JSON)?;
        let mut v: serde_json::Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
        normalise_colours(&mut v);
        // a theme may start from a built-in: {"extends":"night", ...overrides}
        let base = v
            .get("extends")
            .and_then(|b| b.as_str())
            .and_then(Theme::builtin)
            .unwrap_or_default();
        let mut merged = serde_json::to_value(&base).unwrap();
        if let (Some(m), Some(o)) = (merged.as_object_mut(), v.as_object()) {
            for (k, val) in o {
                if k != "extends" {
                    m.insert(k.clone(), val.clone());
                }
            }
        }
        serde_json::from_value(merged).map_err(|e| e.to_string())
    }
    pub fn star_color(&self, class: u8) -> Rgb {
        if self.star_mode == "spectral" {
            self.star_spectral[(class as usize).min(6)]
        } else {
            self.star_mono
        }
    }
    /// Every colour the theme can produce: used by the red-only test.
    pub fn all_colours(&self) -> Vec<Rgb> {
        let mut v = vec![
            self.background,
            self.star_mono,
            self.constellation_line,
            self.label,
            self.horizon,
            self.grid,
            self.fov,
            self.crosshair,
            self.selection,
            self.body,
            self.object,
            self.boundary,
            self.meridian,
            self.equator,
            self.ecliptic,
            self.altaz_grid,
            self.ground,
            self.cardinal,
            self.landscape_tint,
            self.image_tint,
            self.user_object,
            self.list_marker,
            self.list_next,
            self.list_path,
            self.pick,
            self.satellite,
            self.comet,
            self.marker_planned,
            self.marker_running,
            self.marker_done,
            self.marker_skipped,
        ];
        v.extend(self.star_spectral);
        v
    }
}

fn normalise_colours(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::String(s)
            if s.starts_with('#') && s.len() == 7 && u32::from_str_radix(&s[1..], 16).is_ok() =>
        {
            let c = h(s);
            *v = serde_json::json!([c[0], c[1], c[2]]);
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(normalise_colours),
        serde_json::Value::Object(o) => o.values_mut().for_each(normalise_colours),
        _ => {}
    }
}
