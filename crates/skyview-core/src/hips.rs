//! Continuous imagery from HiPS-style tiles (ADR 0016), geometry only: the pure core never fetches or decodes a picture. A survey
//! is a set of tiles (HEALPix NESTED pixels of a coarse order, each with a small picture). Each frame the core picks the order from
//! the pixel scale, finds the tiles on the screen, and lists what to draw: the tiles that are ready, with the nearest ready
//! ancestors under the ones that are not (so there is never a hole while a finer tile loads), each as a mesh of points of the
//! continuous HEALPix map, projected exactly, so it is right in any projection, horizon or sky view. What the host has to load is
//! `missing`: coarse first, nearest the middle first, never more than the cap. A failed or slow tile never blocks a frame.
use crate::healpix;
use crate::{Scene, View};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// (survey id, order, npix)
pub type TileKey = (u8, u8, u32);

/// One survey: the orders it has and the width of a tile in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Survey {
    pub id: u8,
    pub order_min: u8,
    pub order_max: u8,
    pub tile_w: u32,
    /// the pictures are LIGHT to add to what is under (the DSS detail of the pack: luminance only, black where there is no plate), not
    /// a picture to replace it: they are drawn screened (night: tinted; light theme: ink), only the finest ready tile of a place, and
    /// never over a finer replacing survey that is sharp there
    pub overlay: bool,
}

/// Most tiles drawn in a frame and most a frame asks the host for.
pub const MAX_DRAWN: usize = 520;
pub const WANT_CAP: usize = 48;
/// Coverage comes first: the whole screen is covered by tiles of ONE order that is coarse enough to need at most `COVER_CAP` of them,
/// and the nearest the middle are refined in steps of `TIER_CAP` tiles per finer order. A wide field never shows a blob of detail around
/// the middle with the rest of the sky bare (it did while the finest order was cut to the nearest tiles).
pub const COVER_CAP: usize = 128;
pub const TIER_CAP: usize = 48;
/// A ready tile that is up to this many orders finer than the field wants is still drawn (scaled down, mipmapped) while it is on the
/// screen: zooming out by a step or two never swaps a sharp picture for its soft parent. A survey that starts up to this many orders
/// finer than the field wants is kept too, for the same reason.
pub const KEEP_FINER: u32 = 2;
/// A survey that starts this many orders finer than the field wants still asks for its first order (the online colour tiles start
/// at order 5: a field a little wider than that must not fall back to the soft base the moment it passes it).
pub const ASK_FINER: i32 = 1;
/// A tile pixel may be this many screen pixels before the next order is wanted (a little blur is fine, and a high order costs).
pub const SHARPNESS: f64 = 1.25;

/// How a survey's pictures are shown: blended over what is under with `opacity`, the colours raised to `gamma` (above 1 darkens the
/// dim parts, below 1 lifts them) and multiplied by `gain`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub opacity: f64,
    pub gamma: f64,
    pub gain: f64,
}
impl Default for Tone {
    fn default() -> Self {
        Tone {
            opacity: 1.0,
            gamma: 1.0,
            gain: 1.0,
        }
    }
}

/// A survey's look, which may change with the field of view: `far` at `from_deg` wide and wider, `near` at `to_deg` and narrower,
/// eased between (no step anywhere, whoever changed the view). Equal tones: the same look at every field.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SurveyLook {
    pub far: Tone,
    pub near: Tone,
    pub from_deg: f64,
    pub to_deg: f64,
}
impl SurveyLook {
    pub fn at(&self, fov_deg: f64) -> Tone {
        if self.from_deg <= self.to_deg {
            return self.near;
        }
        let x = ((self.from_deg - fov_deg) / (self.from_deg - self.to_deg)).clamp(0.0, 1.0);
        let t = x * x * (3.0 - 2.0 * x);
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Tone {
            opacity: mix(self.far.opacity, self.near.opacity),
            gamma: mix(self.far.gamma, self.near.gamma),
            gain: mix(self.far.gain, self.near.gain),
        }
    }
}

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
    /// light to add (see `Survey::overlay`), not a picture to replace the ground with
    pub overlay: bool,
    /// the survey's look at this field
    pub tone: Tone,
    /// a see-through survey: each pixel is blended ONCE (these tiles come finest first, and a parent must not show through its
    /// child a second time)
    pub once: bool,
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
        let (e, n) = (crate::unit_vec(re, de), crate::unit_vec(ri, di));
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

