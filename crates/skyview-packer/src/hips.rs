//! The all-sky tiles (ADR 0016): the CDS DSS2 colour HiPS at order 3 (768 tiles of 512 x 512, 4096 pixels across a base face) is
//! resampled into tiles of any order up to `order_max` and any width `tile_w` (a power of two with `2^order_max * tile_w <= 4096`),
//! the low orders made from the finer ones, and written as `SVTL` files (WebP). Deterministic: integer box filters only.
use crate::Res;
use skyview_core::healpix;
use skyview_core::packfmt::tiles;
use std::collections::HashMap;

pub const SRC_ORDER: u32 = 3;
pub const SRC_W: usize = 512;
pub const SRC_NSIDE: usize = (1 << SRC_ORDER) * SRC_W;
/// Source tiles the packer keeps decoded at once.
const KEEP: usize = 24;

/// Decode a tile's JPEG to RGB (SRC_W x SRC_W).
pub fn decode(b: &[u8]) -> Res<Vec<u8>> {
    let mut d = jpeg_decoder::Decoder::new(b);
    let px = d.decode().map_err(|e| format!("jpeg: {e}"))?;
    let i = d.info().ok_or("jpeg: no info")?;
    if i.width as usize != SRC_W || i.height as usize != SRC_W || px.len() != SRC_W * SRC_W * 3 {
        return Err(format!(
            "jpeg: {}x{} is not a {SRC_W} square RGB tile",
            i.width, i.height
        ));
    }
    Ok(px)
}

/// The source: `jpeg(order, npix)` gives the bytes of the CDS tile.
pub type Jpegs<'a> = &'a dyn Fn(u32, u32) -> Res<Vec<u8>>;
pub struct Source<'a> {
    jpeg: Jpegs<'a>,
    cache: HashMap<(u32, u32), Vec<u8>>,
    order: Vec<(u32, u32)>,
}
impl<'a> Source<'a> {
    pub fn new(jpeg: Jpegs<'a>) -> Self {
        Source {
            jpeg,
            cache: HashMap::new(),
            order: Vec::new(),
        }
    }
    fn tile(&mut self, k: u32, n: u32) -> Res<&Vec<u8>> {
        if !self.cache.contains_key(&(k, n)) {
            if self.order.len() >= KEEP {
                let old = self.order.remove(0);
                self.cache.remove(&old);
            }
            let px = decode(&(self.jpeg)(k, n)?)?;
            self.cache.insert((k, n), px);
            self.order.push((k, n));
        }
        Ok(&self.cache[&(k, n)])
    }
}

/// A tile of `order <= SRC_ORDER + log2(...)` straight from the source: each of its `w x w` pixels is the mean of a `k x k` block.
pub fn from_source(src: &mut Source, order: u32, p: u64, w: usize, sk: u32) -> Res<Vec<u8>> {
    let nside = 1usize << order;
    let src_nside = (1usize << sk) * SRC_W;
    if nside * w > src_nside || !src_nside.is_multiple_of(nside * w) {
        return Err(format!(
            "order {order} at width {w} is finer than the source order {sk}"
        ));
    }
    let k = src_nside / (nside * w);
    let (face, ix, iy) = healpix::pix2xyf(order, p);
    let (x0, y0) = (ix as usize * w * k, iy as usize * w * k);
    let mut out = vec![0u8; w * w * 3];
    for r in 0..w {
        for c in 0..w {
            let mut acc = [0u32; 3];
            // the k x k block lies inside one source tile (k is a power of two of at most SRC_W and the block is aligned)
            let (sx, sy) = (x0 + r * k, y0 + c * k);
            let tp = healpix::xyf2pix(sk, face, (sx / SRC_W) as u64, (sy / SRC_W) as u64) as u32;
            let t = src.tile(sk, tp)?;
            for dr in 0..k {
                let base = (((sx + dr) % SRC_W) * SRC_W + sy % SRC_W) * 3;
                for dc in 0..k {
                    for i in 0..3 {
                        acc[i] += t[base + dc * 3 + i] as u32;
                    }
                }
            }
            let o = (r * w + c) * 3;
            for i in 0..3 {
                out[o + i] = ((acc[i] + (k * k) as u32 / 2) / (k * k) as u32) as u8;
            }
        }
    }
    Ok(out)
}

/// The four children (nested order 0..3: bit 0 is the row half, bit 1 the column half) made one tile of the same width.
fn from_children(kids: [&Vec<u8>; 4], w: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * w * 3];
    for r in 0..w {
        for c in 0..w {
            let mut acc = [0u32; 3];
            for dr in 0..2 {
                for dc in 0..2 {
                    let (rr, cc) = (2 * r + dr, 2 * c + dc);
                    let kid = kids[(rr / w) | ((cc / w) << 1)];
                    let o = ((rr % w) * w + cc % w) * 3;
                    for i in 0..3 {
                        acc[i] += kid[o + i] as u32;
                    }
                }
            }
            let o = (r * w + c) * 3;
            for i in 0..3 {
                out[o + i] = ((acc[i] + 2) / 4) as u8;
            }
        }
    }
    out
}

