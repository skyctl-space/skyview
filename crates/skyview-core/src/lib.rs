//! skyview-core: pure. A scene from a `Pack`, a stereographic `View`, culling, label placement, hit-testing, gestures and
//! themes, producing a `DrawList` that any backend (CPU raster, WebGL2) draws without knowing any astronomy.
use serde::Deserialize;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::fmt::Write as _;
use packfmt::objects::ObjectRec;
use packfmt::SkyData;

pub mod gesture;
pub mod pack;
pub mod packfmt;
pub mod search;
pub mod theme;
pub use pack::{BinPack, Pack, StarRec, SyntheticPack};
pub use theme::Theme;

pub const BODY_ID_BASE: u32 = 1_000_000;
/// ids of deep-sky objects (index in `Scene::objects`) and constellation labels
pub const DSO_ID_BASE: u32 = 2_000_000;
pub const CON_ID_BASE: u32 = 3_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct ConLabel {
    pub abbr: String,
    pub name: String,
    pub ra: f64,
    pub dec: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Body {
    pub id: u32,
    pub name: String,
    /// "moon", "planet" or "sun"
    pub kind: String,
    pub ra_deg: f64,
    pub dec_deg: f64,
    /// apparent diameter in degrees (Moon about 0.52, Jupiter 0.0137)
    pub size_deg: f64,
    /// lit fraction 0..1 (the Moon)
    #[serde(default = "one")]
    pub phase: f64,
}
fn one() -> f64 {
    1.0
}

pub struct Scene {
    /// brightest first
    pub ids: Vec<u32>,
    pub ra: Vec<f64>,
    pub dec: Vec<f64>,
    pub mag: Vec<f64>,
    pub class: Vec<u8>,
    pub names: Vec<Option<String>>,
    sin_dec: Vec<f64>,
    cos_dec: Vec<f64>,
    id_index: HashMap<u32, usize>,
    pub segs: Vec<(usize, usize)>,
    pub label_stars: Vec<usize>,
    pub bodies: Vec<Body>,
    /// deep-sky objects, brightest first (ra/dec in degrees)
    pub objects: Vec<ObjectRec>,
    /// constellation figure polylines and boundary polygons, (ra, dec) in radians
    pub polylines: Vec<Vec<(f64, f64)>>,
    pub boundaries: Vec<Vec<(f64, f64)>>,
    pub con_labels: Vec<ConLabel>,
    pub lat: f64,
    pub lst: f64,
}

impl Scene {
    pub fn from_pack(p: &dyn Pack) -> Scene {
        let mut s = p.stars();
        s.sort_by(|a, b| a.mag.partial_cmp(&b.mag).unwrap().then(a.id.cmp(&b.id)));
        let id_index: HashMap<u32, usize> = s.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
        let segs = p
            .segments()
            .into_iter()
            .filter_map(|(a, b)| Some((*id_index.get(&a)?, *id_index.get(&b)?)))
            .collect();
        let label_stars = (0..s.len()).filter(|&i| s[i].name.is_some()).collect();
        Scene {
            sin_dec: s.iter().map(|r| r.dec.sin()).collect(),
            cos_dec: s.iter().map(|r| r.dec.cos()).collect(),
            ids: s.iter().map(|r| r.id).collect(),
            ra: s.iter().map(|r| r.ra).collect(),
            dec: s.iter().map(|r| r.dec).collect(),
            mag: s.iter().map(|r| r.mag).collect(),
            class: s.iter().map(|r| r.class).collect(),
            names: s.iter().map(|r| r.name.clone()).collect(),
            id_index,
            segs,
            label_stars,
            bodies: vec![],
            objects: vec![],
            polylines: vec![],
            boundaries: vec![],
            con_labels: vec![],
            lat: 45f64.to_radians(),
            lst: 0.0,
        }
    }
    /// A scene from a loaded pack: stars and their names, objects, constellation figures, boundaries and names.
    pub fn from_sky(sky: &SkyData) -> Scene {
        let mut sc = Scene::from_pack(sky);
        let rad = |p: &(f64, f64)| (p.0.to_radians(), p.1.to_radians());
        sc.objects = sky.objects.clone();
        for c in &sky.constellations {
            sc.polylines.extend(c.lines.iter().map(|l| l.iter().map(rad).collect()));
            sc.boundaries.extend(c.bounds.iter().map(|l| l.iter().map(rad).collect()));
            let (ra, dec) = rad(&c.label);
            sc.con_labels.push(ConLabel { abbr: c.abbr.clone(), name: c.name.clone(), ra, dec });
        }
        sc
    }
    pub fn synthetic() -> Scene {
        Scene::from_pack(&SyntheticPack::default())
    }
    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.id_index.get(&id).copied()
    }
    pub fn len(&self) -> usize {
        self.ra.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ra.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Layers {
    pub stars: bool,
    pub constellations: bool,
    pub labels: bool,
    pub grid: bool,
    pub horizon: bool,
    pub fov: bool,
    pub crosshair: bool,
    pub bodies: bool,
    pub objects: bool,
    pub boundaries: bool,
}
impl Default for Layers {
    fn default() -> Self {
        Layers {
            stars: true,
            constellations: true,
            labels: true,
            grid: false,
            horizon: true,
            fov: true,
            crosshair: true,
            bodies: true,
            objects: true,
            boundaries: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct View {
    pub ra0: f64,
    pub dec0: f64,
    /// pixels per unit of the stereographic plane
    pub scale: f64,
    pub w: f64,
    pub h: f64,
    pub fov_w_deg: f64,
    pub fov_h_deg: f64,
    pub fov_rot_deg: f64,
    pub mag_limit: Option<f64>,
    pub layers: Layers,
    /// the mount position (radians), None hides the crosshair and anchors the FOV rectangle to nothing
    pub mount: Option<(f64, f64)>,
    pub selected: Option<u32>,
}

impl View {
    pub fn new(w: f64, h: f64) -> View {
        let mut v = View {
            ra0: 1.0,
            dec0: 0.3,
            scale: 1.0,
            w,
            h,
            fov_w_deg: 1.0,
            fov_h_deg: 0.6,
            fov_rot_deg: 0.0,
            mag_limit: None,
            layers: Layers::default(),
            mount: Some((1.0, 0.3)),
            selected: None,
        };
        v.set_fov_deg(60.0);
        v
    }
    pub fn set_fov_deg(&mut self, fov: f64) {
        self.scale = self.w / 2.0 / (2.0 * (fov.to_radians() / 4.0).tan());
    }
    pub fn fov_deg(&self) -> f64 {
        4.0 * (self.w / 2.0 / self.scale / 2.0).atan().to_degrees()
    }
    pub fn effective_mag_limit(&self) -> f64 {
        self.mag_limit
            .unwrap_or_else(|| (6.5 + 2.0 * (60.0 / self.fov_deg()).log2()).clamp(3.0, 8.5))
    }
    /// East is to the left, as on a sky chart.
    pub fn project(&self, ra: f64, dec: f64) -> Option<(f64, f64)> {
        self.project_sc(ra, dec.sin(), dec.cos())
            .map(|p| (p.0, p.1))
    }
    /// (x, y, local scale factor k)
    #[inline]
    fn project_sc(&self, ra: f64, sd: f64, cd: f64) -> Option<(f64, f64, f64)> {
        let (sd0, cd0) = self.dec0.sin_cos();
        let dra = ra - self.ra0;
        let den = 1.0 + sd0 * sd + cd0 * cd * dra.cos();
        if den < 1e-3 {
            return None;
        }
        let k = 2.0 / den;
        Some((
            self.w / 2.0 - self.scale * k * cd * dra.sin(),
            self.h / 2.0 - self.scale * k * (cd0 * sd - sd0 * cd * dra.cos()),
            k,
        ))
    }
    pub fn unproject(&self, sx: f64, sy: f64) -> (f64, f64) {
        let x = (self.w / 2.0 - sx) / self.scale;
        let y = (self.h / 2.0 - sy) / self.scale;
        let rho = x.hypot(y);
        if rho < 1e-12 {
            return (self.ra0, self.dec0);
        }
        let c = 2.0 * (rho / 2.0).atan();
        let (sd0, cd0) = self.dec0.sin_cos();
        let dec = (c.cos() * sd0 + y * c.sin() * cd0 / rho)
            .clamp(-1.0, 1.0)
            .asin();
        let ra = self.ra0 + (x * c.sin()).atan2(rho * cd0 * c.cos() - y * sd0 * c.sin());
        (ra.rem_euclid(2.0 * PI), dec)
    }
    pub fn pan_px(&mut self, dx: f64, dy: f64) {
        let (ra, dec) = self.unproject(self.w / 2.0 - dx, self.h / 2.0 - dy);
        self.ra0 = ra;
        self.dec0 = dec.clamp(-1.55, 1.55);
    }
    /// Exact drag: move the view so that the sky point `anchor` appears at (tx, ty).
    pub fn drag_to(&mut self, anchor: (f64, f64), tx: f64, ty: f64) {
        for _ in 0..8 {
            let Some((qx, qy)) = self.project(anchor.0, anchor.1) else {
                return;
            };
            if (tx - qx).abs() < 1e-4 && (ty - qy).abs() < 1e-4 {
                return;
            }
            self.pan_px(tx - qx, ty - qy);
        }
    }
    /// Wheel or pinch: the sky point under (sx, sy) stays under it.
    pub fn zoom_at(&mut self, factor: f64, sx: f64, sy: f64) {
        let (ra, dec) = self.unproject(sx, sy);
        let fov = (self.fov_deg() / factor).clamp(0.2, 170.0);
        self.set_fov_deg(fov);
        self.drag_to((ra, dec), sx, sy);
    }
    pub fn resize(&mut self, w: f64, h: f64) {
        let f = self.fov_deg();
        self.w = w;
        self.h = h;
        self.set_fov_deg(f);
    }
    /// Corners of the FOV rectangle on the sky around `centre` (position angle in degrees, north through east).
    pub fn fov_corners_sky(&self, centre: (f64, f64)) -> [(f64, f64); 4] {
        let (hw, hh) = (
            self.fov_w_deg.to_radians() / 2.0,
            self.fov_h_deg.to_radians() / 2.0,
        );
        let (s, c) = self.fov_rot_deg.to_radians().sin_cos();
        let mut out = [(0.0, 0.0); 4];
        for (i, (px, py)) in [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
            .iter()
            .enumerate()
        {
            out[i] = tangent_to_sky(centre, px * c + py * s, -px * s + py * c);
        }
        out
    }
}

pub fn ang_sep(ra1: f64, d1: f64, ra2: f64, d2: f64) -> f64 {
    (d1.sin() * d2.sin() + d1.cos() * d2.cos() * (ra1 - ra2).cos())
        .clamp(-1.0, 1.0)
        .acos()
}

/// Gnomonic inverse at `centre` for an offset (east, north) in radians.
pub fn tangent_to_sky(centre: (f64, f64), east: f64, north: f64) -> (f64, f64) {
    let rho = east.hypot(north);
    if rho < 1e-15 {
        return centre;
    }
    let c = rho.atan();
    let (sd, cd) = centre.1.sin_cos();
    let dec = (c.cos() * sd + north * c.sin() * cd / rho)
        .clamp(-1.0, 1.0)
        .asin();
    let ra = centre.0 + (east * c.sin()).atan2(rho * cd * c.cos() - north * sd * c.sin());
    (ra.rem_euclid(2.0 * PI), dec)
}

#[derive(Clone, Debug, PartialEq)]
pub struct StarDraw {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub a: f64,
    pub class: u8,
}
#[derive(Clone, Debug, PartialEq)]
pub struct LabelDraw {
    pub id: u32,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct BodyDraw {
    pub id: u32,
    pub name: String,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub phase: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjDraw {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    /// semi-axes in px and the rotation of the major axis on screen, radians
    pub rx: f64,
    pub ry: f64,
    pub rot: f64,
    pub kind: u8,
}

/// Everything a backend needs, theme included. Backends hold no sky knowledge.
#[derive(Clone, Debug, Default)]
pub struct DrawList {
    pub w: f64,
    pub h: f64,
    pub theme: Theme,
    /// faint first, so bright stars are drawn on top
    pub stars: Vec<StarDraw>,
    pub lines: Vec<[f64; 4]>,
    pub labels: Vec<LabelDraw>,
    pub grid: Vec<Vec<[f64; 2]>>,
    pub fov: Vec<[f64; 2]>,
    pub crosshair: Option<[f64; 2]>,
    pub horizon: Vec<Vec<[f64; 2]>>,
    pub bodies: Vec<BodyDraw>,
    pub objects: Vec<ObjDraw>,
    pub boundaries: Vec<Vec<[f64; 2]>>,
    /// x, y, radius of the selection ring
    pub selection: Option<[f64; 3]>,
    pub culled: usize,
}

/// Text measurement: (text, font px) -> width px. The browser passes `measureText`, the CPU raster passes the font's metrics.
pub type TextWidth<'a> = &'a dyn Fn(&str, f64) -> f64;

fn q(v: f64) -> f64 {
    (v * 16.0).round() / 16.0
}
pub fn star_size(mag: f64, density: f64) -> (f64, f64) {
    (
        (0.7 + (6.5 - mag) * 0.5).clamp(0.7, 5.5) * density,
        (0.45 + (6.5 - mag) * 0.15).clamp(0.3, 1.0),
    )
}

fn polyline_break(
    pts: impl Iterator<Item = Option<(f64, f64)>>,
    view: &View,
    out: &mut Vec<Vec<[f64; 2]>>,
) {
    let mut cur: Vec<[f64; 2]> = Vec::new();
    for p in pts {
        match p {
            Some((x, y)) if x.abs() < 20.0 * view.w && y.abs() < 20.0 * view.h => {
                cur.push([q(x), q(y)])
            }
            _ => {
                if cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
            }
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
}

pub fn build_draw_list(
    scene: &Scene,
    view: &View,
    theme: &Theme,
    text_width: TextWidth,
) -> DrawList {
    let mut dl = DrawList {
        w: view.w,
        h: view.h,
        theme: theme.clone(),
        ..Default::default()
    };
    let (lim, margin, dens) = (view.effective_mag_limit(), 8.0, theme.density);
    let font_px = theme.font_px * dens;
    let mut pos: Vec<Option<(f64, f64)>> = vec![None; scene.len()];
    if view.layers.stars {
        for i in (0..scene.len()).rev() {
            if scene.mag[i] > lim {
                dl.culled += 1;
                continue;
            }
            match view.project_sc(scene.ra[i], scene.sin_dec[i], scene.cos_dec[i]) {
                Some((x, y, _))
                    if x >= -margin
                        && y >= -margin
                        && x <= view.w + margin
                        && y <= view.h + margin =>
                {
                    let (x, y) = (q(x), q(y));
                    pos[i] = Some((x, y));
                    let (r, a) = star_size(scene.mag[i], dens);
                    dl.stars.push(StarDraw {
                        id: scene.ids[i],
                        x,
                        y,
                        r,
                        a,
                        class: scene.class[i],
                    });
                }
                _ => dl.culled += 1,
            }
        }
    }
    if view.layers.constellations {
        let inside = |p: (f64, f64)| {
            p.0 > -view.w && p.0 < 2.0 * view.w && p.1 > -view.h && p.1 < 2.0 * view.h
        };
        for &(a, b) in &scene.segs {
            if let (Some(pa), Some(pb)) = (
                view.project(scene.ra[a], scene.dec[a]),
                view.project(scene.ra[b], scene.dec[b]),
            ) {
                if inside(pa) && inside(pb) {
                    dl.lines.push([q(pa.0), q(pa.1), q(pb.0), q(pb.1)]);
                }
            }
        }
    }
    if view.layers.constellations {
        for pl in &scene.polylines {
            for w in pl.windows(2) {
                if let (Some(a), Some(b)) = (view.project(w[0].0, w[0].1), view.project(w[1].0, w[1].1)) {
                    if a.0.abs() < 20.0 * view.w && a.1.abs() < 20.0 * view.h && b.0.abs() < 20.0 * view.w && b.1.abs() < 20.0 * view.h {
                        dl.lines.push([q(a.0), q(a.1), q(b.0), q(b.1)]);
                    }
                }
            }
        }
    }
    if view.layers.boundaries {
        for poly in &scene.boundaries {
            let n = poly.len();
            polyline_break(
                (0..=n).map(|i| view.project(poly[i % n].0, poly[i % n].1)),
                view,
                &mut dl.boundaries,
            );
        }
    }
    if view.layers.grid {
        for h in 0..24 {
            let ra = h as f64 * 15f64.to_radians();
            polyline_break(
                (-80..=80)
                    .step_by(4)
                    .map(|d| view.project(ra, (d as f64).to_radians())),
                view,
                &mut dl.grid,
            );
        }
        for d in (-75..=75).step_by(15) {
            let dec = (d as f64).to_radians();
            polyline_break(
                (0..=180).map(|k| view.project(k as f64 * 2f64.to_radians(), dec)),
                view,
                &mut dl.grid,
            );
        }
    }
    // bodies
    if view.layers.bodies {
        for b in &scene.bodies {
            let (ra, dec) = (b.ra_deg.to_radians(), b.dec_deg.to_radians());
            if let Some((x, y, k)) = view.project_sc(ra, dec.sin(), dec.cos()) {
                if x >= -20.0 && y >= -20.0 && x <= view.w + 20.0 && y <= view.h + 20.0 {
                    let r = (b.size_deg.to_radians() / 2.0 * view.scale * k).max(3.5 * dens);
                    dl.bodies.push(BodyDraw {
                        id: BODY_ID_BASE + b.id,
                        name: b.name.clone(),
                        kind: b.kind.clone(),
                        x: q(x),
                        y: q(y),
                        r: q(r),
                        phase: b.phase,
                    });
                }
            }
        }
    }
    // deep-sky objects: an ellipse of the catalogued size (at least 3 px), brightest first, at most 600
    if view.layers.objects {
        let obj_lim = lim + 3.0;
        let mut n = 0;
        for (i, o) in scene.objects.iter().enumerate() {
            let mag = o.mag.unwrap_or(99.0);
            let (ra, dec) = (o.ra_deg.to_radians(), o.dec_deg.to_radians());
            let Some((x, y, k)) = view.project_sc(ra, dec.sin(), dec.cos()) else { continue };
            if x < -40.0 || y < -40.0 || x > view.w + 40.0 || y > view.h + 40.0 {
                continue;
            }
            let major = (o.major_arcmin.unwrap_or(0.0) / 60.0).to_radians() / 2.0 * view.scale * k;
            let minor = o.minor_arcmin.map_or(major, |m| (m / 60.0).to_radians() / 2.0 * view.scale * k);
            if mag > obj_lim && major < 6.0 {
                continue;
            }
            let (rx, ry) = (major.max(3.0 * dens), minor.max(3.0 * dens * 0.6).min(major.max(3.0 * dens)));
            let pa = o.pa_deg.unwrap_or(0.0).to_radians();
            dl.objects.push(ObjDraw { id: DSO_ID_BASE + i as u32, x: q(x), y: q(y), rx: q(rx), ry: q(ry), rot: (-pa.cos()).atan2(-pa.sin()), kind: o.kind });
            n += 1;
            if n >= 600 {
                break;
            }
        }
    }
    // labels: bodies first, then the named stars brightest first; four places around the object, first free one wins
    if view.layers.labels {
        let mut placed: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut cands: Vec<(u32, String, f64, f64, f64)> = dl
            .bodies
            .iter()
            .map(|b| (b.id, b.name.clone(), b.x, b.y, b.r))
            .collect();
        for &i in &scene.label_stars {
            if let (Some((x, y)), Some(n)) = (pos[i], &scene.names[i]) {
                cands.push((
                    scene.ids[i],
                    n.clone(),
                    x,
                    y,
                    star_size(scene.mag[i], dens).0,
                ));
            }
        }
        if view.layers.objects {
            for o in &dl.objects {
                let i = (o.id - DSO_ID_BASE) as usize;
                let ob = &scene.objects[i];
                let messier = ob.names.iter().any(|n| n.starts_with("M "));
                if messier || ob.mag.is_some_and(|m| m <= lim - 0.5) || o.rx > 12.0 {
                    cands.push((o.id, scene.object_label(i), o.x, o.y, o.rx));
                }
            }
        }
        if view.fov_deg() >= 12.0 {
            for (i, c) in scene.con_labels.iter().enumerate() {
                if let Some((x, y)) = view.project(c.ra, c.dec) {
                    cands.push((CON_ID_BASE + i as u32, c.name.clone(), x, y, 0.0));
                }
            }
        }
        for (id, text, x, y, r) in cands {
            let (w, h) = (text_width(&text, font_px), font_px);
            let off = r + 3.0;
            for (cx, cy) in [
                (x + off, y - h - 1.0),
                (x + off, y + 2.0),
                (x - off - w, y - h - 1.0),
                (x - off - w, y + 2.0),
            ] {
                let (cx, cy) = (cx.round(), cy.round());
                if cx < 0.0 || cy < 0.0 || cx + w > view.w || cy + h > view.h {
                    continue;
                }
                if placed.iter().any(|p| {
                    cx < p.0 + p.2 + 2.0
                        && p.0 < cx + w + 2.0
                        && cy < p.1 + p.3 + 2.0
                        && p.1 < cy + h + 2.0
                }) {
                    continue;
                }
                placed.push((cx, cy, w, h));
                dl.labels.push(LabelDraw {
                    id,
                    text,
                    x: cx,
                    y: cy,
                    w,
                    h,
                });
                break;
            }
        }
    }
    if let Some(m) = view.mount {
        if view.layers.fov {
            let c = view.fov_corners_sky(m);
            for s in 0..4 {
                let (a, b) = (c[s], c[(s + 1) % 4]);
                let mut dra = b.0 - a.0;
                if dra > PI {
                    dra -= 2.0 * PI
                } else if dra < -PI {
                    dra += 2.0 * PI
                }
                for k in 0..8 {
                    let t = k as f64 / 8.0;
                    if let Some((x, y)) = view.project(a.0 + dra * t, a.1 + (b.1 - a.1) * t) {
                        dl.fov.push([q(x), q(y)]);
                    }
                }
            }
        }
        if view.layers.crosshair {
            if let Some((x, y)) = view.project(m.0, m.1) {
                dl.crosshair = Some([q(x), q(y)]);
            }
        }
    }
    if view.layers.horizon {
        let (sp, cp) = scene.lat.sin_cos();
        polyline_break(
            (0..=180).map(|k| {
                let az = (k as f64 * 2.0).to_radians();
                let dec = (cp * az.cos()).clamp(-1.0, 1.0).asin();
                let hh = (-az.sin()).atan2(-az.cos() * sp);
                view.project((scene.lst - hh).rem_euclid(2.0 * PI), dec)
            }),
            view,
            &mut dl.horizon,
        );
    }
    if let Some(id) = view.selected {
        let p = dl
            .bodies
            .iter()
            .find(|b| b.id == id)
            .map(|b| (b.x, b.y, b.r))
            .or_else(|| dl.objects.iter().find(|o| o.id == id).map(|o| (o.x, o.y, o.rx)))
            .or_else(|| {
                dl.stars
                    .iter()
                    .find(|s| s.id == id)
                    .map(|s| (s.x, s.y, s.r))
            });
        if let Some((x, y, r)) = p {
            dl.selection = Some([x, y, r + 6.0 * dens]);
        }
    }
    dl
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub id: u32,
    pub is_body: bool,
    pub ra: f64,
    pub dec: f64,
    pub dist_px: f64,
}

/// The one output the real feature needs: the nearest drawn object to a tap and its RA/Dec (for a Go to). Bodies win over stars.
pub fn hit_test(scene: &Scene, dl: &DrawList, x: f64, y: f64, radius_px: f64) -> Option<Hit> {
    let radius_px = radius_px * dl.theme.density;
    let mut best: Option<(f64, u32, bool)> = None;
    for b in &dl.bodies {
        let d = (b.x - x).hypot(b.y - y);
        if d <= radius_px.max(b.r) && best.is_none_or(|p| d < p.0) {
            best = Some((d, b.id, true));
        }
    }
    if best.is_none() {
        let mut obj: Option<(f64, u32)> = None;
        for o in &dl.objects {
            let d = (o.x - x).hypot(o.y - y);
            if d <= radius_px.max(o.rx) && obj.is_none_or(|b| d < b.0) {
                obj = Some((d, o.id));
            }
        }
        let mut star: Option<(f64, u32)> = None;
        for s in &dl.stars {
            let d = (s.x - x).hypot(s.y - y);
            if d <= radius_px && star.is_none_or(|b| d < b.0 || (d == b.0 && s.id < b.1)) {
                star = Some((d, s.id));
            }
        }
        // a star right under the finger wins over the object behind it
        best = match (star, obj) {
            (Some(s), Some(o)) => Some(if s.0 < o.0 + 6.0 { (s.0, s.1, false) } else { (o.0, o.1, false) }),
            (Some(s), None) => Some((s.0, s.1, false)),
            (None, Some(o)) => Some((o.0, o.1, false)),
            (None, None) => None,
        };
    }
    best.and_then(|(d, id, is_body)| {
        if is_body {
            let b = scene.bodies.iter().find(|b| BODY_ID_BASE + b.id == id)?;
            Some(Hit {
                id,
                is_body,
                ra: b.ra_deg.to_radians(),
                dec: b.dec_deg.to_radians(),
                dist_px: d,
            })
        } else {
            if id >= DSO_ID_BASE {
                let o = scene.objects.get((id - DSO_ID_BASE) as usize)?;
                return Some(Hit { id, is_body, ra: o.ra_deg.to_radians(), dec: o.dec_deg.to_radians(), dist_px: d });
            }
            let i = scene.index_of(id)?;
            Some(Hit {
                id,
                is_body,
                ra: scene.ra[i],
                dec: scene.dec[i],
                dist_px: d,
            })
        }
    })
}

impl DrawList {
    /// Deterministic JSON of what is drawn: the "state export" a test or an accessible list reads.
    pub fn to_json(&self) -> String {
        let mut s = String::new();
        let _ = write!(
            s,
            "{{\"w\":{},\"h\":{},\"theme\":\"{}\",\"culled\":{},\"stars\":[",
            self.w, self.h, self.theme.name, self.culled
        );
        for (i, t) in self.stars.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(
                s,
                "[{},{:.2},{:.2},{:.2},{:.2},{}]",
                t.id, t.x, t.y, t.r, t.a, t.class
            );
        }
        s.push_str("],\"lines\":[");
        for (i, l) in self.lines.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "[{:.2},{:.2},{:.2},{:.2}]", l[0], l[1], l[2], l[3]);
        }
        s.push_str("],\"labels\":[");
        for (i, l) in self.labels.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(
                s,
                "{{\"id\":{},\"text\":\"{}\",\"x\":{},\"y\":{},\"w\":{:.2},\"h\":{:.2}}}",
                l.id, l.text, l.x, l.y, l.w, l.h
            );
        }
        s.push_str("],\"bodies\":[");
        for (i, b) in self.bodies.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(
                s,
                "{{\"id\":{},\"name\":\"{}\",\"x\":{:.2},\"y\":{:.2},\"r\":{:.2}}}",
                b.id, b.name, b.x, b.y, b.r
            );
        }
        s.push_str("],\"fov\":[");
        for (i, p) in self.fov.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "[{:.2},{:.2}]", p[0], p[1]);
        }
        s.push_str("],\"crosshair\":");
        match self.crosshair {
            Some(c) => {
                let _ = write!(s, "[{:.2},{:.2}]", c[0], c[1]);
            }
            None => s.push_str("null"),
        }
        s.push_str(",\"selection\":");
        match self.selection {
            Some(c) => {
                let _ = write!(s, "[{:.2},{:.2},{:.2}]", c[0], c[1], c[2]);
            }
            None => s.push_str("null"),
        }
        if !self.objects.is_empty() {
            s.push_str(",\"objects\":[");
            for (i, o) in self.objects.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                let _ = write!(s, "[{},{:.2},{:.2},{:.2},{:.2}]", o.id, o.x, o.y, o.rx, o.ry);
            }
            s.push(']');
        }
        if !self.boundaries.is_empty() {
            let _ = write!(s, ",\"boundary_pieces\":{}", self.boundaries.len());
        }
        let _ = write!(
            s,
            ",\"horizon_pieces\":{},\"grid_pieces\":{}}}",
            self.horizon.len(),
            self.grid.len()
        );
        s
    }
}
