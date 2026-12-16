//! HEALPix NESTED indexing (Gorski et al. 2005, the published algorithm), written from the maths. Used to slice stars into
//! equal-area tiles. `order` 0..=MAX_ORDER; `nside = 2^order`; `12 * 4^order` tiles.
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub const MAX_ORDER: u8 = 9;
pub fn npix(order: u8) -> u32 {
    12u32 << (2 * order as u32)
}
fn spread(v: u32) -> u32 {
    // bits of v to the even positions
    let mut x = v & 0xFFFF;
    x = (x | (x << 8)) & 0x00FF_00FF;
    x = (x | (x << 4)) & 0x0F0F_0F0F;
    x = (x | (x << 2)) & 0x3333_3333;
    x = (x | (x << 1)) & 0x5555_5555;
    x
}
fn compact(v: u32) -> u32 {
    let mut x = v & 0x5555_5555;
    x = (x | (x >> 1)) & 0x3333_3333;
    x = (x | (x >> 2)) & 0x0F0F_0F0F;
    x = (x | (x >> 4)) & 0x00FF_00FF;
    x = (x | (x >> 8)) & 0x0000_FFFF;
    x
}

/// Tile index of a sky point in degrees. Out-of-range inputs are wrapped/clamped; NaN gives tile 0.
pub fn ang2pix_nest(order: u8, ra_deg: f64, dec_deg: f64) -> u32 {
    if !(ra_deg.is_finite() && dec_deg.is_finite()) {
        return 0;
    }
    let order = order.min(MAX_ORDER);
    let nside = 1i64 << order;
    let z = dec_deg.clamp(-90.0, 90.0).to_radians().sin();
    let phi = ra_deg.rem_euclid(360.0).to_radians();
    let za = z.abs();
    let tt = phi.rem_euclid(TAU) * 2.0 / PI; // [0,4)
    let (face, ix, iy);
    if za <= 2.0 / 3.0 {
        let t1 = nside as f64 * (0.5 + tt);
        let t2 = nside as f64 * z * 0.75;
        let jp = (t1 - t2).floor() as i64;
        let jm = (t1 + t2).floor() as i64;
        let ifp = jp.div_euclid(nside);
        let ifm = jm.div_euclid(nside);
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
        ix = jm & (nside - 1);
        iy = nside - (jp & (nside - 1)) - 1;
    } else {
        let ntt = (tt.floor() as i64).min(3);
        let tp = tt - ntt as f64;
        let tmp = nside as f64 * (3.0 * (1.0 - za)).max(0.0).sqrt();
        let jp = ((tp * tmp).floor() as i64).min(nside - 1);
        let jm = (((1.0 - tp) * tmp).floor() as i64).min(nside - 1);
        if z >= 0.0 {
            face = ntt;
            ix = nside - jm - 1;
            iy = nside - jp - 1;
        } else {
            face = ntt + 8;
            ix = jp;
            iy = jm;
        }
    }
    let face = face.clamp(0, 11) as u32;
    let (ix, iy) = (ix.clamp(0, nside - 1) as u32, iy.clamp(0, nside - 1) as u32);
    (face << (2 * order as u32)) | spread(ix) | (spread(iy) << 1)
}

/// Centre of a tile, in degrees `(ra, dec)`. A tile index out of range is wrapped into range.
pub fn pix2ang_nest(order: u8, pix: u32) -> (f64, f64) {
    const JRLL: [i64; 12] = [2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4];
    const JPLL: [i64; 12] = [1, 3, 5, 7, 0, 2, 4, 6, 1, 3, 5, 7];
    let order = order.min(MAX_ORDER);
    let nside = 1i64 << order;
    let pix = pix % npix(order);
    let face = (pix >> (2 * order as u32)) as usize;
    let ipf = pix & ((1u32 << (2 * order as u32)) - 1);
    let (ix, iy) = (compact(ipf) as i64, compact(ipf >> 1) as i64);
    let jr = JRLL[face] * nside - ix - iy - 1;
    let fact2 = 4.0 / (12.0 * (nside * nside) as f64);
    let (nr, z, kshift);
    if jr < nside {
        nr = jr;
        z = 1.0 - (nr * nr) as f64 * fact2;
        kshift = 0;
    } else if jr > 3 * nside {
        nr = 4 * nside - jr;
        z = (nr * nr) as f64 * fact2 - 1.0;
        kshift = 0;
    } else {
        nr = nside;
        z = (2 * nside - jr) as f64 * (2 * nside) as f64 * fact2;
        kshift = (jr - nside) & 1;
    }
    let nl4 = 4 * nside;
    let mut jp = (JPLL[face] * nr + ix - iy + 1 + kshift).div_euclid(2);
    if jp > nl4 {
        jp -= nl4;
    }
    if jp < 1 {
        jp += nl4;
    }
    let phi = (jp as f64 - (kshift + 1) as f64 * 0.5) * (FRAC_PI_2 / nr as f64);
    (
        phi.to_degrees().rem_euclid(360.0),
        z.clamp(-1.0, 1.0).asin().to_degrees(),
    )
}
