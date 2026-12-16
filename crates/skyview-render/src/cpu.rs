//! CPU raster backend: the golden-image path. tiny-skia draws the shapes (anti-aliased, f32, no SIMD), fontdue draws the text
//! from the one pinned font file with integer-rounded glyph positions. Same DrawList in, same bytes out.
use skyview_core::{DrawList, MarkKind, Theme};
use std::collections::HashMap;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

pub struct Image {
    pub w: u32,
    pub h: u32,
    /** premultiplied == straight here: the background is opaque */
    pub rgba: Vec<u8>,
}

/// A decoded panorama: straight (not premultiplied) RGBA8, top row first. The pure core never decodes; a test builds the pixels in
/// code (the browser decodes with createImageBitmap).
#[derive(Clone, Debug, PartialEq)]
pub struct PanoImage {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}
impl PanoImage {
    /// bilinear, the picture repeats in u (around the horizon) and is clamped in v
    fn sample(&self, u: f64, v: f64) -> [f64; 4] {
        let (fx, fy) = (u * self.w as f64 - 0.5, v * self.h as f64 - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let px = |x: f64, y: f64| {
            let xi = (x as i64).rem_euclid(self.w as i64) as usize;
            let yi = (y as i64).clamp(0, self.h as i64 - 1) as usize;
            let i = (yi * self.w as usize + xi) * 4;
            [
                self.rgba[i] as f64,
                self.rgba[i + 1] as f64,
                self.rgba[i + 2] as f64,
                self.rgba[i + 3] as f64,
            ]
        };
        let (a, b, c, d) = (
            px(x0, y0),
            px(x0 + 1.0, y0),
            px(x0, y0 + 1.0),
            px(x0 + 1.0, y0 + 1.0),
        );
        let mut o = [0.0; 4];
        for k in 0..4 {
            let top = a[k] * (1.0 - tx) + b[k] * tx;
            let bot = c[k] * (1.0 - tx) + d[k] * tx;
            o[k] = top * (1.0 - ty) + bot * ty;
        }
        o
    }
}

/// A decoded cutout: 8-bit grey, top row first.
#[derive(Clone, Debug, PartialEq)]
pub struct GrayImage {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}
/// The decoded pictures by `Scene::images` index. The pure core never decodes: a test builds the pixels in code (the browser
/// decodes with createImageBitmap).
pub type ImageStore = HashMap<u32, GrayImage>;

/// A decoded all-sky tile: 8-bit RGB, top row first.
#[derive(Clone, Debug, PartialEq)]
pub struct RgbImage {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}
/// The decoded tiles by key (survey, order, npix).
pub type TileStore = HashMap<skyview_core::TileKey, RgbImage>;

pub struct CpuRenderer {
    font: fontdue::Font,
}

impl Default for CpuRenderer {
    fn default() -> Self {
        CpuRenderer::new()
    }
}

fn paint(c: [u8; 3], a: f64) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(
        c[0],
        c[1],
        c[2],
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ));
    p.anti_alias = true;
    p
}

impl CpuRenderer {
    pub fn new() -> CpuRenderer {
        CpuRenderer {
            font: fontdue::Font::from_bytes(crate::FONT_BYTES, fontdue::FontSettings::default())
                .unwrap(),
        }
    }

    pub fn text_width(&self, text: &str, px: f64) -> f64 {
        text.chars()
            .map(|c| self.font.metrics(c, px as f32).advance_width as f64)
            .sum()
    }

