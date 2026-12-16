//! CPU raster backend: the golden-image path. tiny-skia draws the shapes (anti-aliased, f32, no SIMD), fontdue draws the text
//! from the one pinned font file with integer-rounded glyph positions. Same DrawList in, same bytes out.
use skyview_core::{DrawList, Theme};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

pub struct Image {
    pub w: u32,
    pub h: u32,
    /** premultiplied == straight here: the background is opaque */
    pub rgba: Vec<u8>,
}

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
        let t: &Theme = &dl.theme;
        let d = t.density;
        let mut pm = Pixmap::new(dl.w as u32, dl.h as u32).unwrap();
        pm.fill(Color::from_rgba8(
            t.background[0],
            t.background[1],
            t.background[2],
            255,
        ));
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
