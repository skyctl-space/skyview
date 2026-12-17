//! The all-sky base picture (ADR 0016): ESA's Gaia all-sky colour image, a Cartesian (equirectangular) map in GALACTIC coordinates
//! (the galactic centre in the middle, longitude growing to the left), reprojected into HEALPix tiles of the equatorial ICRS frame,
//! with the cutouts of the DSS2 red survey blended in as luminance where the packer has them. Pure arithmetic: the same bytes on
//! every machine.
use crate::Res;
use skyview_core::healpix;
use skyview_core::imagery;
use skyview_core::packfmt::images::Wcs;
use std::f64::consts::PI;

/// The rotation from equatorial ICRS to galactic (the IAU definition, as in the Hipparcos catalogue's introduction).
const M: [[f64; 3]; 3] = [
    [-0.054_875_560_4, -0.873_437_090_2, -0.483_835_015_5],
    [0.494_109_427_9, -0.444_829_630_0, 0.746_982_244_5],
    [-0.867_666_149_0, -0.198_076_373_4, 0.455_983_776_2],
];

/// (l, b) in radians, l in -pi..pi.
pub fn galactic(ra: f64, dec: f64) -> (f64, f64) {
    let v = [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()];
    let g: Vec<f64> = M
        .iter()
        .map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
        .collect();
    (g[1].atan2(g[0]), g[2].clamp(-1.0, 1.0).asin())
}
/// The map pixel (x to the right, y down, pixel centres at +0.5) of a point of the sky, for a map of `w x h`.
pub fn map_xy(ra: f64, dec: f64, w: usize, h: usize) -> (f64, f64) {
    let (l, b) = galactic(ra, dec);
    ((0.5 - l / (2.0 * PI)) * w as f64, (0.5 - b / PI) * h as f64)
}

pub struct Gaia {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}
impl Gaia {
    pub fn load(path: &std::path::Path) -> Res<Gaia> {
        let f = std::fs::File::open(path)
            .map_err(|e| format!("{}: {e} (run fetch-gaia)", path.display()))?;
        let mut d = png::Decoder::new(std::io::BufReader::new(f));
        d.set_limits(png::Limits { bytes: 1 << 31 });
        let mut r = d.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; r.output_buffer_size()];
        let i = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
        if i.bit_depth != png::BitDepth::Eight
            || !matches!(i.color_type, png::ColorType::Rgb | png::ColorType::Rgba)
        {
            return Err(format!(
                "png: {:?} {:?}: only 8-bit RGB is read",
                i.color_type, i.bit_depth
            ));
        }
        let ch = i.color_type.samples();
        let (w, h) = (i.width as usize, i.height as usize);
        let rgb = if ch == 3 {
            buf.truncate(w * h * 3);
            buf
        } else {
            buf.chunks(4)
                .take(w * h)
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect()
        };
        Ok(Gaia { w, h, rgb })
    }
    /// Bilinear sample at the map position (x wraps around, y is clamped).
    pub fn at(&self, x: f64, y: f64) -> [f64; 3] {
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let px = |xx: f64, yy: f64, k: usize| {
            let xi = (xx as i64).rem_euclid(self.w as i64) as usize;
            let yi = (yy as i64).clamp(0, self.h as i64 - 1) as usize;
            self.rgb[(yi * self.w + xi) * 3 + k] as f64
        };
        let mut o = [0.0; 3];
        for (k, v) in o.iter_mut().enumerate() {
            let t = px(x0, y0, k) * (1.0 - tx) + px(x0 + 1.0, y0, k) * tx;
            let b = px(x0, y0 + 1.0, k) * (1.0 - tx) + px(x0 + 1.0, y0 + 1.0, k) * tx;
            *v = t * (1.0 - ty) + b * ty;
        }
        o
    }
    /// The colour of the sky at a point, averaged over `ss x ss` points inside a pixel of `px_rad` radians.
    pub fn sky(&self, ra: f64, dec: f64) -> [f64; 3] {
        let (x, y) = map_xy(ra, dec, self.w, self.h);
        self.at(x, y)
    }
}

/// A cutout of the DSS2 red survey as luminance (0 to 1, shaded like the imagery layer's default) with its place on the sky.
pub struct Cut {
    pub wcs: Wcs,
    pub side: usize,
    pub lum: Vec<f32>,
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub radius_deg: f64,
}
impl Cut {
    /// From the 8-bit grey picture the pack stores (top row first) and its WCS.
    pub fn new(grey: &[u8], side: usize, wcs: Wcs) -> Cut {
        // the plate's own sky glow and grain are left out: the 10th percentile, not the median: a nebula or a galaxy fills much of its
        // plate, and the median would take its own light for background, and only what stands out of it is light to add to the Gaia picture
        let mut h = [0usize; 256];
        for &v in grey {
            h[v as usize] += 1;
        }
        let (mut cum, mut black) = (0usize, 0.0);
        for (v, c) in h.iter().enumerate() {
            cum += c;
            if cum * 10 > grey.len() {
                black = v as f64 / 255.0;
                break;
            }
        }
        let lum = grey
            .iter()
            .map(|g| imagery::shade(*g as f64 / 255.0, black, 1.0, 0.0) as f32)
            .collect();
        let radius_deg = (wcs.scale_arcsec * side as f64 / 3600.0) * 0.5 * std::f64::consts::SQRT_2;
        Cut {
            ra_deg: wcs.ra_deg,
            dec_deg: wcs.dec_deg,
            radius_deg,
            wcs,
            side,
            lum,
        }
    }
    /// Luminance and edge weight at a sky point, or None outside the picture.
    fn at(&self, ra_deg: f64, dec_deg: f64) -> Option<(f64, f64)> {
        let (x, y) = self.wcs.sky_to_pixel(ra_deg, dec_deg)?;
        let n = self.side as f64;
        if x < 0.0 || y < 0.0 || x >= n || y >= n {
            return None;
        }
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let px = |xx: f64, yy: f64| {
            self.lum
                [(yy.clamp(0.0, n - 1.0) as usize) * self.side + xx.clamp(0.0, n - 1.0) as usize]
                as f64
        };
        let t = px(x0, y0) * (1.0 - tx) + px(x0 + 1.0, y0) * tx;
        let b = px(x0, y0 + 1.0) * (1.0 - tx) + px(x0 + 1.0, y0 + 1.0) * tx;
        // a round fade, not the rectangle's: the picture's corners never show (a circle of the picture's width, faded over its outer 30%)
        let (dx, dy) = (x / n - 0.5, y / n - 0.5);
        let r = (dx * dx + dy * dy).sqrt() / 0.5;
        let w = (1.0 - ((r - 0.7) / 0.3).clamp(0.0, 1.0)).max(0.0);
        let w = 0.5 - 0.5 * (std::f64::consts::PI * w).cos();
        Some((t * (1.0 - ty) + b * ty, w))
    }
}

