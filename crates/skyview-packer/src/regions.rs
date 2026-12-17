//! Where the all-sky picture is sharper than the base (`tools/pack/detail-regions.json`): which tiles of which order the pack holds
//! beyond the whole-sky base, and which source tiles of the CDS survey they are made from.
use crate::images::Target;
use crate::Res;
use serde_json::Value;
use skyview_core::healpix;
use std::collections::{BTreeMap, BTreeSet};

/// The finest order of the whole-sky base; regions add orders above it.
pub const BASE_ORDER: u32 = 5;
/// Pixels across a tile.
pub const TILE_W: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub id: String,
    pub reason: String,
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub radius_deg: f64,
    pub order: u32,
}

/// The regions of the file; `targets` expands the one of kind "targets" into a circle round each framing target.
pub fn parse(doc: &Value, targets: &[Target]) -> Res<Vec<Region>> {
    let mut out = Vec::new();
    for r in doc["regions"]
        .as_array()
        .ok_or("detail-regions.json: no regions")?
    {
        let id = r["id"].as_str().ok_or("a region has no id")?.to_string();
        let reason = r["reason"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("region {id}: a reason is required"))?
            .to_string();
        let order = r["order"]
            .as_u64()
            .ok_or_else(|| format!("region {id}: no order"))? as u32;
        if order <= BASE_ORDER || order > 10 {
            return Err(format!(
                "region {id}: order {order} must be above the base ({BASE_ORDER}) and at most 10"
            ));
        }
        if r["kind"].as_str() == Some("targets") {
            let minr = r["min_radius_arcmin"].as_f64().unwrap_or(6.0) / 60.0;
            for t in targets {
                out.push(Region {
                    id: format!("{id}:{}", t.names[0]),
                    reason: reason.clone(),
                    ra_deg: t.ra_deg,
                    dec_deg: t.dec_deg,
                    radius_deg: (t.fov_arcmin / 60.0).max(minr),
                    order,
                });
            }
        } else {
            let g = |k: &str| r[k].as_f64().ok_or_else(|| format!("region {id}: no {k}"));
            let (ra, dec, rad) = (g("ra_deg")?, g("dec_deg")?, g("radius_deg")?);
            if !(0.0..360.0).contains(&ra)
                || !(-90.0..=90.0).contains(&dec)
                || rad <= 0.0
                || rad > 60.0
            {
                return Err(format!("region {id}: out of range"));
            }
            out.push(Region {
                id,
                reason,
                ra_deg: ra,
                dec_deg: dec,
                radius_deg: rad,
                order,
            });
        }
    }
    Ok(out)
}

/// The tiles of `order` that touch the circle: a polar grid of points over the circle (and half a tile past it).
pub fn tiles_in(order: u32, ra_deg: f64, dec_deg: f64, radius_deg: f64) -> BTreeSet<u32> {
    let side = healpix::pixel_area(order).sqrt().to_degrees();
    let r = radius_deg + 0.75 * side;
    let step = side * 0.4;
    let (ra0, dec0) = (ra_deg.to_radians(), dec_deg.to_radians());
    let mut set = BTreeSet::new();
    let rings = (r / step).ceil() as i32;
    for i in 0..=rings {
        let d = (i as f64 * step).min(r).to_radians();
        let n = if i == 0 {
            1
        } else {
            ((2.0 * std::f64::consts::PI * d.sin() / step.to_radians()).ceil() as usize).max(8)
        };
        for k in 0..n {
            let b = 2.0 * std::f64::consts::PI * k as f64 / n as f64;
            // the point at distance d and bearing b from the centre
            let dec = (dec0.sin() * d.cos() + dec0.cos() * d.sin() * b.cos())
                .clamp(-1.0, 1.0)
                .asin();
            let ra = ra0 + (b.sin() * d.sin() * dec0.cos()).atan2(d.cos() - dec0.sin() * dec.sin());
            set.insert(
                healpix::ang2pix(order, ra.rem_euclid(2.0 * std::f64::consts::PI), dec) as u32,
            );
        }
    }
    set
}

/// Every tile above the base the regions ask for, with the orders between a region's finest and the base so a coarse picture is
/// always under a fine one: order -> (npix -> the ids of the regions that need it).
pub fn plan(regions: &[Region], base_order: u32) -> BTreeMap<u32, BTreeMap<u32, Vec<String>>> {
    let mut out: BTreeMap<u32, BTreeMap<u32, Vec<String>>> = BTreeMap::new();
    for r in regions {
        // the tiles of every order a region has: the circle's own, their ancestors, and then every child of each of those, so that
        // a coarser tile that has a finer tile under it has ALL its finer tiles (an overlay draws only the finest tile of a place)
        let mut sets: BTreeMap<u32, std::collections::BTreeSet<u32>> = BTreeMap::new();
        for o in base_order + 1..=r.order {
            sets.insert(
                o,
                tiles_in(o, r.ra_deg, r.dec_deg, r.radius_deg)
                    .into_iter()
                    .collect(),
            );
        }
        for o in (base_order + 2..=r.order).rev() {
            let parents: Vec<u32> = sets[&o].iter().map(|p| p >> 2).collect();
            sets.get_mut(&(o - 1)).unwrap().extend(parents);
        }
        for o in base_order + 1..r.order {
            let kids: Vec<u32> = sets[&o]
                .iter()
                .flat_map(|p| (0..4).map(move |k| p * 4 + k))
                .collect();
            sets.get_mut(&(o + 1)).unwrap().extend(kids);
        }
        for (o, ps) in sets {
            for p in ps {
                let e = out.entry(o).or_default().entry(p).or_default();
                if !e.contains(&r.id) && e.len() < 3 {
                    e.push(r.id.clone());
                }
            }
        }
    }
    out
}

/// The order of the CDS tiles a tile of `order` is made from: 512-pixel tiles of order `order - 3` (one source pixel per tile
/// pixel at best), but the survey is fetched at order 3 at least.
pub fn source_order(order: u32) -> u32 {
    order.saturating_sub(3).max(3)
}
/// The CDS source tile (order, npix) of a tile: the tile that contains it.
pub fn source_of(order: u32, p: u32) -> (u32, u32) {
    let k = source_order(order);
    (k, (p as u64 >> (2 * (order - k))) as u32)
}
