//! The imagery layer, geometry only (the pure core never decodes a picture): where each cutout sits on the screen, how visible it
//! is, which ones to draw, and whether a tap is on one. A cutout is placed by its WCS (`packfmt::images::Wcs`: centre, scale,
//! rotation, gnomonic projection) into the view's projection: its corners and an 8 x 8 mesh of points are projected exactly, and a
//! backend draws the mesh as textured quads, so the picture is at its true position, size and orientation at any field of view.
use crate::packfmt::images::Wcs;
use crate::{Scene, View, DSO_ID_BASE};

/// Mesh cells on each side. The mesh is exact at its vertices; the error inside a cell (the gnomonic image against the view's
/// stereographic projection) is about `theta^2 / 4` of the cell, far below a pixel for a field of 60 arc-minutes.
pub const MESH: usize = 8;
/// A picture fades in when it is this many screen pixels across (alpha 0 below) and is fully there at `FADE_FULL_PX`. At the
/// whole-sky view a 20 arc-minute cutout is a fraction of a pixel, so nothing clutters it; at 5 degrees on a phone it begins.
pub const FADE_FROM_PX: f64 = 32.0;
pub const FADE_FULL_PX: f64 = 96.0;
/// Below this alpha a picture is not drawn and cannot be hit.
pub const MIN_ALPHA: f64 = 0.01;

/// How a cutout is shaded (the same arithmetic in the CPU backend and in the GL shader, so the goldens speak for both):
/// the picture's own sky background is subtracted (`black`, a low percentile of its values), an asinh stretch lifts the faint
/// nebulosity, the host's contrast and brightness follow, and the edges fade out over `FEATHER` of the width so no border shows.
/// The picture is then added to the sky with the screen blend (black adds nothing), never painted over it.
pub const ASINH_K: f64 = 4.0;
pub const FEATHER: f64 = 0.15;
/// The percentile of the picture's values taken as its sky background.
pub const BLACK_PERCENTILE: f64 = 0.2;

/// The black level (0 to 1) of a grey picture: its `BLACK_PERCENTILE` value. The browser host computes the same on a small copy
/// of the decoded picture (`blackLevel` in sky-view.js).
pub fn black_level(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut h = [0usize; 256];
    for &v in data {
        h[v as usize] += 1;
    }
    let want = (data.len() as f64 * BLACK_PERCENTILE) as usize;
    let mut n = 0;
    for (v, c) in h.iter().enumerate() {
        n += c;
        if n > want {
            return v as f64 / 255.0;
        }
    }
    1.0
}
/// A picture value `g` (0 to 1) as a brightness (0 to 1) given its `black` level and the host's contrast and brightness.
pub fn shade(g: f64, black: f64, contrast: f64, brightness: f64) -> f64 {
    let x = ((g - black) / (1.0 - black).max(1e-6)).max(0.0);
    let s = (ASINH_K * x).asinh() / ASINH_K.asinh();
    // the contrast scales the stretched value and the brightness is added where there is any picture (ramped in over the first eighth
    // of the range), so the background stays black whatever the controls say
    (s * contrast + brightness * (8.0 * s).min(1.0)).clamp(0.0, 1.0)
}
/// The edge fade (0 to 1) at the picture coordinates (u, v): a cosine ramp over `FEATHER` of the width, 0 on the border.
pub fn edge(u: f64, v: f64) -> f64 {
    let r = |t: f64| {
        let d = (t.min(1.0 - t) / FEATHER).clamp(0.0, 1.0);
        0.5 - 0.5 * (std::f64::consts::PI * d).cos()
    };
    r(u) * r(v)
}

/// What the pack says about one picture; the pixels stay with the host.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageInfo {
    pub names: Vec<String>,
    pub wcs: Wcs,
    /// index in `Scene::objects` of the object the picture shows
    pub object: Option<usize>,
}

/// The imagery controls (state in). The layer `imagery` switches the whole layer.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageryParams {
    /// 0 to 1: how opaque a picture is where it is fully visible
    pub opacity: f64,
    /// added to the picture's value (-1 to 1), after the contrast
    pub brightness: f64,
    /// the picture's value is `(v - 0.5) * contrast + 0.5` (0 to 4)
    pub contrast: f64,
    /// draw only the pictures of the selected object and the one under the mount
    pub framing_only: bool,
}
impl Default for ImageryParams {
    fn default() -> Self {
        ImageryParams {
            opacity: 0.9,
            brightness: 0.0,
            contrast: 1.0,
            framing_only: false,
        }
    }
}
impl ImageryParams {
    /// Merge a JSON object (`{"opacity": 0.5}`): known keys replace, unknown keys and values of the wrong type are ignored,
    /// numbers are clamped into their range.
    pub fn merge_json(&mut self, s: &str) -> Result<(), String> {
        let v: serde_json::Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let o = v.as_object().ok_or("imagery must be an object")?;
        let num = |k: &str, lo: f64, hi: f64| {
            o.get(k)
                .and_then(|x| x.as_f64())
                .filter(|x| x.is_finite())
                .map(|x| x.clamp(lo, hi))
        };
        if let Some(x) = num("opacity", 0.0, 1.0) {
            self.opacity = x;
        }
        if let Some(x) = num("brightness", -1.0, 1.0) {
            self.brightness = x;
        }
        if let Some(x) = num("contrast", 0.0, 4.0) {
            self.contrast = x;
        }
        if let Some(b) = o.get("framing_only").and_then(|x| x.as_bool()) {
            self.framing_only = b;
        }
        Ok(())
    }
    pub fn to_json(&self) -> String {
        format!(
            "{{\"opacity\":{},\"brightness\":{},\"contrast\":{},\"framing_only\":{}}}",
            self.opacity, self.brightness, self.contrast, self.framing_only
        )
    }
}