/// How strongly the red plate's light is stored (the renderer adds it to the base, screened and tinted by the theme).
pub const DSS_GAIN: f64 = 0.7;

/// One tile of `w x w` pixels of order `order` of the Gaia map alone. Rows run along `u`, columns along `v` (see `healpix::pix_point`).
pub fn tile(g: &Gaia, order: u32, p: u64, w: usize) -> Vec<u8> {
    let side = healpix::pixel_area(order).sqrt();
    let px_rad = side / w as f64;
    // supersampling: map pixels are `2 pi / g.w` radians; a tile pixel is `side / w`
    let ss = ((px_rad / (2.0 * PI / g.w as f64)).ceil() as usize).clamp(1, 4);
    let mut out = vec![0u8; w * w * 3];
    for r in 0..w {
        for c in 0..w {
            let mut acc = [0.0f64; 3];
            for i in 0..ss {
                for j in 0..ss {
                    let u = (r as f64 + (i as f64 + 0.5) / ss as f64) / w as f64;
                    let v = (c as f64 + (j as f64 + 0.5) / ss as f64) / w as f64;
                    let (ra, dec) = healpix::pix_point(order, p, u, v);
                    let s = g.sky(ra, dec);
                    for k in 0..3 {
                        acc[k] += s[k];
                    }
                }
            }
            let n = (ss * ss) as f64;
            let o = (r * w + c) * 3;
            for k in 0..3 {
                out[o + k] = (acc[k] / n).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// One tile of the DSS detail: ONLY the plates' luminance (grey, black where no plate is), no Gaia pixel in it. The renderer adds it
/// to the Gaia base at draw time, so a file of these tiles carries the DSS licence alone (ADR 0016).
pub fn dss_tile(cuts: &[Cut], order: u32, p: u64, w: usize) -> Vec<u8> {
    let side = healpix::pixel_area(order).sqrt();
    let px_rad = side / w as f64;
    let (cra, cdec) = healpix::pix2ang(order, p);
    let near: Vec<&Cut> = cuts
        .iter()
        .filter(|c| {
            let (a, d) = (c.ra_deg.to_radians(), c.dec_deg.to_radians());
            let cosd =
                (d.sin() * cdec.sin() + d.cos() * cdec.cos() * (a - cra).cos()).clamp(-1.0, 1.0);
            cosd.acos().to_degrees() < c.radius_deg + side.to_degrees() * 1.2
        })
        .collect();
    let mut out = vec![0u8; w * w * 3];
    if near.is_empty() {
        return out;
    }
    // a cutout is much finer than a tile pixel: average enough points of it (up to 6 x 6) that a star does not flicker
    let ss = near
        .iter()
        .map(|c| (px_rad.to_degrees() * 3600.0 / c.wcs.scale_arcsec).ceil() as usize)
        .max()
        .unwrap_or(1)
        .clamp(1, 6);
    for r in 0..w {
        for c in 0..w {
            let mut dss = 0.0;
            for i in 0..ss {
                for j in 0..ss {
                    let u = (r as f64 + (i as f64 + 0.5) / ss as f64) / w as f64;
                    let v = (c as f64 + (j as f64 + 0.5) / ss as f64) / w as f64;
                    let (ra, dec) = healpix::pix_point(order, p, u, v);
                    let (rd, dd) = (ra.to_degrees(), dec.to_degrees());
                    let mut best = 0.0f64;
                    for ct in &near {
                        if let Some((l, e)) = ct.at(rd, dd) {
                            best = best.max(l * e);
                        }
                    }
                    dss += best;
                }
            }
            // a soft shoulder so a bright core (the Trapezium, a galaxy's nucleus) keeps its structure instead of one white blot
            let l = (dss / (ss * ss) as f64 * DSS_GAIN).clamp(0.0, 1.0);
            // the stored 8-bit plates are stretched and saturate in a bright core: a power above 1 keeps the faint nebulosity dim and
            // the shoulder leaves room for the structure of a core instead of one white disc
            let l = l.powf(1.8);
            let l = l / (1.0 + 0.6 * l) * 1.6;
            let v = (l.clamp(0.0, 1.0) * 255.0).round() as u8;
            let o = (r * w + c) * 3;
            out[o] = v;
            out[o + 1] = v;
            out[o + 2] = v;
        }
    }
    out
}
