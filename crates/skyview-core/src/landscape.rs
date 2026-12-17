//! The landscape layer: the ground and the skyline around the horizon. Pure geometry; the host decodes a panorama
//! (`createImageBitmap`) and the renderer draws the triangles this module places.
//!
//! Two sources, one mesh:
//! - **procedural** (the default, no picture, no licence): the ground below a gentle skyline, in the theme's ground colour;
//! - **panorama**: an equirectangular picture (360 degrees of azimuth across, `vspan_deg` of altitude down), placed by the
//!   north offset, the horizon level and a tilt.
//!
//! Picture convention. Pixel `(x, y)` of a `w` x `h` panorama (pixel-edge coordinates, x right, y down) shows
//! `az = north_offset_deg + 360 * (x / w - 1/2)` (azimuth from true north through east, so it grows to the right: the picture
//! looks outward, as a photo does) and picture altitude `alt_img = vspan_deg * (1/2 - y / h)`. The sky shows it at
//! `alt = alt_img + horizon(az)` where `horizon(az) = level_deg + tilt_deg * cos(az - tilt_az_deg)`: the picture's own horizon
//! (the row `alt_img = 0`) sits on the horizon at level 0 and tilt 0, and a level or a tilt moves it.
use crate::{altaz_to_eq, Scene, Theme, View};
use std::f64::consts::PI;

/// Largest panorama the component accepts (the host also refuses a bigger file with a visible message).
pub const PANO_MAX_W: u32 = 8192;
pub const PANO_MAX_H: u32 = 4096;
/// The landscape is cut to this many quads a frame (a wide view at a fine step); beyond it the step grows.
const MAX_QUADS: usize = 40_000;

/// What the host tells the component about the panorama it has decoded and uploaded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanoInfo {
    pub w: u32,
    pub h: u32,
    /// altitude covered by the picture's height (180 for a full sphere, 2:1; less for a band)
    pub vspan_deg: f64,
}
impl PanoInfo {
    /// A picture is accepted when it is not empty, within the limits, wider than tall and spans 1 to 180 degrees.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.w < 16 || self.h < 8 {
            return Err("panorama too small");
        }
        if self.w > PANO_MAX_W || self.h > PANO_MAX_H {
            return Err("panorama too large");
        }
        if self.w < self.h {
            return Err("panorama must be at least as wide as it is tall");
        }
        if !self.vspan_deg.is_finite() || !(1.0..=180.0).contains(&self.vspan_deg) {
            return Err("vertical span must be 1 to 180 degrees");
        }
        Ok(())
    }
}

