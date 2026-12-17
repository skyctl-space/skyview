//! The tile pipeline on a synthetic HiPS: order-3 source tiles of flat colours (JPEG), resampled to finer and coarser orders.
use skyview_core::{healpix, packfmt::tiles};
use skyview_packer::hips;

fn colour(n: u32) -> [u8; 3] {
    [
        (n % 200) as u8 + 20,
        ((n / 3) % 200) as u8 + 20,
        ((n * 7) % 200) as u8 + 20,
    ]
}
fn fake_jpeg(_k: u32, n: u32) -> Result<Vec<u8>, String> {
    let c = colour(n);
    let px: Vec<u8> = (0..512 * 512).flat_map(|_| c).collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 95)
        .encode(&px, 512, 512, jpeg_encoder::ColorType::Rgb)
        .map_err(|e| e.to_string())?;
    Ok(out)
}
fn decode_webp(b: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(b)).unwrap();
    let (w, h) = d.dimensions();
    let mut buf = vec![0u8; d.output_buffer_size().unwrap()];
    d.read_image(&mut buf).unwrap();
    (w, h, buf)
}

#[test]
fn a_built_tile_has_the_colour_of_the_source_tile_under_each_of_its_pixels() {
    let w = 8usize;
    let t = hips::build(&fake_jpeg, 4, w, 100.0).unwrap();
    assert_eq!(
        t.len(),
        (0..=4).map(|o| healpix::npix(o) as usize).sum::<usize>()
    );
    for &(o, p) in &[(4u8, 1234u32), (4, 3000), (4, 17), (4, 2000)] {
        let (_, _, px) = decode_webp(&t.iter().find(|x| x.0 == o && x.1 == p).unwrap().2);
        let ch = px.len() / (w * w);
        for r in 0..w {
            for c in 0..w {
                let (ra, dec) = healpix::pix_point(
                    o as u32,
                    p as u64,
                    (r as f64 + 0.5) / w as f64,
                    (c as f64 + 0.5) / w as f64,
                );
                let want = colour(healpix::ang2pix(3, ra, dec) as u32);
                let got = &px[(r * w + c) * ch..(r * w + c) * ch + 3];
                for k in 0..3 {
                    assert!(
                        (got[k] as i32 - want[k] as i32).abs() <= 6,
                        "tile {p} px ({r},{c}) ch {k}: {got:?} vs {want:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_coarse_tile_is_the_mean_of_its_children_and_the_file_round_trips() {
    let w = 8usize;
    let t = hips::build(&fake_jpeg, 4, w, 100.0).unwrap();
    let mean = |o: u8, p: u32| {
        let (_, _, px) = decode_webp(&t.iter().find(|x| x.0 == o && x.1 == p).unwrap().2);
        let ch = px.len() / (w * w);
        let mut m = [0f64; 3];
        for i in 0..w * w {
            for k in 0..3 {
                m[k] += px[i * ch + k] as f64 / (w * w) as f64;
            }
        }
        m
    };
    for p in [0u32, 5, 100] {
        let parent = mean(3, p);
        let kids: Vec<[f64; 3]> = (0..4).map(|c| mean(4, p * 4 + c)).collect();
        for k in 0..3 {
            let m = kids.iter().map(|x| x[k]).sum::<f64>() / 4.0;
            assert!(
                (parent[k] - m).abs() < 4.0,
                "tile {p} channel {k}: {} vs {m}",
                parent[k]
            );
        }
    }
    let files = hips::files(&t, 4, w, 2);
    assert_eq!(files.len(), 2);
    let (a, b) = (
        tiles::parse(&files[0].1).unwrap(),
        tiles::parse(&files[1].1).unwrap(),
    );
    assert_eq!(
        (a.order_min, a.order_max, b.order_min, b.order_max),
        (0, 2, 3, 4)
    );
    assert!(a.tile(2, 7).is_some() && a.tile(3, 7).is_none() && b.tile(4, 100).is_some());
    assert_eq!(a.tile_w, 8);
}

#[test]
fn a_bad_file_is_refused_not_trusted() {
    assert!(tiles::parse(b"nope").is_err());
    let mut f = tiles::write(0, 1, 8, &[(0, 3, vec![1, 2, 3])]);
    assert!(tiles::parse(&f).is_ok());
    f.truncate(f.len() - 1);
    assert!(
        tiles::parse(&f).is_err(),
        "a record that points past the data"
    );
    let bad = tiles::write(0, 1, 8, &[(1, 99, vec![1])]);
    assert!(
        tiles::parse(&bad).is_err(),
        "npix out of range for the order"
    );
    assert!(
        hips::build(&fake_jpeg, 10, 8, 80.0).is_err(),
        "finer than the source"
    );
}
