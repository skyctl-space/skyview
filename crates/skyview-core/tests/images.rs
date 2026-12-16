//! The image file (`SVIM`): round trips, determinism, the WCS, and bad input (a bad WCS or a huge size is an error, never a panic
//! and never a wild placement).
use proptest::prelude::*;
use skyview_core::packfmt::images::*;
use skyview_core::packfmt::*;

/// A small lossless WebP made in the test (licence-free): a gradient with a bright dot.
fn webp(w: u32, h: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            px.push(((x * 255 / w.max(1)) as u8).wrapping_add((y % 7) as u8));
        }
    }
    let mut out = Vec::new();
    image_webp::WebPEncoder::new(&mut out)
        .encode(&px, w, h, image_webp::ColorType::L8)
        .unwrap();
    out
}
fn rec(name: &str, ra: f64, dec: f64, scale: f64, rot: f64, w: u16, h: u16) -> ImageRec {
    ImageRec {
        names: vec![name.into(), "M 13".into()],
        wcs: Wcs {
            ra_deg: ra,
            dec_deg: dec,
            scale_arcsec: scale,
            rotation_deg: rot,
            width: w,
            height: h,
        },
        format: format::WEBP,
        band: band::RED,
        data: webp(w as u32, h as u32),
    }
}

#[test]
fn webp_dimensions_come_from_the_header() {
    assert_eq!(webp_dims(&webp(37, 21)), Some((37, 21)));
    assert_eq!(webp_dims(&webp(1, 1)), Some((1, 1)));
    assert_eq!(webp_dims(b"RIFF"), None);
    assert_eq!(webp_dims(&[0u8; 64]), None);
    // a lossy header made by hand: RIFF, "VP8 ", frame tag, start code, 14-bit width and height
    let mut b = b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0\x10\0\0".to_vec();
    b.extend([0x9d, 0x01, 0x2a, 0x00, 0x01, 0x80, 0x00, 0, 0, 0, 0]); // 256 wide, 128 high (the top two bits of each are scaling)
    assert_eq!(webp_dims(&b), Some((256, 128)));
}

#[test]
fn an_image_file_round_trips_and_is_deterministic() {
    let v = vec![
        rec("NGC 6205", 250.4235, 36.4613, 4.6875, 1.35, 64, 64),
        rec("NGC 224", 10.6847, 41.2688, 14.0, -178.9, 48, 80),
    ];
    let a = write(&v).unwrap();
    assert_eq!(a, write(&v).unwrap());
    let mut rev = v.clone();
    rev.reverse();
    assert_eq!(
        a,
        write(&rev).unwrap(),
        "the order of the input does not matter"
    );
    let back = parse(&a).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!(
        back[0].names,
        vec!["NGC 224".to_string(), "M 13".to_string()]
    );
    let b = &back[1];
    assert!((b.wcs.ra_deg - 250.4235).abs() < 1e-6 && (b.wcs.dec_deg - 36.4613).abs() < 1e-6);
    assert!((b.wcs.scale_arcsec - 4.6875).abs() < 1e-6 && (b.wcs.rotation_deg - 1.35).abs() < 1e-4);
    assert_eq!((b.wcs.width, b.wcs.height), (64, 64));
    assert_eq!(b.data, v[0].data);
}