/// The landscape controls (state in). The layer `landscape` switches the whole layer.
#[derive(Clone, Debug, PartialEq)]
pub struct LandscapeParams {
    /// compass azimuth (degrees, east of north) of the picture's centre column
    pub north_offset_deg: f64,
    /// the picture's horizon is raised by this many degrees (-30 to 30)
    pub level_deg: f64,
    /// the horizon is tilted by this amplitude (0 to 30 degrees), highest toward `tilt_az_deg`
    pub tilt_deg: f64,
    pub tilt_az_deg: f64,
    /// 0 to 1
    pub opacity: f64,
    /// a multiplier, 0 to 2 (1 is the picture as it is)
    pub brightness: f64,
    /// the decoded panorama, or `None` for the procedural landscape
    pub pano: Option<PanoInfo>,
}
impl Default for LandscapeParams {
    fn default() -> Self {
        LandscapeParams {
            north_offset_deg: 0.0,
            level_deg: 0.0,
            tilt_deg: 0.0,
            tilt_az_deg: 0.0,
            opacity: 1.0,
            brightness: 1.0,
            pano: None,
        }
    }
}
impl LandscapeParams {
    /// Merge a JSON object: known keys replace, unknown keys and wrong types are ignored, numbers are clamped.
    /// `"pano": null` goes back to the procedural landscape; `"pano": {"w","h","vspan_deg"}` is validated (`PanoInfo::check`) and
    /// an invalid one is an error and changes nothing.
    pub fn merge_json(&mut self, s: &str) -> Result<(), String> {
        crate::limits::check_len("landscape", s, crate::limits::MAX_SMALL_JSON)?;
        let v: serde_json::Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let o = v.as_object().ok_or("landscape must be an object")?;
        let num = |k: &str, lo: f64, hi: f64| {
            o.get(k)
                .and_then(|x| x.as_f64())
                .filter(|x| x.is_finite())
                .map(|x| x.clamp(lo, hi))
        };
        let pano = match o.get("pano") {
            Some(serde_json::Value::Null) => Some(None),
            Some(p) if p.is_object() => {
                let g = |k: &str| p.get(k).and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
                let (w, h) = (g("w"), g("h"));
                if !(w.is_finite() && h.is_finite() && w >= 0.0 && h >= 0.0 && w <= 1e6 && h <= 1e6)
                {
                    return Err("bad panorama size".into());
                }
                let info = PanoInfo {
                    w: w as u32,
                    h: h as u32,
                    vspan_deg: g("vspan_deg"),
                };
                info.check().map_err(|e| e.to_string())?;
                Some(Some(info))
            }
            _ => None,
        };
        if let Some(p) = pano {
            self.pano = p;
        }
        if let Some(x) = num("north_offset_deg", -3600.0, 3600.0) {
            self.north_offset_deg = x.rem_euclid(360.0);
        }
        if let Some(x) = num("level_deg", -30.0, 30.0) {
            self.level_deg = x;
        }
        if let Some(x) = num("tilt_deg", 0.0, 30.0) {
            self.tilt_deg = x;
        }
        if let Some(x) = num("tilt_az_deg", -3600.0, 3600.0) {
            self.tilt_az_deg = x.rem_euclid(360.0);
        }
        if let Some(x) = num("opacity", 0.0, 1.0) {
            self.opacity = x;
        }
        if let Some(x) = num("brightness", 0.0, 2.0) {
            self.brightness = x;
        }
        Ok(())
    }
    pub fn to_json(&self) -> String {
        let pano = match &self.pano {
            Some(p) => format!(
                "{{\"w\":{},\"h\":{},\"vspan_deg\":{}}}",
                p.w, p.h, p.vspan_deg
            ),
            None => "null".into(),
        };
        format!(
            "{{\"north_offset_deg\":{},\"level_deg\":{},\"tilt_deg\":{},\"tilt_az_deg\":{},\"opacity\":{},\"brightness\":{},\"pano\":{}}}",
            self.north_offset_deg, self.level_deg, self.tilt_deg, self.tilt_az_deg, self.opacity, self.brightness, pano
        )
    }
    /// The altitude of the landscape's horizon at an azimuth (degrees).
    pub fn horizon_alt(&self, az_deg: f64) -> f64 {
        self.level_deg + self.tilt_deg * (az_deg - self.tilt_az_deg).to_radians().cos()
    }
}

/// The sky direction `(az, alt)` in degrees (az 0 to 360) of panorama pixel `(x, y)`.
pub fn pano_px_to_altaz(p: &LandscapeParams, pano: &PanoInfo, x: f64, y: f64) -> (f64, f64) {
    let az = (p.north_offset_deg + 360.0 * (x / pano.w as f64 - 0.5)).rem_euclid(360.0);
    let alt_img = pano.vspan_deg * (0.5 - y / pano.h as f64);
    (az, alt_img + p.horizon_alt(az))
}
/// The panorama pixel `(x, y)` that shows the sky direction `(az, alt)` (degrees); `x` is in `[0, w)`, `y` may be outside
/// `[0, h]` where the picture does not reach.
pub fn altaz_to_pano_px(p: &LandscapeParams, pano: &PanoInfo, az: f64, alt: f64) -> (f64, f64) {
    let u = ((az - p.north_offset_deg) / 360.0 + 0.5).rem_euclid(1.0);
    let alt_img = alt - p.horizon_alt(az);
    (
        u * pano.w as f64,
        (0.5 - alt_img / pano.vspan_deg) * pano.h as f64,
    )
}