/// (distance from the middle, pixel of the finest order) of a grid of screen points, row by row.
type Samples = Rc<Vec<(f64, u64)>>;
/// The unit vectors of a tile's mesh points.
type Points = Rc<Vec<[f64; 3]>>;
/// What a frame needs again and again: the screen samples of the last view, and the sky points of each tile's mesh and its
/// neighbours, which never move on the sky.
#[derive(Default)]
struct Cache {
    samples: Option<([u64; 7], Samples)>,
    meshes: HashMap<(u32, u64, u32), Points>,
    neighbours: HashMap<(u32, u64), [u64; 4]>,
}
thread_local!(static CACHE: RefCell<Cache> = RefCell::default());
/// Most tiles whose sky points are kept (about 2 KiB each) before the cache starts again.
const MESH_CACHE: usize = 2048;

/// The screen, sampled once per view: a pixel of any coarser order is a shift of the finest one (the NESTED scheme).
fn samples(view: &View) -> Samples {
    let (lat, lst) = match view.frame {
        crate::Frame::Equatorial => (f64::NAN, f64::NAN),
        crate::Frame::Horizon { lat, lst } => (lat, lst),
    };
    let key = [view.ra0, view.dec0, view.scale, view.w, view.h, lat, lst].map(f64::to_bits);
    if let Some(s) = CACHE.with(|c| {
        let c = c.borrow();
        c.samples
            .as_ref()
            .filter(|s| s.0 == key)
            .map(|s| s.1.clone())
    }) {
        return s;
    }
    let step = 20.0;
    let margin = 5;
    let (cx, cy) = (view.w / 2.0, view.h / 2.0);
    let m = view.rotation();
    // a tile is at least ~80 pixels wide, so 100 pixels past every edge finds the tile whose corner only just comes in
    let (nx, ny) = (
        (view.w / step).ceil() as i32 + margin,
        (view.h / step).ceil() as i32 + margin,
    );
    let mut out = Vec::with_capacity(((nx + margin + 1) * (ny + margin + 1)).max(0) as usize);
    for j in -margin..=ny {
        for i in -margin..=nx {
            let (x, y) = (i as f64 * step, j as f64 * step);
            let v = view.unproject_vec(&m, x, y);
            if !v.iter().all(|c| c.is_finite()) {
                continue;
            }
            let p = healpix::zphi2pix(healpix::MAX_ORDER, v[2].clamp(-1.0, 1.0), v[1].atan2(v[0]));
            let (dx, dy) = (x - cx, y - cy);
            out.push(((dx * dx + dy * dy).sqrt(), p));
        }
    }
    let out = Rc::new(out);
    CACHE.with(|c| c.borrow_mut().samples = Some((key, out.clone())));
    out
}