#[test]
fn a_bad_placement_is_refused_by_the_writer_and_the_reader() {
    let good = rec("NGC 1", 10.0, 20.0, 5.0, 0.0, 16, 16);
    assert!(write(std::slice::from_ref(&good)).is_ok());
    let mutate = |f: &dyn Fn(&mut ImageRec)| {
        let mut r = good.clone();
        f(&mut r);
        r
    };
    let bad = [
        mutate(&|r| r.wcs.scale_arcsec = 0.0),
        mutate(&|r| r.wcs.scale_arcsec = f64::NAN),
        mutate(&|r| r.wcs.scale_arcsec = 1e9),
        mutate(&|r| r.wcs.scale_arcsec = -3.0),
        mutate(&|r| r.wcs.ra_deg = 400.0),
        mutate(&|r| r.wcs.dec_deg = 91.0),
        mutate(&|r| r.wcs.rotation_deg = 270.0),
        mutate(&|r| r.wcs.rotation_deg = f64::INFINITY),
        mutate(&|r| r.wcs.width = 0),
        mutate(&|r| r.wcs.width = 5000),
        mutate(&|r| r.names.clear()),
        mutate(&|r| r.data.clear()),
        mutate(&|r| r.wcs.width = 17), // the picture is 16 wide
    ];
    for (i, r) in bad.iter().enumerate() {
        assert!(
            write(std::slice::from_ref(r)).is_err(),
            "case {i} was written"
        );
    }
    // a huge field: 4096 px at 600"/px is 683 degrees
    let mut big = rec("NGC 2", 10.0, 20.0, 5.0, 0.0, 16, 16);
    big.wcs.scale_arcsec = 600.0;
    big.wcs.width = 16;
    assert!(write(&[big.clone()]).is_ok());
    // the same refusals when the bytes are edited after writing
    let bytes = write(&[good]).unwrap();
    let edit = |off: usize, v: &[u8]| {
        let mut b = bytes.clone();
        b[off..off + v.len()].copy_from_slice(v);
        parse(&b)
    };
    let r0 = 16; // the first record
    assert!(edit(r0 + 8, &0u32.to_le_bytes()).is_err(), "scale 0");
    assert!(
        edit(r0 + 8, &u32::MAX.to_le_bytes()).is_err(),
        "scale 4295 arc-seconds"
    );
    assert!(edit(r0 + 12, &i32::MAX.to_le_bytes()).is_err(), "rotation");
    assert!(edit(r0 + 16, &60_000u16.to_le_bytes()).is_err(), "width");
    assert!(edit(r0 + 18, &0u16.to_le_bytes()).is_err(), "height 0");
    assert!(
        edit(r0 + 20, &u32::MAX.to_le_bytes()).is_err(),
        "data offset"
    );
    assert!(
        edit(r0 + 24, &u32::MAX.to_le_bytes()).is_err(),
        "data length"
    );
    assert!(edit(r0 + 34, &[9]).is_err(), "format");
    assert!(edit(8, &u32::MAX.to_le_bytes()).is_err(), "count");
    assert!(edit(0, b"XXXX").is_err(), "magic");
    assert!(parse(&bytes).is_ok());
}

