//! The Gaia map's frame: equatorial ICRS to the map's galactic pixels, checked against landmarks whose positions are known.
use skyview_packer::gaia::*;

fn xy(ra: f64, dec: f64) -> (f64, f64) {
    map_xy(ra.to_radians(), dec.to_radians(), 16000, 8000)
}

#[test]
fn the_galactic_centre_is_in_the_middle_of_the_map_and_the_pole_is_at_the_top() {
    let (x, y) = xy(266.405, -28.936);
    assert!(
        (x - 8000.0).abs() < 6.0 && (y - 4000.0).abs() < 6.0,
        "Sgr A*: {x} {y}"
    );
    let (_, y) = xy(192.859, 27.128);
    assert!(y < 3.0, "the north galactic pole: {y}");
    let (_, y) = xy(12.859, -27.128);
    assert!(y > 7997.0, "the south galactic pole: {y}");
}

#[test]
fn the_magellanic_clouds_and_orion_are_where_the_picture_shows_them() {
    // longitude grows to the left: the LMC (l 280.5, b -32.9) is right of the middle and below it (seen in the map at about
    // 72 percent across and 68 percent down), the SMC (l 302.8, b -44.3) a little nearer the middle and lower
    let (x, y) = xy(80.894, -69.756);
    assert!(
        (x / 16000.0 - 0.721).abs() < 0.004 && (y / 8000.0 - 0.683).abs() < 0.004,
        "LMC {x} {y}"
    );
    let (x, y) = xy(13.187, -72.829);
    assert!(
        (x / 16000.0 - 0.659).abs() < 0.004 && (y / 8000.0 - 0.746).abs() < 0.004,
        "SMC {x} {y}"
    );
    // the Orion Nebula (l 209.0, b -19.4) is left of the middle's antipode: 92 percent across
    let (x, y) = xy(83.82, -5.39);
    assert!(
        (x / 16000.0 - 0.919).abs() < 0.004 && (y / 8000.0 - 0.608).abs() < 0.004,
        "M 42 {x} {y}"
    );
}
