//! The detail regions file: what it asks for, and that a fine tile always has its coarser parents.
use skyview_core::healpix;
use skyview_packer::regions::*;

fn doc(s: &str) -> serde_json::Value {
    serde_json::from_str(s).unwrap()
}

#[test]
fn the_shipped_file_parses_and_every_region_has_a_reason() {
    let d: serde_json::Value =
        serde_json::from_str(include_str!("../../../tools/pack/detail-regions.json")).unwrap();
    let r = parse(&d, &[]).unwrap();
    // the one region of kind targets expands to nothing without the objects; its reason is checked on parsing
    assert!(r.is_empty());
    assert!(d["regions"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["reason"].as_str().is_some_and(|t| !t.is_empty())));
}

#[test]
fn a_region_without_a_reason_or_with_a_base_order_is_refused() {
    assert!(parse(
        &doc(r#"{"regions":[{"id":"a","ra_deg":1,"dec_deg":1,"radius_deg":1,"order":6}]}"#),
        &[]
    )
    .is_err());
    assert!(parse(&doc(r#"{"regions":[{"id":"a","reason":"x","ra_deg":1,"dec_deg":1,"radius_deg":1,"order":0}]}"#), &[]).is_err());
    assert!(parse(&doc(r#"{"regions":[{"id":"a","reason":"x","ra_deg":1,"dec_deg":99,"radius_deg":1,"order":6}]}"#), &[]).is_err());
}

#[test]
fn the_plan_covers_the_circle_and_has_every_orders_parent() {
    let regs = parse(&doc(r#"{"regions":[{"id":"m42","reason":"x","ra_deg":83.8,"dec_deg":-5.4,"radius_deg":1.5,"order":8}]}"#), &[]).unwrap();
    let plan = plan(&regs, 4);
    assert_eq!(plan.keys().copied().collect::<Vec<_>>(), vec![5, 6, 7, 8]);
    // every point of the circle is in a tile of the finest order
    for k in 0..360 {
        for d in [0.0, 0.7, 1.4] {
            let (ra, dec) = (
                83.8f64 + d * (k as f64).to_radians().cos() / (-5.4f64).to_radians().cos(),
                -5.4 + d * (k as f64).to_radians().sin(),
            );
            let p = healpix::ang2pix(8, ra.to_radians(), dec.to_radians()) as u32;
            assert!(plan[&8].contains_key(&p), "({ra}, {dec})");
        }
    }
    // each tile's parent is in the plan, down to order 5
    for o in 6..=8u32 {
        for p in plan[&o].keys() {
            assert!(
                plan[&(o - 1)].contains_key(&(p >> 2)),
                "order {o} tile {p} has no parent"
            );
        }
    }
}

#[test]
fn the_source_tile_is_the_one_that_contains_it() {
    assert_eq!(source_order(5), 3);
    assert_eq!(source_order(6), 3);
    assert_eq!(source_order(8), 5);
    let (k, n) = source_of(8, 123_456);
    assert_eq!((k, n), (5, 123_456 >> 6));
    assert_eq!(source_of(5, 1000), (3, 1000 >> 4));
}
