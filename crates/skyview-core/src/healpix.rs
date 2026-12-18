//! HEALPix, NESTED scheme, written from the published maths (Gorski et al. 2005): the sphere in 12 base faces, each cut into
//! `nside x nside` equal-area pixels (`nside = 2^order`), a pixel's index being `face * nside^2 + (bits of ix interleaved with the
//! bits of iy)`. On top of the usual point-to-pixel and pixel-to-point functions this has the continuous map from a face's unit
//! square to the sphere (`face_to_ang`), which is what a picture tile needs: a tile is one pixel of a coarse order, and its own
//! picture pixels are the finer pixels inside it, so a tile is drawn as a mesh of points of that continuous map.
//!
//! Angles are radians; `ra` is in 0..2pi, `dec` in -pi/2..pi/2. Orders up to `MAX_ORDER` (nside 8192, 805 million pixels).
use std::f64::consts::PI;

pub const MAX_ORDER: u32 = 13;

pub fn nside(order: u32) -> u64 {
    1u64 << order
}
pub fn npix(order: u32) -> u64 {
    12 * nside(order) * nside(order)
}
/// Spread the bits of `v` to the even bit positions.
fn spread(v: u64) -> u64 {
    let mut x = v & 0xffff_ffff;
    x = (x | (x << 16)) & 0x0000_ffff_0000_ffff;
    x = (x | (x << 8)) & 0x00ff_00ff_00ff_00ff;
    x = (x | (x << 4)) & 0x0f0f_0f0f_0f0f_0f0f;
    x = (x | (x << 2)) & 0x3333_3333_3333_3333;
    x = (x | (x << 1)) & 0x5555_5555_5555_5555;
    x
}
/// The inverse of `spread`: gather the even bits.
fn compact(v: u64) -> u64 {
    let mut x = v & 0x5555_5555_5555_5555;
    x = (x | (x >> 1)) & 0x3333_3333_3333_3333;
    x = (x | (x >> 2)) & 0x0f0f_0f0f_0f0f_0f0f;
    x = (x | (x >> 4)) & 0x00ff_00ff_00ff_00ff;
    x = (x | (x >> 8)) & 0x0000_ffff_0000_ffff;
    x = (x | (x >> 16)) & 0x0000_0000_ffff_ffff;
    x
}

/// (face, ix, iy) of a pixel index.
pub fn pix2xyf(order: u32, p: u64) -> (u32, u64, u64) {
    let n2 = 2 * order;
    let low = p & ((1u64 << n2) - 1);
    ((p >> n2) as u32, compact(low), compact(low >> 1))
}
/// The pixel index of (face, ix, iy), the inverse of `pix2xyf`.
pub fn xyf2pix(order: u32, face: u32, ix: u64, iy: u64) -> u64 {
    ((face as u64) << (2 * order)) | spread(ix) | (spread(iy) << 1)
}

/// The pixel of the point (ra, dec).
pub fn ang2pix(order: u32, ra: f64, dec: f64) -> u64 {
    zphi2pix(order, dec.sin(), ra)
}
/// `ang2pix` from the sine of the declination (the z of a unit vector).
pub fn zphi2pix(order: u32, z: f64, ra: f64) -> u64 {
    let ns = nside(order) as f64;
    let nsi = nside(order) as i64;
    let za = z.abs();
    let tt = ra.rem_euclid(2.0 * PI) * 2.0 / PI; // 0..4
    let (face, ix, iy);
    if za <= 2.0 / 3.0 {
        let t1 = ns * (0.5 + tt);
        let t2 = ns * z * 0.75;
        let jp = (t1 - t2).floor() as i64;
        let jm = (t1 + t2).floor() as i64;
        let ifp = jp.div_euclid(nsi);
        let ifm = jm.div_euclid(nsi);
        face = if ifp == ifm {
            if ifp == 4 {
                4
            } else {
                ifp + 4
            }
        } else if ifp < ifm {
            ifp
        } else {
            ifm + 8
        };
        ix = jm.rem_euclid(nsi);
        iy = nsi - jp.rem_euclid(nsi) - 1;
    } else {
        let ntt = (tt.floor() as i64).min(3);
        let tp = tt - ntt as f64;
        let tmp = ns * (3.0 * (1.0 - za)).sqrt();
        let jp = ((tp * tmp).floor() as i64).min(nsi - 1);
        let jm = (((1.0 - tp) * tmp).floor() as i64).min(nsi - 1);
        if z >= 0.0 {
            face = ntt;
            ix = nsi - jm - 1;
            iy = nsi - jp - 1;
        } else {
            face = ntt + 8;
            ix = jp;
            iy = jm;
        }
    }
    xyf2pix(order, face as u32, ix as u64, iy as u64)
}

const JRLL: [f64; 12] = [2.0, 2.0, 2.0, 2.0, 3.0, 3.0, 3.0, 3.0, 4.0, 4.0, 4.0, 4.0];
const JPLL: [f64; 12] = [1.0, 3.0, 5.0, 7.0, 0.0, 2.0, 4.0, 6.0, 1.0, 3.0, 5.0, 7.0];

/// The sky point at (x, y), each in 0..1, over the whole of `face`: the continuous map the pixels sample.
pub fn face_to_ang(face: u32, x: f64, y: f64) -> (f64, f64) {
    let f = (face % 12) as usize;
    let jr = JRLL[f] - x - y;
    let (nr, z);
    if jr < 1.0 {
        nr = jr;
        z = 1.0 - nr * nr / 3.0;
    } else if jr > 3.0 {
        nr = 4.0 - jr;
        z = nr * nr / 3.0 - 1.0;
    } else {
        nr = 1.0;
        z = (2.0 - jr) * 2.0 / 3.0;
    }
    let mut tmp = JPLL[f] * nr + x - y;
    if tmp < 0.0 {
        tmp += 8.0;
    }
    if tmp >= 8.0 {
        tmp -= 8.0;
    }
    let phi = if nr < 1e-15 { 0.0 } else { PI / 4.0 / nr * tmp };
    (phi, z.clamp(-1.0, 1.0).asin())
}

/// The sky point at (u, v), each in 0..1, inside pixel `p` of `order`; `u` runs along the pixel's `ix` and `v` along its `iy`.
pub fn pix_point(order: u32, p: u64, u: f64, v: f64) -> (f64, f64) {
    let (face, ix, iy) = pix2xyf(order, p);
    let n = nside(order) as f64;
    face_to_ang(face, (ix as f64 + u) / n, (iy as f64 + v) / n)
}
/// The centre of pixel `p`.
pub fn pix2ang(order: u32, p: u64) -> (f64, f64) {
    pix_point(order, p, 0.5, 0.5)
}
/// The parent of pixel `p` one order up.
pub fn parent(p: u64) -> u64 {
    p >> 2
}
/// The area of one pixel in steradians.
pub fn pixel_area(order: u32) -> f64 {
    4.0 * PI / npix(order) as f64
}
