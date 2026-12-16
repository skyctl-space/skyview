//! Continuous imagery from HiPS-style tiles (ADR 0016), geometry only: the pure core never fetches or decodes a picture. A survey
//! is a set of tiles (HEALPix NESTED pixels of a coarse order, each with a small picture). Each frame the core picks the order from
//! the pixel scale, finds the tiles on the screen, and lists what to draw: the tiles that are ready, with the nearest ready
//! ancestors under the ones that are not (so there is never a hole while a finer tile loads), each as a mesh of points of the
//! continuous HEALPix map, projected exactly, so it is right in any projection, horizon or sky view. What the host has to load is
//! `missing`: coarse first, nearest the middle first, never more than the cap. A failed or slow tile never blocks a frame.
use crate::healpix;
use crate::{Scene, View};
use std::collections::HashSet;

/// (survey id, order, npix)
pub type TileKey = (u8, u8, u32);

/// One survey: the orders it has and the width of a tile in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Survey {
    pub id: u8,
    pub order_min: u8,
    pub order_max: u8,
    pub tile_w: u32,
}

/// Most tiles drawn in a frame and most a frame asks the host for.
pub const MAX_DRAWN: usize = 192;
pub const WANT_CAP: usize = 48;
/// A tile pixel may be this many screen pixels before the next order is wanted (a little blur is fine, and a high order costs).
pub const SHARPNESS: f64 = 1.25;

/// A tile on the screen: `(n + 1)^2` points, row `b` of column `a` at `pts[b * (n + 1) + a]`, the tile's `(u, v) = (a / n, b / n)`
/// of `healpix::pix_point`; the texture coordinate of that vertex is `(s, t) = (v, u)` (the picture's column runs along `v`, its
/// row along `u`). `alpha` fades a tile in over its parent.
#[derive(Clone, Debug, PartialEq)]
pub struct TileDraw {
    pub key: TileKey,
    pub n: u32,
    pub pts: Vec<[f64; 2]>,
    pub alpha: f64,
    /// which edges fade out because the neighbouring tile is not there (a sparse survey's boundary, or a tile still loading):
    /// `[u = 0, u = 1, v = 0, v = 1]`; a vertex on such an edge is transparent and the next ring of the mesh is fully visible, so
    /// a detailed region melts into the coarser picture under it and never ends in a straight line
    pub feather: [bool; 4],
}

/// The visibility (0 to 1) of mesh vertex `(a, b)` of a tile with `n` cells a side, given its feathered edges.
pub fn vertex_alpha(feather: &[bool; 4], n: u32, a: u32, b: u32) -> f64 {
    let mut f: f64 = 1.0;
    if feather[0] {
        f = f.min(a as f64);
    }
    if feather[1] {
        f = f.min((n - a) as f64);
    }
    if feather[2] {
        f = f.min(b as f64);
    }
    if feather[3] {
        f = f.min((n - b) as f64);
    }
    f.min(1.0)
}

