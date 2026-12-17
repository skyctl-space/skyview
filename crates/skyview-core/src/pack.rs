//! The data interface: the core never reads a file. A host hands it a `Pack` (stars, segments, names).
//! `SyntheticPack` is the seeded generator used by tests and examples; `BinPack` is a tiny binary format a real pack can use.
use std::f64::consts::PI;

#[derive(Clone, Debug, PartialEq)]
pub struct StarRec {
    pub id: u32,
    pub ra: f64,
    pub dec: f64,
    pub mag: f64,
    /** spectral class 0..6 = O B A F G K M */
    pub class: u8,
    pub name: Option<String>,
}

pub trait Pack {
    fn stars(&self) -> Vec<StarRec>;
    /// constellation-like segments as pairs of star ids
    fn segments(&self) -> Vec<(u32, u32)>;
}

/// mulberry32: tiny, portable, specified bit for bit.
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed)
    }
    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }
    pub fn f64(&mut self) -> f64 {
        self.next_u32() as f64 / 4_294_967_296.0
    }
}

pub struct SyntheticPack {
    pub seed: u32,
    pub n_stars: usize,
    pub n_segments: usize,
    pub n_named: usize,
}
impl Default for SyntheticPack {
    fn default() -> Self {
        SyntheticPack {
            seed: 20_261_216,
            n_stars: 20_000,
            n_segments: 100,
            n_named: 60,
        }
    }
}

fn ang_sep(a: &StarRec, b: &StarRec) -> f64 {
    (a.dec.sin() * b.dec.sin() + a.dec.cos() * b.dec.cos() * (a.ra - b.ra).cos())
        .clamp(-1.0, 1.0)
        .acos()
}

impl SyntheticPack {
    fn sorted(&self) -> Vec<StarRec> {
        let mut r = Rng::new(self.seed);
        let (mmin, mmax) = (-1.0f64, 8.0f64);
        let span = 10f64.powf(0.5 * (mmax - mmin)) - 1.0;
        let mut v: Vec<StarRec> = (0..self.n_stars)
            .map(|i| {
                let ra = r.f64() * 2.0 * PI;
                let dec = (r.f64() * 2.0 - 1.0).asin();
                let mag = mmin + 2.0 * (1.0 + r.f64() * span).log10();
                let class = (r.next_u32() % 7) as u8;
                StarRec {
                    id: 10_000 + i as u32,
                    ra,
                    dec,
                    mag,
                    class,
                    name: None,
                }
            })
            .collect();
        v.sort_by(|a, b| {
            a.mag
                .partial_cmp(&b.mag)
                .unwrap()
                .then(a.ra.partial_cmp(&b.ra).unwrap())
        });
        v
    }
}
impl Pack for SyntheticPack {
    fn stars(&self) -> Vec<StarRec> {
        let mut v = self.sorted();
        for s in v.iter_mut().take(self.n_named) {
            s.name = Some(format!("HIP {}", s.id));
        }
        v
    }
    fn segments(&self) -> Vec<(u32, u32)> {
        let v = self.sorted();
        (0..self.n_segments.min(v.len()))
            .map(|i| {
                let j = (0..300.min(v.len()))
                    .filter(|&j| j != i)
                    .min_by(|&a, &b| {
                        ang_sep(&v[i], &v[a])
                            .partial_cmp(&ang_sep(&v[i], &v[b]))
                            .unwrap()
                    })
                    .unwrap();
                (v[i].id, v[j].id)
            })
            .collect()
    }
}

/// "SVP1", u32 n_stars, n x (u32 id, f32 ra_deg, f32 dec_deg, f32 mag, u8 class), u32 n_segments, n x (u32, u32). Little endian.
pub struct BinPack {
    stars: Vec<StarRec>,
    segs: Vec<(u32, u32)>,
}
impl BinPack {
    pub fn parse(b: &[u8]) -> Result<BinPack, String> {
        if b.len() < 12 || &b[0..4] != b"SVP1" {
            return Err("not an SVP1 pack".into());
        }
        let u32at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let f32at = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let n = u32at(4) as usize;
        let mut o = 8;
        // checked arithmetic: on wasm32 `n * 17` of a hostile count would wrap and pass the length check
        let need = n
            .checked_mul(17)
            .and_then(|x| x.checked_add(o + 4))
            .ok_or("truncated")?;
        if b.len() < need {
            return Err("truncated".into());
        }
        let mut stars = Vec::with_capacity(n);
        for _ in 0..n {
            let (ra, dec, mag) = (f32at(o + 4), f32at(o + 8), f32at(o + 12));
            if !(ra.is_finite() && dec.is_finite() && mag.is_finite()) {
                return Err("a star has a number that is not finite".into());
            }
            stars.push(StarRec {
                id: u32at(o),
                ra: (ra as f64).to_radians(),
                dec: (dec as f64).to_radians(),
                mag: mag as f64,
                class: b[o + 16],
                name: None,
            });
            o += 17;
        }
        let m = u32at(o) as usize;
        o += 4;
        if m.checked_mul(8)
            .and_then(|x| x.checked_add(o))
            .is_none_or(|need| b.len() < need)
        {
            return Err("truncated segments".into());
        }
        let segs = (0..m)
            .map(|k| (u32at(o + 8 * k), u32at(o + 8 * k + 4)))
            .collect();
        Ok(BinPack { stars, segs })
    }
    pub fn write(stars: &[StarRec], segs: &[(u32, u32)]) -> Vec<u8> {
        let mut o = b"SVP1".to_vec();
        o.extend((stars.len() as u32).to_le_bytes());
        for s in stars {
            o.extend(s.id.to_le_bytes());
            o.extend((s.ra.to_degrees() as f32).to_le_bytes());
            o.extend((s.dec.to_degrees() as f32).to_le_bytes());
            o.extend((s.mag as f32).to_le_bytes());
            o.push(s.class);
        }
        o.extend((segs.len() as u32).to_le_bytes());
        for (a, b) in segs {
            o.extend(a.to_le_bytes());
            o.extend(b.to_le_bytes());
        }
        o
    }
}
impl Pack for BinPack {
    fn stars(&self) -> Vec<StarRec> {
        self.stars.clone()
    }
    fn segments(&self) -> Vec<(u32, u32)> {
        self.segs.clone()
    }
}