#[test]
fn every_truncation_is_an_error_not_a_panic() {
    let bytes = write(&[
        rec("NGC 1", 10.0, 20.0, 5.0, 3.0, 16, 16),
        rec("NGC 2", 11.0, 21.0, 5.0, 3.0, 16, 16),
    ])
    .unwrap();
    for n in 0..bytes.len() {
        assert!(parse(&bytes[..n]).is_err(), "prefix {n} parsed");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(600))]
    /// Arbitrary bytes, and a good file with a few bytes changed: never a panic, and whatever parses is drawable.
    #[test]
    fn mutated_files_never_panic_and_never_yield_a_wild_image(
        edits in proptest::collection::vec((0usize..400, any::<u8>()), 0..8),
        junk in proptest::collection::vec(any::<u8>(), 0..200),
    ) {
        let mut bytes = write(&[rec("NGC 1", 10.0, 20.0, 5.0, 3.0, 16, 16)]).unwrap();
        for (o, v) in edits { if o < bytes.len() { bytes[o] = v; } }
        if let Ok(v) = parse(&bytes) {
            for r in v {
                prop_assert!(r.wcs.check().is_ok());
                prop_assert!(!r.names.is_empty());
            }
        }
        let _ = parse(&junk);
        let mut j = b"SVIM\x01\x00\x00\x00".to_vec();
        j.extend(&junk);
        let _ = parse(&j);
    }

    /// pixel -> sky -> pixel returns to the pixel, for any placement and rotation, and the scale at the centre is the stated one.
    #[test]
    fn the_wcs_round_trips(
        ra in 0.0f64..360.0, dec in -85.0f64..85.0, scale in 0.1f64..60.0, rot in -180.0f64..180.0,
        w in 8u16..512, h in 8u16..512, fx in 0.0f64..1.0, fy in 0.0f64..1.0,
    ) {
        let wcs = Wcs { ra_deg: ra, dec_deg: dec, scale_arcsec: scale, rotation_deg: rot, width: w, height: h };
        prop_assume!(wcs.check().is_ok());
        let (x, y) = (fx * w as f64, fy * h as f64);
        let (r, d) = wcs.pixel_to_sky(x, y);
        prop_assert!((0.0..360.0).contains(&r) && (-90.0..=90.0).contains(&d));
        let (x2, y2) = wcs.sky_to_pixel(r, d).unwrap();
        prop_assert!((x - x2).abs() < 1e-5 && (y - y2).abs() < 1e-5, "{x} {y} -> {x2} {y2}");
        // the centre is the stated position
        let (rc, dc) = wcs.pixel_to_sky(w as f64 / 2.0, h as f64 / 2.0);
        prop_assert!(((rc - ra + 540.0).rem_euclid(360.0) - 180.0).abs() < 1e-9 && (dc - dec).abs() < 1e-9);
        // one pixel to the right of the centre is `scale` arc-seconds away on the tangent plane
        let (xi, eta) = wcs.pixel_to_plane(w as f64 / 2.0 + 1.0, h as f64 / 2.0);
        prop_assert!(((xi * xi + eta * eta).sqrt() * 3600.0 - scale).abs() < 1e-6 * scale.max(1.0));
    }
}

#[test]
fn north_is_up_and_east_is_left_at_rotation_zero() {
    let w = Wcs {
        ra_deg: 100.0,
        dec_deg: 30.0,
        scale_arcsec: 10.0,
        rotation_deg: 0.0,
        width: 100,
        height: 100,
    };
    let (xi, eta) = w.pixel_to_plane(50.0, 40.0); // 10 px above the centre
    assert!(xi.abs() < 1e-12 && eta > 0.0, "up is north");
    let (xi, eta) = w.pixel_to_plane(40.0, 50.0); // 10 px to the left
    assert!(xi > 0.0 && eta.abs() < 1e-12, "left is east");
    // a positive rotation turns north counter-clockwise from the top: north is up and to the left
    let r = Wcs {
        rotation_deg: 30.0,
        ..w
    };
    let (x, y) = r.plane_to_pixel(0.0, 0.01);
    assert!(x < 50.0 && y < 50.0, "north is up-left: {x} {y}");
    let ang = ((50.0 - x).atan2(50.0 - y)).to_degrees();
    assert!((ang - 30.0).abs() < 1e-6, "{ang}");
}

#[test]
fn the_reader_loads_an_images_file_by_role() {
    let imgs = write(&[rec("NGC 6205", 250.4235, 36.4613, 4.7, 0.0, 32, 32)]).unwrap();
    let m = Manifest {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        pack_version: "t".into(),
        generated: "2026-12-16".into(),
        name: "t".into(),
        star_id_scheme: "HIP".into(),
        notice: String::new(),
        sources: vec![],
        files: vec![FileEntry {
            path: "images.svi".into(),
            role: "images".into(),
            sha256: sha256_hex(&imgs),
            bytes: imgs.len() as u64,
            optional: true,
            ..Default::default()
        }],
    };
    let mut r = PackReader::new();
    let req = r.feed_manifest(m.to_json().as_bytes()).unwrap();
    assert_eq!(req.len(), 1);
    r.feed_file("images.svi", &imgs).unwrap();
    assert_eq!(r.sky().images.len(), 1);
    assert_eq!(r.sky().images[0].names[0], "NGC 6205");
    assert!(r.feed_file("images.svi", &imgs[..imgs.len() - 1]).is_err());
}