fn xyz(ra: f64, dec: f64) -> [f64; 3] {
    [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()]
}
/// The pixel across each edge of tile `p` (same order): the point just past the edge's middle, found on the sphere.
fn neighbours(order: u32, p: u64) -> [u64; 4] {
    let mut out = [p; 4];
    for (i, (eu, ev, du, dv)) in [
        (0.0, 0.5, 0.04, 0.0),
        (1.0, 0.5, -0.04, 0.0),
        (0.5, 0.0, 0.0, 0.04),
        (0.5, 1.0, 0.0, -0.04),
    ]
    .into_iter()
    .enumerate()
    {
        let (re, de) = healpix::pix_point(order, p, eu, ev);
        let (ri, di) = healpix::pix_point(order, p, eu + du, ev + dv);
        let (e, n) = (xyz(re, de), xyz(ri, di));
        let o = [2.0 * e[0] - n[0], 2.0 * e[1] - n[1], 2.0 * e[2] - n[2]];
        let l = (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt();
        out[i] = healpix::ang2pix(
            order,
            o[1].atan2(o[0]).rem_euclid(std::f64::consts::TAU),
            (o[2] / l).clamp(-1.0, 1.0).asin(),
        );
    }
    out
}

/// The order whose tile pixels are `SHARPNESS` screen pixels at the middle of the view, not clamped to the survey.
pub fn ideal_order(view: &View, tile_w: u32) -> i32 {
    // a pixel of order k with tile_w picture pixels per tile side spans about sqrt(pi/3) / (tile_w * 2^k) radians
    let need = (std::f64::consts::PI / 3.0).sqrt() * view.scale / SHARPNESS / tile_w.max(1) as f64;
    need.max(1.0).log2().ceil() as i32
}
pub fn chosen_order(view: &View, s: &Survey) -> u32 {
    ideal_order(view, s.tile_w).clamp(s.order_min as i32, s.order_max as i32) as u32
}

/// The tiles of `order` on the screen, the nearest the middle first, at most `cap`.
pub fn visible(view: &View, order: u32, cap: usize) -> Vec<u32> {
    let step = 16.0;
    let (cx, cy) = (view.w / 2.0, view.h / 2.0);
    let mut seen: HashSet<u32> = HashSet::new();
    let mut found: Vec<(f64, u32)> = Vec::new();
    let (nx, ny) = ((view.w / step).ceil() as i32, (view.h / step).ceil() as i32);
    for j in 0..=ny {
        for i in 0..=nx {
            let (x, y) = ((i as f64 * step).min(view.w), (j as f64 * step).min(view.h));
            let (ra, dec) = view.unproject(x, y);
            if !ra.is_finite() || !dec.is_finite() {
                continue;
            }
            let p = healpix::ang2pix(order, ra, dec) as u32;
            if seen.insert(p) {
                found.push(((x - cx).hypot(y - cy), p));
            }
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    found.truncate(cap);
    found.into_iter().map(|f| f.1).collect()
}

/// The mesh of a tile on the screen, or None when a point of it cannot be projected.
pub fn mesh(view: &View, order: u32, p: u64, n: u32) -> Option<Vec<[f64; 2]>> {
    let mut out = Vec::with_capacity(((n + 1) * (n + 1)) as usize);
    for b in 0..=n {
        for a in 0..=n {
            let (ra, dec) = healpix::pix_point(order, p, a as f64 / n as f64, b as f64 / n as f64);
            let (x, y) = view.project(ra, dec)?;
            if !x.is_finite() || !y.is_finite() {
                return None;
            }
            out.push([x, y]);
        }
    }
    Some(out)
}

/// Mesh cells on a tile's side: many for the huge tiles of the low orders, few for the small ones.
pub fn mesh_cells(order: u32) -> u32 {
    (32u32 >> order.min(2)).max(8)
}
#[allow(dead_code)]
fn extent(pts: &[[f64; 2]]) -> f64 {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in pts {
        x0 = x0.min(p[0]);
        x1 = x1.max(p[0]);
        y0 = y0.min(p[1]);
        y1 = y1.max(p[1]);
    }
    (x1 - x0).max(y1 - y0)
}

/// What to draw this frame, bottom first (a coarse ancestor, then the finer tiles over it), and whether the pictures are sharp
/// enough at the middle of the screen that the cutouts of the imagery layer would only double them.
pub fn build(scene: &Scene, view: &View) -> (Vec<TileDraw>, bool) {
    let mut out: Vec<TileDraw> = Vec::new();
    let mut sharp = false;
    if !view.layers.allsky {
        return (out, sharp);
    }
    for s in &scene.surveys {
        let order = chosen_order(view, s);
        let mut drawn: HashSet<TileKey> = HashSet::new();
        let mut layer: Vec<TileDraw> = Vec::new();
        let ideal = ideal_order(view, s.tile_w);
        for (rank, p) in visible(view, order, WANT_CAP * 4).into_iter().enumerate() {
            // the chain from the survey's coarsest order to this tile, coarse first
            for o in s.order_min as u32..=order {
                let q = (p as u64) >> (2 * (order - o));
                let key: TileKey = (s.id, o as u8, q as u32);
                let Some(&a) = scene.tiles_ready.get(&key) else {
                    continue;
                };
                if !drawn.insert(key) {
                    continue;
                }
                if rank == 0 && o == order && a >= 0.999 && ideal <= order as i32 {
                    sharp = true;
                }
                // the same cell count for every tile of an order, so neighbours share their edge vertices (no gap, no T-junction)
                let n = mesh_cells(o);
                if let Some(pts) = mesh(view, o, q, n) {
                    let nb = neighbours(o, q);
                    let mut feather = [false; 4];
                    for i in 0..4 {
                        feather[i] = o > s.order_min as u32
                            && scene
                                .tiles_ready
                                .get(&(s.id, o as u8, nb[i] as u32))
                                .is_none_or(|v| *v < 0.999);
                    }
                    layer.push(TileDraw {
                        key,
                        n,
                        pts,
                        alpha: (a as f64).clamp(0.0, 1.0),
                        feather,
                    });
                }
            }
        }
        layer.sort_by_key(|t| t.key.1);
        out.extend(layer);
    }
    out.truncate(MAX_DRAWN);
    (out, sharp)
}

/// The tiles the host should load, most useful first: for each tile that is wanted, the coarsest of its chain that is not ready
/// (so a coarse picture is there before a fine one), nearest the middle first, at most `cap`. Tiles the host is already loading
/// are the host's to filter out.
pub fn missing(scene: &Scene, view: &View, cap: usize) -> Vec<TileKey> {
    let mut out: Vec<(u8, usize, TileKey)> = Vec::new();
    let mut seen: HashSet<TileKey> = HashSet::new();
    for s in &scene.surveys {
        let order = chosen_order(view, s);
        for (rank, p) in visible(view, order, WANT_CAP * 4).into_iter().enumerate() {
            for o in s.order_min as u32..=order {
                let q = (p as u64) >> (2 * (order - o));
                let key: TileKey = (s.id, o as u8, q as u32);
                if scene.tiles_absent.contains(&key) {
                    break;
                }
                if !scene.tiles_ready.contains_key(&key) {
                    if seen.insert(key) {
                        out.push((o as u8, rank, key));
                    }
                    break;
                }
            }
        }
    }
    out.sort_by_key(|t| (t.0, t.1));
    out.into_iter().take(cap).map(|t| t.2).collect()
}
