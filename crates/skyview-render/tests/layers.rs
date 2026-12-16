//! A golden per layer, ON versus OFF, on the synthetic scene (`Scene::synthetic_imagery`): each layer is proven to draw (its picture
//! differs from the one without it) and to disappear (switched off again, the picture is the base picture). The pictures are
//! compared by their FNV-1a hash, kept in tests/golden/layers.txt (`UPDATE_GOLDEN=1` rewrites it): 24 layers x 2 pictures of
//! stored-deflate PNGs would be megabytes of binary files, and the hash pins every byte just the same.
use skyview_core::*;
use skyview_render::cpu::{fnv1a, to_png, CpuRenderer, GrayImage, ImageStore};

fn none() -> Layers {
    let mut l = Layers::default();
    for d in LAYER_DEFS {
        l.set(d.id, false);
    }
    l
}
/// A synthetic cutout made in code (no survey data): a gradient with a bright disc off centre and a grid, so a wrong orientation,
/// scale or flip shows. `size` pixels square.
pub fn synthetic_cutout(size: u32) -> GrayImage {
    let mut data = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f64 / size as f64, y as f64 / size as f64);
            let mut v = 40.0 + 80.0 * fx;
            let d = ((fx - 0.65).powi(2) + (fy - 0.35).powi(2)).sqrt();
            if d < 0.12 {
                v = 250.0;
            }
            if x % (size / 8) == 0 || y % (size / 8) == 0 {
                v = v.max(150.0);
            }
            data.push(v as u8);
        }
    }
    GrayImage {
        w: size,
        h: size,
        data,
    }
}
pub fn store_for(scene: &Scene) -> ImageStore {
    scene
        .images
        .iter()
        .enumerate()
        .map(|(i, im)| (i as u32, synthetic_cutout(im.wcs.width as u32)))
        .collect()
}
fn hash(r: &CpuRenderer, scene: &Scene, layers: Layers, imagery: bool) -> u64 {
    let mut v = if imagery {
        scene.imagery_view()
    } else {
        scene.fixture_view()
    };
    v.layers = layers;
    v.list = ListState {
        ids: vec!["user:t1".into(), "user:t2".into(), "user:t3".into()],
        path: true,
        next: Some(1),
    };
    let dl = build_draw_list(scene, &v, &Theme::default(), &|s, px| r.text_width(s, px));
    let tiles: skyview_render::cpu::TileStore = dl
        .tiles
        .iter()
        .map(|t| {
            (
                t.key,
                skyview_render::cpu::RgbImage {
                    w: 2,
                    h: 2,
                    data: [(40 + t.key.2 % 150) as u8, 90, 160].repeat(4),
                },
            )
        })
        .collect();
    fnv1a(&to_png(&r.render_with_tiles(
        &dl,
        &store_for(scene),
        &tiles,
    )))
}

#[test]
fn each_layer_draws_and_disappears() {
    let (r, mut scene) = (CpuRenderer::new(), Scene::synthetic_imagery());
    let (ra, dec) = scene.imagery_view().centre_eq();
    let mk = |n: u32, dra: f64, ddec: f64| UserObject {
        id: format!("user:t{n}"),
        name: format!("T{n}"),
        ra_deg: (ra.to_degrees() + dra).rem_euclid(360.0),
        dec_deg: dec.to_degrees() + ddec,
        kind: "custom".into(),
        size_arcmin: Some(30.0),
        mag: None,
        note: String::new(),
    };
    scene.set_user_objects(vec![mk(1, 0.0, 0.0), mk(2, 2.0, 1.0), mk(3, -3.0, 1.5)]);
    scene.surveys = vec![Survey {
        id: 0,
        order_min: 0,
        order_max: 2,
        tile_w: 64,
        overlay: false,
    }];
    for o in 0..=2u32 {
        for p in 0..healpix::npix(o) {
            scene.tiles_ready.insert((0, o as u8, p as u32), 1.0);
        }
    }
    let base = hash(&r, &scene, none(), false);
    let mut lines = vec![format!("base {base:016x}")];
    for d in LAYER_DEFS {
        let im = d.id == "imagery";
        let mut on = none();
        on.set(d.id, true);
        // a label, the compass and the selection ring are drawn on their parent layer
        match d.id {
            "star_labels" => on.stars = true,
            "deep_sky_labels" | "selection" => on.deep_sky_objects = true,
            "fov_compass" => on.fov = true,
            _ => {}
        }
        let mut off = on.clone();
        off.set(d.id, false);
        let (h_on, h_off) = (
            hash(&r, &scene, on.clone(), im),
            hash(&r, &scene, off.clone(), im),
        );
        let mut parent = none();
        parent.stars = off.stars;
        parent.deep_sky_objects = off.deep_sky_objects;
        parent.fov = off.fov;
        assert_eq!(
            h_off,
            hash(&r, &scene, parent, im),
            "{}: switched off it must leave nothing behind",
            d.id
        );
        if d.later {
            assert_eq!(h_on, h_off, "{} draws nothing yet", d.id);
        } else {
            assert_ne!(
                h_on, h_off,
                "{}: no pixel changed when it was switched on",
                d.id
            );
        }
        lines.push(format!("{} on {h_on:016x} off {h_off:016x}", d.id));
    }
    let text = lines.join("\n") + "\n";
    let path = format!("{}/tests/golden/layers.txt", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        text,
        std::fs::read_to_string(&path).expect("run with UPDATE_GOLDEN=1"),
        "a layer's picture changed"
    );
}