/// One picture to draw: its mesh on the screen. Vertex `(i, j)` (`i` along x, `j` along y, `0..=n`) is at `pts[j * (n + 1) + i]`
/// and shows the picture's pixel `(i / n * w_px, j / n * h_px)`; the top-left corner of the picture is `(0, 0)`.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageDraw {
    /// index in `Scene::images`
    pub index: u32,
    pub name: String,
    pub n: u8,
    pub w_px: u16,
    pub h_px: u16,
    pub pts: Vec<[f64; 2]>,
    /// the fade-in times the opacity
    pub alpha: f64,
    pub brightness: f64,
    pub contrast: f64,
}

fn q(v: f64) -> f64 {
    (v * 16.0).round() / 16.0
}
pub fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// The visibility of a picture that is `side_px` screen pixels across.
pub fn fade(side_px: f64) -> f64 {
    smoothstep((side_px - FADE_FROM_PX) / (FADE_FULL_PX - FADE_FROM_PX))
}

/// The mesh of `wcs` on the screen of `view`, or `None` when a vertex cannot be projected (the picture is on the far side).
pub fn mesh(wcs: &Wcs, view: &View) -> Option<Vec<[f64; 2]>> {
    let (w, h) = (wcs.width as f64, wcs.height as f64);
    let mut pts = Vec::with_capacity((MESH + 1) * (MESH + 1));
    for j in 0..=MESH {
        for i in 0..=MESH {
            let (ra, dec) =
                wcs.pixel_to_sky(i as f64 / MESH as f64 * w, j as f64 / MESH as f64 * h);
            let (x, y) = view.project(ra.to_radians(), dec.to_radians())?;
            if !(x.is_finite() && y.is_finite()) || x.abs() > 1e6 || y.abs() > 1e6 {
                return None;
            }
            pts.push([q(x), q(y)]);
        }
    }
    Some(pts)
}

/// The longer side of the picture on the screen, in pixels (from the mesh's bounding box).
pub fn side_px(pts: &[[f64; 2]]) -> f64 {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in pts {
        x0 = x0.min(p[0]);
        x1 = x1.max(p[0]);
        y0 = y0.min(p[1]);
        y1 = y1.max(p[1]);
    }
    (x1 - x0).max(y1 - y0)
}

fn overlaps_screen(pts: &[[f64; 2]], view: &View) -> bool {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in pts {
        x0 = x0.min(p[0]);
        x1 = x1.max(p[0]);
        y0 = y0.min(p[1]);
        y1 = y1.max(p[1]);
    }
    x1 >= 0.0 && y1 >= 0.0 && x0 <= view.w && y0 <= view.h
}

/// Is the sky point inside the picture (its pixel rectangle)?
fn contains(wcs: &Wcs, ra_deg: f64, dec_deg: f64) -> bool {
    wcs.sky_to_pixel(ra_deg, dec_deg)
        .is_some_and(|(x, y)| x >= 0.0 && y >= 0.0 && x < wcs.width as f64 && y < wcs.height as f64)
}

/// The pictures to draw, in drawing order: the larger fields first, so a small cutout lies on the wide one. Deterministic.
pub fn build(scene: &Scene, view: &View, params: &ImageryParams) -> Vec<ImageDraw> {
    if !view.layers.imagery {
        return Vec::new();
    }
    let mut out: Vec<(f64, ImageDraw)> = Vec::new();
    for (i, im) in scene.images.iter().enumerate() {
        if params.framing_only {
            let selected = im
                .object
                .is_some_and(|o| view.selected == Some(DSO_ID_BASE + o as u32));
            let under_mount = view
                .mount
                .is_some_and(|m| contains(&im.wcs, m.0.to_degrees(), m.1.to_degrees()));
            if !selected && !under_mount {
                continue;
            }
        }
        let Some(pts) = mesh(&im.wcs, view) else {
            continue;
        };
        if !overlaps_screen(&pts, view) {
            continue;
        }
        let alpha = fade(side_px(&pts)) * params.opacity;
        if alpha < MIN_ALPHA {
            continue;
        }
        let field = im.wcs.width.max(im.wcs.height) as f64 * im.wcs.scale_arcsec;
        out.push((
            field,
            ImageDraw {
                index: i as u32,
                name: im.names.first().cloned().unwrap_or_default(),
                n: MESH as u8,
                w_px: im.wcs.width,
                h_px: im.wcs.height,
                pts,
                alpha,
                brightness: params.brightness,
                contrast: params.contrast,
            },
        ));
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.index.cmp(&b.1.index)));
    out.into_iter().map(|x| x.1).collect()
}

/// The picture under a screen point (the smallest field wins: it is drawn on top): `(index, pixel x, pixel y)` in the picture.
/// A picture that is not drawn (faded out, off the screen) cannot be hit.
pub fn hit(
    scene: &Scene,
    view: &View,
    params: &ImageryParams,
    x: f64,
    y: f64,
) -> Option<(usize, f64, f64)> {
    let drawn = build(scene, view, params);
    let (ra, dec) = view.unproject(x, y);
    let mut best: Option<(f64, usize, f64, f64)> = None;
    for d in drawn.iter().rev() {
        let im = &scene.images[d.index as usize];
        if let Some((px, py)) = im.wcs.sky_to_pixel(ra.to_degrees(), dec.to_degrees()) {
            if px >= 0.0 && py >= 0.0 && px < im.wcs.width as f64 && py < im.wcs.height as f64 {
                let field = im.wcs.width.max(im.wcs.height) as f64 * im.wcs.scale_arcsec;
                if best.is_none_or(|b| field < b.0) {
                    best = Some((field, d.index as usize, px, py));
                }
            }
        }
    }
    best.map(|b| (b.1, b.2, b.3))
}