pub fn encode(rgb: &[u8], w: usize, quality: f32) -> Vec<u8> {
    webp::Encoder::from_rgb(rgb, w as u32, w as u32)
        .encode(quality)
        .to_vec()
}

/// Build the tile files: orders `0..=order_max` of width `w`; the orders up to `split` go in the first (coarse) file, the rest in
/// the second. `jpeg(n)` gives the bytes of the CDS order-3 tile `n`. Returns the encoded tiles by (order, npix), coarse first.
pub fn build(jpeg: Jpegs, order_max: u32, w: usize, quality: f32) -> Res<Vec<(u8, u32, Vec<u8>)>> {
    if !w.is_power_of_two()
        || w < 4
        || (1usize << order_max) * w > SRC_NSIDE
        || (1usize << order_max) * w < SRC_NSIDE / SRC_W
    {
        return Err(format!("order {order_max} at width {w} needs more than the source's {SRC_NSIDE} pixels across a face"));
    }
    let mut src = Source::new(jpeg);
    build_with(
        &mut |p| from_source(&mut src, order_max, p, w, SRC_ORDER),
        order_max,
        w,
        quality,
    )
}

/// The whole-sky base: orders `0..=order_max` of width `w`; the finest order is made by `finest(npix)`, the coarser ones from it,
/// four children to a parent. Returns the encoded tiles by (order, npix).
pub fn build_with(
    finest: &mut dyn FnMut(u64) -> Res<Vec<u8>>,
    order_max: u32,
    w: usize,
    quality: f32,
) -> Res<Vec<(u8, u32, Vec<u8>)>> {
    let mut out: Vec<(u8, u32, Vec<u8>)> = Vec::new();
    let n_max = healpix::npix(order_max);
    let mut cur: Vec<(u64, Vec<u8>)> = Vec::with_capacity(n_max as usize);
    for p in 0..n_max {
        cur.push((p, finest(p)?));
    }
    for o in (0..=order_max).rev() {
        for (p, px) in &cur {
            out.push((o as u8, *p as u32, encode(px, w, quality)));
        }
        if o == 0 {
            break;
        }
        let mut next: Vec<(u64, Vec<u8>)> = Vec::with_capacity(cur.len() / 4);
        for q in cur.chunks(4) {
            next.push((
                q[0].0 >> 2,
                from_children([&q[0].1, &q[1].1, &q[2].1, &q[3].1], w),
            ));
        }
        cur = next;
    }
    out.sort_by_key(|t| (t.0, t.1));
    Ok(out)
}

/// The tile files for a pack: (file name, bytes), the orders up to `split` first.
pub fn files(
    tiles_: &[(u8, u32, Vec<u8>)],
    order_max: u32,
    w: usize,
    split: u32,
) -> Vec<(String, Vec<u8>)> {
    let coarse: Vec<_> = tiles_
        .iter()
        .filter(|t| t.0 as u32 <= split)
        .cloned()
        .collect();
    let fine: Vec<_> = tiles_
        .iter()
        .filter(|t| t.0 as u32 > split)
        .cloned()
        .collect();
    let mut v = vec![(
        "tiles-dss2c-0.svt".to_string(),
        tiles::write(0, split.min(order_max) as u8, w as u16, &coarse),
    )];
    if !fine.is_empty() {
        v.push((
            "tiles-dss2c-1.svt".to_string(),
            tiles::write(split as u8 + 1, order_max as u8, w as u16, &fine),
        ));
    }
    v
}

/// One detail tile with the first region that asked for it.
pub struct RegionTile {
    pub order: u8,
    pub npix: u32,
    pub region: String,
    pub bytes: Vec<u8>,
}

/// The tiles the regions ask for (`regions::plan`), each made by `make(order, npix)`, coarse orders first.
pub fn build_regions_with(
    plan: &std::collections::BTreeMap<u32, std::collections::BTreeMap<u32, Vec<String>>>,
    w: usize,
    quality: f32,
    make: &mut dyn FnMut(u32, u32) -> Res<Vec<u8>>,
) -> Res<Vec<RegionTile>> {
    let mut out = Vec::new();
    for (&o, tiles_) in plan {
        for (&p, who) in tiles_ {
            let px = make(o, p)?;
            out.push(RegionTile {
                order: o as u8,
                npix: p,
                region: who[0].clone(),
                bytes: encode(&px, w, quality),
            });
        }
    }
    Ok(out)
}

/// The same from the CDS tiles (local evaluation).
pub fn build_regions(
    jpeg: Jpegs,
    plan: &std::collections::BTreeMap<u32, std::collections::BTreeMap<u32, Vec<String>>>,
    w: usize,
    quality: f32,
) -> Res<Vec<RegionTile>> {
    let mut src = Source::new(jpeg);
    build_regions_with(plan, w, quality, &mut |o, p| {
        from_source(&mut src, o, p as u64, w, crate::regions::source_order(o))
    })
}