    fn polyline(pm: &mut Pixmap, pts: &[[f64; 2]], close: bool, c: [u8; 3], a: f64, width: f64) {
        if pts.len() < 2 {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0][0] as f32, pts[0][1] as f32);
        for p in &pts[1..] {
            pb.line_to(p[0] as f32, p[1] as f32);
        }
        if close {
            pb.close();
        }
        if let Some(path) = pb.finish() {
            pm.stroke_path(
                &path,
                &paint(c, a),
                &Stroke {
                    width: width as f32,
                    ..Stroke::default()
                },
                Transform::identity(),
                None,
            );
        }
    }

    fn text(&self, pm: &mut Pixmap, text: &str, x: f64, y: f64, px: f64, c: [u8; 3]) {
        let ascent = self
            .font
            .horizontal_line_metrics(px as f32)
            .map(|m| m.ascent)
            .unwrap_or(px as f32 * 0.8);
        let baseline = y.round() as i64 + ascent.round() as i64;
        let mut pen = x;
        let (w, h) = (pm.width() as i64, pm.height() as i64);
        for ch in text.chars() {
            let (m, bmp) = self.font.rasterize(ch, px as f32);
            let (gx, gy) = (
                pen.round() as i64 + m.xmin as i64,
                baseline - m.ymin as i64 - m.height as i64,
            );
            for row in 0..m.height as i64 {
                for col in 0..m.width as i64 {
                    let (dx, dy) = (gx + col, gy + row);
                    if dx < 0 || dy < 0 || dx >= w || dy >= h {
                        continue;
                    }
                    let cov = bmp[(row * m.width as i64 + col) as usize] as u32;
                    if cov == 0 {
                        continue;
                    }
                    let i = ((dy * w + dx) * 4) as usize;
                    let d = pm.data_mut();
                    for k in 0..3 {
                        d[i + k] =
                            ((d[i + k] as u32 * (255 - cov) + c[k] as u32 * cov + 127) / 255) as u8;
                    }
                }
            }
            pen += m.advance_width as f64;
        }
    }

    pub fn render(&self, dl: &DrawList) -> Image {
        self.render_full(dl, &ImageStore::new(), None)
    }
    /// With the decoded pictures of the imagery layer (by `Scene::images` index).
    pub fn render_with(&self, dl: &DrawList, store: &ImageStore) -> Image {
        self.render_full(dl, store, None)
    }

    /// The landscape's triangles, exactly as the GL backend draws them: a textured mesh takes the panorama (bilinear, `tint` times
    /// the luminance when the theme is mono, times `brightness`, blended by the texel's alpha times `opacity`); an untextured one
    /// takes its own vertex colours (already tinted). Each pixel is painted once per frame (a shared edge is not blended twice).
    fn landscape(&self, pm: &mut Pixmap, dl: &DrawList, pano: Option<&PanoImage>) {
        let ls = &dl.landscape;
        if ls.is_empty() || (ls.textured && pano.is_none()) {
            return;
        }
        let t = &dl.theme;
        let (pw, ph) = (pm.width() as i64, pm.height() as i64);
        let mut done = vec![false; (pw * ph) as usize];
        for tri in ls.verts.chunks(24) {
            let v = |k: usize| &tri[k * 8..k * 8 + 8];
            let (a, b, c) = (v(0), v(1), v(2));
            let area = (b[0] - a[0]) as f64 * (c[1] - a[1]) as f64
                - (b[1] - a[1]) as f64 * (c[0] - a[0]) as f64;
            if area.abs() < 1e-9 {
                continue;
            }
            let min = |f: fn(&[f32]) -> f32| f(a).min(f(b)).min(f(c));
            let max = |f: fn(&[f32]) -> f32| f(a).max(f(b)).max(f(c));
            let x0 = (min(|p| p[0]).floor().max(0.0)) as i64;
            let x1 = (max(|p| p[0]).ceil() as i64).min(pw - 1);
            let y0 = (min(|p| p[1]).floor().max(0.0)) as i64;
            let y1 = (max(|p| p[1]).ceil() as i64).min(ph - 1);
            let eps = -1e-9;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                    let w0 = ((b[0] as f64 - px) * (c[1] as f64 - py)
                        - (b[1] as f64 - py) * (c[0] as f64 - px))
                        / area;
                    let w1 = ((c[0] as f64 - px) * (a[1] as f64 - py)
                        - (c[1] as f64 - py) * (a[0] as f64 - px))
                        / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < eps || w1 < eps || w2 < eps || done[(y * pw + x) as usize] {
                        continue;
                    }
                    done[(y * pw + x) as usize] = true;
                    let mix = |k: usize| w0 * a[k] as f64 + w1 * b[k] as f64 + w2 * c[k] as f64;
                    let (rgb, alpha) = if let (true, Some(img)) = (ls.textured, pano) {
                        let s = img.sample(mix(2), mix(3));
                        let g = ls.brightness;
                        let rgb = if t.landscape_mono {
                            let l = (0.299 * s[0] + 0.587 * s[1] + 0.114 * s[2]) / 255.0 * g;
                            [
                                t.landscape_tint[0] as f64 * l,
                                t.landscape_tint[1] as f64 * l,
                                t.landscape_tint[2] as f64 * l,
                            ]
                        } else {
                            [s[0] * g, s[1] * g, s[2] * g]
                        };
                        (rgb, s[3] / 255.0 * ls.opacity)
                    } else {
                        ([mix(4) * 255.0, mix(5) * 255.0, mix(6) * 255.0], mix(7))
                    };
                    let i = ((y * pw + x) * 4) as usize;
                    let data = pm.data_mut();
                    for k in 0..3 {
                        data[i + k] = (data[i + k] as f64 * (1.0 - alpha)
                            + rgb[k].clamp(0.0, 255.0) * alpha)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }

    /// With the decoded panorama of the landscape layer.
    pub fn render_with_pano(&self, dl: &DrawList, pano: Option<&PanoImage>) -> Image {
        self.render_full(dl, &ImageStore::new(), pano)
    }

    /// Draw the pictures of the draw list from their decoded pixels, as textured quads of the mesh, exactly as the GL backend does:
    /// bilinear sampling, `imagery::shade` (background subtracted, asinh stretch), the feathered edge `imagery::edge`, colour
    /// `image_tint * v`, added to the sky with the screen blend (black adds nothing), times `alpha`.
    /// A picture without pixels in the store is skipped.
    fn images(&self, pm: &mut Pixmap, dl: &DrawList, store: &ImageStore) {
        let (pw, ph) = (pm.width() as i64, pm.height() as i64);
        for d in &dl.images {
            let Some(g) = store.get(&d.index) else {
                continue;
            };
            let n = d.n as usize;
            let black = skyview_core::imagery::black_level(&g.data);
            let mut done = vec![false; (pw * ph) as usize];
            for j in 0..n {
                for i in 0..n {
                    let idx = |a: usize, b: usize| b * (n + 1) + a;
                    let uv = |a: usize, b: usize| (a as f64 / n as f64, b as f64 / n as f64);
                    let quad = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                    for tri in [[0usize, 1, 2], [0, 2, 3]] {
                        let v: Vec<([f64; 2], (f64, f64))> = tri
                            .iter()
                            .map(|&k| (d.pts[idx(quad[k].0, quad[k].1)], uv(quad[k].0, quad[k].1)))
                            .collect();
                        self.triangle(
                            pm,
                            &mut done,
                            g,
                            d,
                            black,
                            &v,
                            dl.theme.image_tint,
                            dl.theme.image_ink,
                        );
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn triangle(
        &self,
        pm: &mut Pixmap,
        done: &mut [bool],
        g: &GrayImage,
        d: &skyview_core::ImageDraw,
        black: f64,
        v: &[([f64; 2], (f64, f64))],
        tint: [u8; 3],
        ink: bool,
    ) {
        let (pw, ph) = (pm.width() as i64, pm.height() as i64);
        let (a, b, c) = (v[0].0, v[1].0, v[2].0);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-9 {
            return;
        }
        let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.0) as i64;
        let x1 = (a[0].max(b[0]).max(c[0]).ceil() as i64).min(pw - 1);
        let y0 = a[1].min(b[1]).min(c[1]).floor().max(0.0) as i64;
        let y1 = (a[1].max(b[1]).max(c[1]).ceil() as i64).min(ph - 1);
        let eps = -1e-9;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let w0 = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
                let w1 = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < eps || w1 < eps || w2 < eps || done[(y * pw + x) as usize] {
                    continue;
                }
                done[(y * pw + x) as usize] = true;
                let u = w0 * v[0].1 .0 + w1 * v[1].1 .0 + w2 * v[2].1 .0;
                let t = w0 * v[0].1 .1 + w1 * v[1].1 .1 + w2 * v[2].1 .1;
                let val = Self::sample(g, u, t) / 255.0;
                let lum = skyview_core::imagery::shade(val, black, d.contrast, d.brightness)
                    * skyview_core::imagery::edge(u, t)
                    * d.alpha;
                let i = ((y * pw + x) * 4) as usize;
                let data = pm.data_mut();
                // the screen blend: black adds nothing
                for k in 0..3 {
                    let dst = data[i + k] as f64 / 255.0;
                    let out = if ink {
                        // ink on paper (the light theme): the picture darkens the background
                        dst * (1.0 - lum * 0.85)
                    } else {
                        1.0 - (1.0 - dst) * (1.0 - tint[k] as f64 / 255.0 * lum)
                    };
                    data[i + k] = (out * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    /// Bilinear sample of a grey picture at (u, v) in 0..1.
    fn sample(g: &GrayImage, u: f64, v: f64) -> f64 {
        let (fx, fy) = (u * g.w as f64 - 0.5, v * g.h as f64 - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let px = |x: f64, y: f64| {
            let xi = (x as i64).clamp(0, g.w as i64 - 1) as usize;
            let yi = (y as i64).clamp(0, g.h as i64 - 1) as usize;
            g.data[yi * g.w as usize + xi] as f64
        };
        let top = px(x0, y0) * (1.0 - tx) + px(x0 + 1.0, y0) * tx;
        let bot = px(x0, y0 + 1.0) * (1.0 - tx) + px(x0 + 1.0, y0 + 1.0) * tx;
        top * (1.0 - ty) + bot * ty
    }

    /// With the decoded tiles of the all-sky layer too.
    pub fn render_with_tiles(&self, dl: &DrawList, store: &ImageStore, tiles: &TileStore) -> Image {
        self.render_inner(dl, store, tiles, None)
    }
    pub fn render_full(
        &self,
        dl: &DrawList,
        store: &ImageStore,
        pano: Option<&PanoImage>,
    ) -> Image {
        self.render_inner(dl, store, &TileStore::new(), pano)
    }
    /// The all-sky tiles, first: each is a mesh of textured triangles, bilinear RGB, exactly as the GL backend draws them. Dark
    /// themes blend the picture over the background by the tile's alpha (the night theme takes the luminance times the red tint);
    /// the light theme takes the luminance as ink on the paper. Each pixel of a tile is painted once.
    fn tiles(&self, pm: &mut Pixmap, dl: &DrawList, tiles: &TileStore) {
        let (pw, ph) = (pm.width() as i64, pm.height() as i64);
        let t = &dl.theme;
        for d in &dl.tiles {
            let Some(g) = tiles.get(&d.key) else { continue };
            let n = d.n as usize;
            let mut done = vec![false; (pw * ph) as usize];
            for j in 0..n {
                for i in 0..n {
                    let idx = |a: usize, b: usize| b * (n + 1) + a;
                    // texture coordinate of mesh vertex (a, b): (s, t) = (v, u) = (b / n, a / n)
                    let uv = |a: usize, b: usize| (b as f64 / n as f64, a as f64 / n as f64);
                    let quad = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                    for tri in [[0usize, 1, 2], [0, 2, 3]] {
                        let v: Vec<([f64; 2], (f64, f64), f64)> = tri
                            .iter()
                            .map(|&k| {
                                let (a, b) = quad[k];
                                (
                                    d.pts[idx(a, b)],
                                    uv(a, b),
                                    skyview_core::hips::vertex_alpha(
                                        &d.feather, d.n, a as u32, b as u32,
                                    ),
                                )
                            })
                            .collect();
                        Self::tile_triangle(pm, &mut done, g, d.alpha, d.overlay, &v, t);
                    }
                }
            }
        }
    }
    fn tile_triangle(
        pm: &mut Pixmap,
        done: &mut [bool],
        g: &RgbImage,
        alpha: f64,
        overlay: bool,
        v: &[([f64; 2], (f64, f64), f64)],
        t: &Theme,
    ) {
        let (pw, ph) = (pm.width() as i64, pm.height() as i64);
        let (a, b, c) = (v[0].0, v[1].0, v[2].0);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-9 {
            return;
        }
        let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.0) as i64;
        let x1 = (a[0].max(b[0]).max(c[0]).ceil() as i64).min(pw - 1);
        let y0 = a[1].min(b[1]).min(c[1]).floor().max(0.0) as i64;
        let y1 = (a[1].max(b[1]).max(c[1]).ceil() as i64).min(ph - 1);
        let eps = -1e-4;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let w0 = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
                let w1 = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < eps || w1 < eps || w2 < eps || done[(y * pw + x) as usize] {
                    continue;
                }
                done[(y * pw + x) as usize] = true;
                let s = w0 * v[0].1 .0 + w1 * v[1].1 .0 + w2 * v[2].1 .0;
                let r = w0 * v[0].1 .1 + w1 * v[1].1 .1 + w2 * v[2].1 .1;
                let alpha = alpha * (w0 * v[0].2 + w1 * v[1].2 + w2 * v[2].2);
                let rgb = Self::sample_rgb(g, s, r);
                let lum = (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]) / 255.0;
                let i = ((y * pw + x) * 4) as usize;
                let data = pm.data_mut();
                for k in 0..3 {
                    let dst = data[i + k] as f64;
                    let out = if overlay {
                        // light added (screen) or, on paper, ink multiplied over what is there
                        if t.image_ink {
                            dst * (1.0 - lum * 0.85 * alpha)
                        } else {
                            let add = t.image_tint[k] as f64 / 255.0 * lum * alpha;
                            255.0 - (255.0 - dst) * (1.0 - add)
                        }
                    } else if t.image_ink {
                        // ink on the paper, replacing what is under (a finer tile over its parent must not darken twice)
                        let ink = t.background[k] as f64 * (1.0 - lum * 0.85);
                        dst * (1.0 - alpha) + ink * alpha
                    } else {
                        let src = if t.image_mono {
                            t.image_tint[k] as f64 * lum
                        } else {
                            rgb[k]
                        };
                        dst * (1.0 - alpha) + src * alpha
                    };
                    data[i + k] = out.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    fn sample_rgb(g: &RgbImage, u: f64, v: f64) -> [f64; 3] {
        let (fx, fy) = (u * g.w as f64 - 0.5, v * g.h as f64 - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let px = |x: f64, y: f64, k: usize| {
            let xi = (x as i64).clamp(0, g.w as i64 - 1) as usize;
            let yi = (y as i64).clamp(0, g.h as i64 - 1) as usize;
            g.data[(yi * g.w as usize + xi) * 3 + k] as f64
        };
        let mut out = [0.0; 3];
        for (k, o) in out.iter_mut().enumerate() {
            let top = px(x0, y0, k) * (1.0 - tx) + px(x0 + 1.0, y0, k) * tx;
            let bot = px(x0, y0 + 1.0, k) * (1.0 - tx) + px(x0 + 1.0, y0 + 1.0, k) * tx;
            *o = top * (1.0 - ty) + bot * ty;
        }
        out
    }
    fn render_inner(
        &self,
        dl: &DrawList,
        store: &ImageStore,
        tiles: &TileStore,
        pano: Option<&PanoImage>,
    ) -> Image {
        let t: &Theme = &dl.theme;
        let d = t.density;
        let mut pm = Pixmap::new(dl.w as u32, dl.h as u32).unwrap();
        pm.fill(Color::from_rgba8(
            t.background[0],
            t.background[1],
            t.background[2],
            255,
        ));
        self.tiles(&mut pm, dl, tiles);
        self.images(&mut pm, dl, store);
        for r in &dl.ground {
            if let Some(rect) =
                tiny_skia::Rect::from_xywh(r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32)
            {
                pm.fill_rect(rect, &paint(t.ground, 0.6), Transform::identity(), None);
            }
        }
        for g in &dl.grid {
            Self::polyline(&mut pm, g, false, t.grid, 0.8, 1.0);
        }
        for (v, c) in [
            (&dl.altaz, t.altaz_grid),
            (&dl.equator, t.equator),
            (&dl.ecliptic, t.ecliptic),
            (&dl.meridian, t.meridian),
        ] {
            for g in v {
                Self::polyline(&mut pm, g, false, c, 0.9, 1.0 * d);
            }
        }
        for piece in &dl.horizon {
            Self::polyline(&mut pm, piece, false, t.horizon, 1.0, 1.5 * d);
        }
        for b in &dl.boundaries {
            Self::polyline(&mut pm, b, false, t.boundary, 0.7, 1.0 * d);
        }
        for l in &dl.lines {
            Self::polyline(
                &mut pm,
                &[[l[0], l[1]], [l[2], l[3]]],
                false,
                t.constellation_line,
                t.constellation_alpha,
                1.0 * d,
            );
        }
        Self::polyline(&mut pm, &dl.fov, true, t.fov, 1.0, 1.0 * d);
        for s in &dl.stars {
            let mut pb = PathBuilder::new();
            pb.push_circle(s.x as f32, s.y as f32, s.r as f32);
            if let Some(p) = pb.finish() {
                pm.fill_path(
                    &p,
                    &paint(t.star_color(s.class), s.a),
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
        self.landscape(&mut pm, dl, pano);
        for b in &dl.bodies {
            let mut pb = PathBuilder::new();
            pb.push_circle(b.x as f32, b.y as f32, b.r as f32);
            if let Some(p) = pb.finish() {
                pm.fill_path(
                    &p,
                    &paint(t.body, 1.0),
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
            if b.phase < 0.999 {
                // the unlit part: a disc of the background colour shifted sideways (a crude phase, enough for the demo)
                let mut pb = PathBuilder::new();
                pb.push_circle(
                    (b.x + b.r * (1.0 - b.phase) * 1.6) as f32,
                    b.y as f32,
                    b.r as f32,
                );
                if let Some(p) = pb.finish() {
                    pm.fill_path(
                        &p,
                        &paint(t.background, 0.85),
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        for o in &dl.objects {
            let (sr, cr) = o.rot.sin_cos();
            let pts: Vec<[f64; 2]> = (0..=32)
                .map(|k| {
                    let a = k as f64 / 32.0 * std::f64::consts::TAU;
                    let (ex, ey) = (o.rx * a.cos(), o.ry * a.sin());
                    [o.x + ex * cr - ey * sr, o.y + ex * sr + ey * cr]
                })
                .collect();
            Self::polyline(&mut pm, &pts, false, t.object, 0.9, 1.0 * d);
        }
        for m in &dl.marks {
            let (c, w) = match m.kind {
                MarkKind::User => (t.user_object, 1.6),
                MarkKind::List => (t.list_marker, 1.6),
                MarkKind::Next => (t.list_next, 2.4),
                MarkKind::Path => (t.list_path, 1.0),
                MarkKind::Pick => (t.pick, 1.6),
            };
            Self::polyline(&mut pm, &m.pts, m.closed, c, 1.0, w * d);
        }
        if let Some([x, y, r]) = dl.selection {
            let mut pb = PathBuilder::new();
            pb.push_circle(x as f32, y as f32, r as f32);
            if let Some(p) = pb.finish() {
                pm.stroke_path(
                    &p,
                    &paint(t.selection, 1.0),
                    &Stroke {
                        width: 1.5 * d as f32,
                        ..Stroke::default()
                    },
                    Transform::identity(),
                    None,
                );
            }
        }
        let px = t.font_px * d;
        for l in &dl.labels {
            self.text(&mut pm, &l.text, l.x, l.y, px, t.label);
        }
        for c in &dl.cardinals {
            self.text(
                &mut pm,
                &c.text,
                c.x - px * 0.3,
                c.y - px * 1.2,
                px,
                t.cardinal,
            );
        }
        if let Some(c) = &dl.compass {
            for (e, txt) in [(c.n, &c.n_text), (c.e, &c.e_text)] {
                Self::polyline(
                    &mut pm,
                    &[c.o, [c.o[0] + e[0], c.o[1] + e[1]]],
                    false,
                    t.fov,
                    1.0,
                    1.0 * d,
                );
                self.text(
                    &mut pm,
                    txt,
                    c.o[0] + e[0] * 1.25 - px * 0.3,
                    c.o[1] + e[1] * 1.25 - px * 0.5,
                    px,
                    t.fov,
                );
            }
        }
        if let Some([x, y]) = dl.crosshair {
            for (a, b, c, e) in [
                (-14.0, 0.0, -4.0, 0.0),
                (4.0, 0.0, 14.0, 0.0),
                (0.0, -14.0, 0.0, -4.0),
                (0.0, 4.0, 0.0, 14.0),
            ] {
                Self::polyline(
                    &mut pm,
                    &[[x + a * d, y + b * d], [x + c * d, y + e * d]],
                    false,
                    t.crosshair,
                    1.0,
                    1.0 * d,
                );
            }
        }
        Image {
            w: pm.width(),
            h: pm.height(),
            rgba: pm.take(),
        }
    }
}

pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

/// Uncompressed (stored-deflate) PNG: byte-reproducible by construction, no zlib version to pin. A real repo would use `png` with a pinned version and level.
pub fn to_png(im: &Image) -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    }
    let (w, h) = (im.w as usize, im.h as usize);
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        for x in 0..w {
            raw.extend(&im.rgba[(y * w + x) * 4..(y * w + x) * 4 + 3]);
        }
    }
    let mut z = vec![0x78, 0x01];
    let n = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push(if i + 1 == n { 1 } else { 0 });
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &raw {
        a = (a + v as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend(im.w.to_be_bytes());
    ihdr.extend(im.h.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}
