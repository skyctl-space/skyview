//! A golden per layer, ON versus OFF, on the synthetic scene (`Scene::synthetic_rich`): each layer is proven to draw (its picture
//! differs from the one without it) and to disappear (switched off again, the picture is the base picture). The pictures are
//! compared by their FNV-1a hash, kept in tests/golden/layers.txt (`UPDATE_GOLDEN=1` rewrites it): 24 layers x 2 pictures of
//! stored-deflate PNGs would be megabytes of binary files, and the hash pins every byte just the same.
use skyview_core::*;
use skyview_render::cpu::{fnv1a, to_png, CpuRenderer};

fn none() -> Layers {
    let mut l = Layers::default();
    for d in LAYER_DEFS {
        l.set(d.id, false);
    }
    l
}
fn hash(r: &CpuRenderer, scene: &Scene, layers: Layers) -> u64 {
    let mut v = scene.fixture_view();
    v.layers = layers;
    let dl = build_draw_list(scene, &v, &Theme::default(), &|s, px| r.text_width(s, px));
    fnv1a(&to_png(&r.render(&dl)))
}

#[test]
fn each_layer_draws_and_disappears() {
    let (r, scene) = (CpuRenderer::new(), Scene::synthetic_rich());
    let base = hash(&r, &scene, none());
    let mut lines = vec![format!("base {base:016x}")];
    for d in LAYER_DEFS {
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
        let (h_on, h_off) = (hash(&r, &scene, on.clone()), hash(&r, &scene, off.clone()));
        let mut parent = none();
        parent.stars = off.stars;
        parent.deep_sky_objects = off.deep_sky_objects;
        parent.fov = off.fov;
        assert_eq!(
            h_off,
            hash(&r, &scene, parent),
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