/// `(alt, az)` in radians (az from north through east) of a direction `(ra, dec)` for a site (the inverse of `altaz_to_eq`).
pub fn eq_to_altaz(ra: f64, dec: f64, lat: f64, lst: f64) -> (f64, f64) {
    let h = lst - ra;
    let alt = (dec.sin() * lat.sin() + dec.cos() * lat.cos() * h.cos())
        .clamp(-1.0, 1.0)
        .asin();
    let az = (-dec.cos() * h.sin()).atan2(dec.sin() * lat.cos() - dec.cos() * lat.sin() * h.cos());
    (alt, az.rem_euclid(2.0 * PI))
}

/// The gentle skyline of the procedural landscape: 0 to about 2.4 degrees, smooth, the same on every machine.
pub fn skyline_alt(az_deg: f64) -> f64 {
    let a = az_deg.to_radians();
    let s =
        0.55 * (3.0 * a + 1.0).sin() + 0.35 * (7.0 * a + 2.0).sin() + 0.2 * (13.0 * a + 0.5).sin();
    1.2 + 1.2 * s / 1.1
}

/// Triangles to draw: `verts` is a triangle list, 8 floats a vertex: `x, y, u, v, r, g, b, a` (u in picture widths, it
/// repeats; v in picture heights; colour 0 to 1). Untextured (procedural) triangles carry their colour and alpha, already
/// tinted for the theme; textured ones take the picture, the theme's tint and `opacity` and `brightness` at draw time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LandscapeDraw {
    pub textured: bool,
    pub verts: Vec<f32>,
    /// the triangles below the landscape's horizon (x, y of three vertices): a tap there is on the ground
    pub ground: Vec<[f32; 6]>,
    pub opacity: f64,
    pub brightness: f64,
}
impl LandscapeDraw {
    pub fn is_empty(&self) -> bool {
        self.verts.is_empty()
    }
    pub fn triangles(&self) -> usize {
        self.verts.len() / 24
    }
    /// Is a screen point on the ground?
    pub fn on_ground(&self, x: f64, y: f64) -> bool {
        let (x, y) = (x as f32, y as f32);
        self.ground.iter().any(|t| point_in_tri(x, y, t))
    }
}
fn point_in_tri(x: f32, y: f32, t: &[f32; 6]) -> bool {
    let d = |ax: f32, ay: f32, bx: f32, by: f32| (x - bx) * (ay - by) - (ax - bx) * (y - by);
    let (d1, d2, d3) = (
        d(t[0], t[1], t[2], t[3]),
        d(t[2], t[3], t[4], t[5]),
        d(t[4], t[5], t[0], t[1]),
    );
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

fn wrap180(d: f64) -> f64 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

/// The azimuth range (unwrapped, degrees) and altitude range (degrees) the view can show: from a grid of screen samples, padded.
/// A view that holds the zenith, the nadir or a pole-wide span gets every azimuth.
fn visible_ranges(scene: &Scene, view: &View, pad: f64) -> ((f64, f64), (f64, f64)) {
    let mut pts = Vec::new();
    for i in 0..=8 {
        for j in 0..=8 {
            let (ra, dec) = view.unproject(view.w * i as f64 / 8.0, view.h * j as f64 / 8.0);
            let (alt, az) = eq_to_altaz(ra, dec, scene.lat, scene.lst);
            pts.push((az.to_degrees(), alt.to_degrees()));
        }
    }
    let c = pts[pts.len() / 2].0;
    let (mut dlo, mut dhi, mut alo, mut ahi) = (0.0f64, 0.0f64, f64::MAX, f64::MIN);
    for &(az, alt) in &pts {
        let d = wrap180(az - c);
        dlo = dlo.min(d);
        dhi = dhi.max(d);
        alo = alo.min(alt);
        ahi = ahi.max(alt);
    }
    let span = (ahi - alo).max(dhi - dlo);
    let p = pad + 0.12 * span;
    let full = ahi > 80.0 || alo < -80.0 || dhi - dlo > 200.0;
    let az = if full {
        (0.0, 360.0)
    } else {
        (c + dlo - p, c + dhi + p)
    };
    let alt = (
        if alo < -80.0 { -90.0 } else { alo - p },
        if ahi > 80.0 { 90.0 } else { ahi + p },
    );
    (az, alt)
}

#[derive(Clone, Copy)]
struct Vert {
    p: Option<(f64, f64)>,
    u: f64,
    v: f64,
    c: [f32; 4],
}

/// The landscape's triangles for a view. Empty when the layer is off.
pub fn build(scene: &Scene, view: &View, theme: &Theme, p: &LandscapeParams) -> LandscapeDraw {
    if !view.layers.landscape || p.opacity <= 0.0 {
        return LandscapeDraw::default();
    }
    let textured = p.pano.is_some();
    // one quad is about 1/16 of the view, from 0.35 to 3 degrees: the mesh follows the curved map within a fraction of a pixel
    let mut step = (view.fov_deg() / 16.0).clamp(0.35, 3.0);
    let (az_r, alt_r) = visible_ranges(scene, view, 2.0 * step);
    // keep the work bounded
    let cells = |s: f64| ((az_r.1 - az_r.0) / s).ceil() * ((alt_r.1 - alt_r.0) / s).ceil();
    while cells(step) > MAX_QUADS as f64 {
        step *= 1.5;
    }
    let k0 = (az_r.0 / step).floor() as i64;
    let k1 = (az_r.1 / step).ceil() as i64;
    let cols: Vec<f64> = (k0..=k1).map(|k| k as f64 * step).collect();
    let with_skyline = alt_r.1 >= -step;
    // rows: picture altitudes for a panorama (anchored at 0 so the horizon is a row), fixed altitudes for the procedural ground
    let rows: Vec<f64> = match &p.pano {
        Some(pi) => {
            let half = pi.vspan_deg / 2.0;
            let (lo, hi) = (
                (alt_r.0 - p.level_deg.abs() - p.tilt_deg.abs() - step).max(-half),
                (alt_r.1 + p.level_deg.abs() + p.tilt_deg.abs() + step).min(half),
            );
            let mut r = vec![lo];
            let mut a = (lo / step).floor() * step + step;
            while a < hi {
                if a > lo {
                    r.push(a);
                }
                a += step;
            }
            r.push(hi);
            r.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            r
        }
        None => {
            // the ground under the skyline: rows every `step` degrees from the skyline (or from the top of the view, when the skyline
            // is out of it) to the bottom of the view, so a quad is never taller than a few times the view's own scale
            let lo = alt_r.0.max(-90.0);
            let mut r = Vec::new();
            let mut a = if with_skyline {
                r.push(0.0); // the skyline row (its altitude depends on the azimuth)
                -step
            } else {
                (alt_r.1.min(0.0) / step).floor() * step
            };
            while a > lo {
                r.push(a);
                a -= step;
            }
            r.push(lo.min(-step));
            r
        }
    };
    if rows.len() < 2 || cols.len() < 2 {
        return LandscapeDraw::default();
    }
    let t = theme;
    let tint = [
        t.landscape_tint[0] as f32 / 255.0,
        t.landscape_tint[1] as f32 / 255.0,
        t.landscape_tint[2] as f32 / 255.0,
    ];
    let ground = [
        t.ground[0] as f32 / 255.0,
        t.ground[1] as f32 / 255.0,
        t.ground[2] as f32 / 255.0,
    ];
    // procedural colour: the ground colour, lighter at the skyline and darker toward the nadir, then tinted for the theme
    let proc_colour = |alt: f64| -> [f32; 4] {
        let k = (1.5 - 1.0 * (-alt / 90.0).clamp(0.0, 1.0)) as f32;
        let c = [
            (ground[0] * k).min(1.0),
            (ground[1] * k).min(1.0),
            (ground[2] * k).min(1.0),
        ];
        let b = p.brightness as f32;
        let c = if t.landscape_mono {
            let l = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
            [tint[0] * l * b, tint[1] * l * b, tint[2] * l * b]
        } else {
            [c[0] * b, c[1] * b, c[2] * b]
        };
        [
            c[0].min(1.0),
            c[1].min(1.0),
            c[2].min(1.0),
            p.opacity as f32,
        ]
    };
    let nr = rows.len();
    let mut grid: Vec<Vert> = Vec::with_capacity(cols.len() * nr);
    for &az in &cols {
        for (r, &row) in rows.iter().enumerate() {
            let (alt, v, c) = match &p.pano {
                Some(pi) => (
                    row + p.horizon_alt(az),
                    pi.vspan_deg / 2.0 / pi.vspan_deg - row / pi.vspan_deg,
                    [1.0, 1.0, 1.0, 1.0],
                ),
                None => {
                    let alt = if r == 0 && with_skyline {
                        skyline_alt(az)
                    } else {
                        row
                    };
                    (alt, 0.0, proc_colour(alt))
                }
            };
            let alt = alt.clamp(-90.0, 90.0);
            let (ra, dec) = altaz_to_eq(alt.to_radians(), az.to_radians(), scene.lat, scene.lst);
            let u = (az - p.north_offset_deg) / 360.0 + 0.5;
            grid.push(Vert {
                p: view.project(ra, dec),
                u,
                v,
                c,
            });
        }
    }
    let mut out = LandscapeDraw {
        textured,
        verts: Vec::new(),
        ground: Vec::new(),
        opacity: p.opacity,
        brightness: p.brightness,
    };
    let margin = 60.0;
    let far = 4.0 * (view.w + view.h);
    for i in 0..cols.len() - 1 {
        for j in 0..nr - 1 {
            let q = [
                grid[i * nr + j],
                grid[(i + 1) * nr + j],
                grid[(i + 1) * nr + j + 1],
                grid[i * nr + j + 1],
            ];
            let Some(pts) = (0..4).map(|k| q[k].p).collect::<Option<Vec<(f64, f64)>>>() else {
                continue;
            };
            let (minx, maxx) = pts
                .iter()
                .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
            let (miny, maxy) = pts
                .iter()
                .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
            if maxx < -margin
                || minx > view.w + margin
                || maxy < -margin
                || miny > view.h + margin
                || maxx - minx > far
                || maxy - miny > far
            {
                continue;
            }
            // below the landscape's horizon: the whole picture row pair is at or under the row 0 (a panorama) or the ground (procedural)
            let is_ground = match &p.pano {
                Some(_) => rows[j + 1] <= 1e-9,
                None => true,
            };
            for tri in [[0usize, 1, 2], [0, 2, 3]] {
                for &k in &tri {
                    out.verts.extend([
                        pts[k].0 as f32,
                        pts[k].1 as f32,
                        q[k].u as f32,
                        q[k].v as f32,
                        q[k].c[0],
                        q[k].c[1],
                        q[k].c[2],
                        q[k].c[3],
                    ]);
                }
                if is_ground {
                    out.ground.push([
                        pts[tri[0]].0 as f32,
                        pts[tri[0]].1 as f32,
                        pts[tri[1]].0 as f32,
                        pts[tri[1]].1 as f32,
                        pts[tri[2]].0 as f32,
                        pts[tri[2]].1 as f32,
                    ]);
                }
            }
        }
    }
    out
}