/// The tiles of `order` on the screen, the nearest the middle first, at most `cap`.
pub fn visible(view: &View, order: u32, cap: usize) -> Vec<u32> {
    let shift = 2 * (healpix::MAX_ORDER - order.min(healpix::MAX_ORDER));
    let mut seen: HashSet<u32> = HashSet::new();
    let mut found: Vec<(f64, u32)> = Vec::new();
    let mut last = u64::MAX;
    for &(d, fine) in samples(view).iter() {
        let p = fine >> shift;
        // neighbouring samples are mostly the same tile
        if p == last {
            continue;
        }
        last = p;
        if seen.insert(p as u32) {
            found.push((d, p as u32));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    found.truncate(cap);
    found.into_iter().map(|f| f.1).collect()
}

/// The tiles to draw and ask for, as `(rank, order, pixel)`: the cover (every visible tile of the finest order that fits `COVER_CAP`)
/// first, then, nearest the middle first, the finer tiles the field wants. `rank` is the distance rank within an order.
pub fn plan(view: &View, order: u32, order_min: u32) -> Vec<(usize, u32, u32)> {
    let mut cover = visible(view, order, usize::MAX);
    let mut ob = order;
    while cover.len() > COVER_CAP && ob > order_min {
        ob -= 1;
        cover = visible(view, ob, usize::MAX);
    }
    let mut out: Vec<(usize, u32, u32)> =
        cover.iter().enumerate().map(|(i, &p)| (i, ob, p)).collect();
    for o in ob + 1..=order {
        out.extend(
            visible(view, o, TIER_CAP)
                .into_iter()
                .enumerate()
                .map(|(i, p)| (i, o, p)),
        );
    }
    out
}

/// The mesh of a tile on the screen, or None when a point of it cannot be projected.
pub fn mesh(view: &View, order: u32, p: u64, n: u32) -> Option<Vec<[f64; 2]>> {
    let cached = CACHE.with(|c| c.borrow().meshes.get(&(order, p, n)).cloned());
    let points = cached.unwrap_or_else(|| {
        let mut points = Vec::with_capacity(((n + 1) * (n + 1)) as usize);
        for b in 0..=n {
            for a in 0..=n {
                let (ra, dec) =
                    healpix::pix_point(order, p, a as f64 / n as f64, b as f64 / n as f64);
                points.push(crate::unit_vec(ra, dec));
            }
        }
        let points = Rc::new(points);
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            if c.meshes.len() >= MESH_CACHE {
                c.meshes.clear();
                c.neighbours.clear();
            }
            c.meshes.insert((order, p, n), points.clone());
        });
        points
    });
    let m = view.rotation();
    let mut out = Vec::with_capacity(points.len());
    for v in points.iter() {
        let (x, y) = view.project_vec(&m, v)?;
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        out.push([x, y]);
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

/// Add one ready tile (with its feathered edges) to a layer once; true when it is opaque with all its edges covered, so nothing under
/// it shows.
fn push_tile(
    scene: &Scene,
    view: &View,
    s: &Survey,
    key: TileKey,
    a: f32,
    drawn: &mut HashSet<TileKey>,
    layer: &mut Vec<TileDraw>,
) -> bool {
    let oo = key.1 as u32;
    let q = key.2 as u64;
    let nb = CACHE
        .with(|c| c.borrow().neighbours.get(&(oo, q)).copied())
        .unwrap_or_else(|| {
            let nb = neighbours(oo, q);
            CACHE.with(|c| c.borrow_mut().neighbours.insert((oo, q), nb));
            nb
        });
    let mut feather = [false; 4];
    for i in 0..4 {
        feather[i] = oo > s.order_min as u32
            && scene
                .tiles_ready
                .get(&(s.id, key.1, nb[i] as u32))
                .is_none_or(|v| *v < 0.999);
    }
    let complete = a >= 0.999 && !feather.iter().any(|f| *f);
    if drawn.insert(key) {
        // the same cell count for every tile of an order, so neighbours share their edge vertices (no gap, no T-junction)
        let n = mesh_cells(oo);
        if let Some(pts) = mesh(view, oo, q, n) {
            layer.push(TileDraw {
                key,
                n,
                pts,
                alpha: (a as f64).clamp(0.0, 1.0),
                feather,
                overlay: false,
                tone: Tone::default(),
                once: false,
            });
        }
    }
    complete
}

fn tone_of(scene: &Scene, view: &View, survey: u8) -> Tone {
    let mut t = scene
        .looks
        .get(&survey)
        .map_or_else(Tone::default, |l| l.at(view.fov_deg()));
    // the host's fade by field (layers `imagery_fade`): 1 unless it asked for one
    let f = view.imagery_factor();
    if f < 1.0 {
        t.opacity *= f;
    }
    t
}

/// What to draw this frame, bottom first (a coarse ancestor, then the finer tiles over it, then the overlays).
pub fn build(scene: &Scene, view: &View) -> Vec<TileDraw> {
    let mut out: Vec<TileDraw> = Vec::new();
    if !view.layers.allsky {
        return out;
    }
    let mut order_of: Vec<&Survey> = scene.surveys.iter().collect();
    order_of.sort_by_key(|s| s.overlay); // the pictures that replace first, the light that is added after them
    let mut fine_sharp = 0u8; // the finest order a replacing survey is sharp at
    for s in order_of {
        // a survey that starts at a fine order (finer detail on top of another survey) says nothing while the screen is much coarser
        // (a step or two coarser still keeps what is loaded: see KEEP_FINER)
        if ideal_order(view, s.tile_w) + (KEEP_FINER as i32) < s.order_min as i32 {
            continue;
        }
        let tone = tone_of(scene, view, s.id);
        if tone.opacity <= 0.0 {
            continue;
        }
        let see_through = !s.overlay && tone.opacity < 1.0;
        let order = chosen_order(view, s);
        if s.overlay {
            // the finest ready tile of each place, light only: no parent under it (it would add twice), no feathered edge (it is
            // black where it has nothing), and nothing at all where a replacing survey is already as fine
            if fine_sharp >= s.order_min {
                continue;
            }
            let mut layer: Vec<TileDraw> = Vec::new();
            let vis = visible(view, order, WANT_CAP * 4);
            let visset: HashSet<u32> = vis.iter().copied().collect();
            let hi = (order + KEEP_FINER).min(s.order_max as u32);
            // the ancestors of the visible tiles, to find the ready tiles coarser than the wanted order that are on the screen
            let mut anc: HashSet<(u32, u32)> = HashSet::new();
            for &p in &vis {
                for o in s.order_min as u32..=order {
                    anc.insert((o, ((p as u64) >> (2 * (order - o))) as u32));
                }
            }
            // every ready tile of this survey on the screen, from the coarsest to KEEP_FINER orders finer than wanted ...
            let mut cand: Vec<(u32, u32, f32)> = Vec::new();
            for (&(sid, o8, q), &a) in &scene.tiles_ready {
                let o = o8 as u32;
                if sid != s.id || o < s.order_min as u32 || o > hi {
                    continue;
                }
                let on = if o >= order {
                    visset.contains(&(((q as u64) >> (2 * (o - order))) as u32))
                } else {
                    anc.contains(&(o, q))
                };
                if on {
                    cand.push((o, q, a));
                }
            }
            cand.sort_by_key(|c| (c.0, c.1));
            // ... and only the finest of each place: a coarser tile is dropped where a finer one is ready (it would add twice)
            let mut covered: HashSet<(u32, u32)> = HashSet::new();
            for &(o, q, _) in &cand {
                for k in s.order_min as u32..o {
                    covered.insert((k, ((q as u64) >> (2 * (o - k))) as u32));
                }
            }
            for (o, q, a) in cand {
                if covered.contains(&(o, q)) {
                    continue;
                }
                let key: TileKey = (s.id, o as u8, q);
                let n = mesh_cells(o);
                if let Some(pts) = mesh(view, o, q as u64, n) {
                    layer.push(TileDraw {
                        key,
                        n,
                        pts,
                        alpha: (a as f64).clamp(0.0, 1.0),
                        feather: [false; 4],
                        overlay: true,
                        tone,
                        once: false,
                    });
                }
            }
            out.extend(layer);
            continue;
        }
        let mut drawn: HashSet<TileKey> = HashSet::new();
        let mut layer: Vec<TileDraw> = Vec::new();
        let ideal = ideal_order(view, s.tile_w);
        let leaves = plan(view, order, s.order_min as u32);
        for &(rank, lo, p) in &leaves {
            // a tile that the host found absent has nothing finer under it: the chain stops above it
            let mut top = lo as i32;
            for o in s.order_min as u32..=lo {
                let q = (p as u64) >> (2 * (lo - o));
                if scene.tiles_absent.contains(&(s.id, o as u8, q as u32)) {
                    top = o as i32 - 1;
                    break;
                }
            }
            // from the finest ready tile up: a tile that is opaque with all its edges covered hides everything under it, so the
            // chain stops there; a fading tile or one with an open edge needs its parent under it
            let mut o = top;
            while o >= s.order_min as i32 {
                let q = (p as u64) >> (2 * (lo as i32 - o) as u32);
                let key: TileKey = (s.id, o as u8, q as u32);
                o -= 1;
                let Some(&a) = scene.tiles_ready.get(&key) else {
                    continue;
                };
                if !see_through
                    && rank == 0
                    && key.1 as u32 == order
                    && a >= 0.999
                    && ideal <= order as i32
                {
                    fine_sharp = fine_sharp.max(s.order_max);
                }
                let complete = push_tile(scene, view, s, key, a, &mut drawn, &mut layer);
                if complete {
                    break;
                }
            }
        }
        // ready tiles finer than the leaf that covers them stay on screen while the field zooms out (up to KEEP_FINER orders finer
        // than wanted): the finest ready tile of each place is what is drawn, the coarser ones only fill what the fine ones do not cover
        let hi = (order + KEEP_FINER).min(s.order_max as u32);
        let mut leaf_sets: HashMap<u32, HashSet<u32>> = HashMap::new();
        for &(_, lo, p) in &leaves {
            leaf_sets.entry(lo).or_default().insert(p);
        }
        let mut extra: Vec<(TileKey, f32)> = scene
            .tiles_ready
            .iter()
            .filter(|(k, _)| k.0 == s.id && k.1 as u32 <= hi && !drawn.contains(k))
            .filter(|(k, _)| {
                let o = k.1 as u32;
                leaf_sets.iter().any(|(&lo, set)| {
                    lo < o && set.contains(&(((k.2 as u64) >> (2 * (o - lo))) as u32))
                })
            })
            .map(|(k, a)| (*k, *a))
            .collect();
        extra.sort_by_key(|e| e.0);
        for (key, a) in extra {
            push_tile(scene, view, s, key, a, &mut drawn, &mut layer);
        }
        layer.sort_by_key(|t| t.key.1);
        if see_through {
            layer.reverse();
        }
        for t in &mut layer {
            t.tone = tone;
            if see_through {
                // one blend a pixel: nothing under a tile of this survey is there to fade into
                t.once = true;
                t.alpha = 1.0;
                t.feather = [false; 4];
            }
        }
        out.extend(layer);
    }
    out.truncate(MAX_DRAWN);
    out
}

/// The tiles the host should load, most useful first: for each tile that is wanted, the coarsest of its chain that is not ready
/// (so a coarse picture is there before a fine one), nearest the middle first, at most `cap`. Tiles the host is already loading
/// are the host's to filter out.
pub fn missing(scene: &Scene, view: &View, cap: usize) -> Vec<TileKey> {
    let mut out: Vec<(u8, usize, TileKey)> = Vec::new();
    let mut seen: HashSet<TileKey> = HashSet::new();
    for s in &scene.surveys {
        if ideal_order(view, s.tile_w) + ASK_FINER < s.order_min as i32
            || tone_of(scene, view, s.id).opacity <= 0.0
        {
            continue;
        }
        let order = chosen_order(view, s);
        for (rank, lo, p) in plan(view, order, s.order_min as u32) {
            for o in s.order_min as u32..=lo {
                let q = (p as u64) >> (2 * (lo - o));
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
