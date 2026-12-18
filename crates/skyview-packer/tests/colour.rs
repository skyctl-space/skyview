//! The DSS2 colour pack (ADR 0016, addendum): which tiles, their paths, and what travels with them.
use skyview_packer::colour;

#[test]
fn the_whole_sky_to_the_base_order_and_only_round_the_targets_above_it() {
    let set = colour::tiles(1, 3, &[(83.8, -5.4, 0.1)]);
    let at = |o: u32| set.iter().filter(|t| t.0 == o).count();
    assert_eq!((at(0), at(1)), (12, 48));
    assert!(at(2) >= 1 && at(3) >= 1 && at(3) < 16);
    // a finer tile always has its parent
    for &(o, n) in set.iter().filter(|t| t.0 > 0) {
        assert!(set.contains(&(o - 1, n >> 2)), "{o}/{n}");
    }
}

#[test]
fn the_layout_is_the_hips_one_and_the_copy_says_it_must_not_be_copied_again() {
    assert_eq!(
        colour::path(5, 12_281, "webp"),
        "Norder5/Dir10000/Npix12281.webp"
    );
    let p = colour::properties(5);
    assert!(p.contains("hips_status          = public partial unclonable\n"));
    assert!(p.contains("hips_license         = ODbL-1.0\n"));
    let set = colour::tiles(0, 1, &[(10.0, 10.0, 0.1)]);
    let m: serde_json::Value = serde_json::from_str(&colour::manifest(&set, 0, 7, 85.0)).unwrap();
    assert_eq!(m["spdx"], "CC-BY-NC-SA-4.0");
    assert_eq!(m["non_commercial"], true);
    assert_eq!(m["credit"], colour::CREDIT);
    assert_eq!(m["order_max"], 1);
    assert!(!m["above_base"]["1"].as_array().unwrap().is_empty());
}

#[test]
fn a_tile_that_is_not_a_512_jpeg_is_refused() {
    assert!(colour::convert(b"not a picture", 85.0).is_err());
}
