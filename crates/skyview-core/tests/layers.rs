//! Layers: every id draws or not as documented, an unknown id is ignored, and toggling a layer never changes what the OTHER layers'
//! hit targets answer.
use proptest::prelude::*;
use skyview_core::*;

fn tw(s: &str, px: f64) -> f64 {
    0.6 * px * s.chars().count() as f64
}
fn none() -> Layers {
    let mut l = Layers::default();
    for d in LAYER_DEFS {
        l.set(d.id, false);
    }
    l
}
fn dl_of(scene: &Scene, layers: Layers) -> DrawList {
    dl_of_view(scene, layers, false)
}
/// `imagery_view`: ten degrees wide, so a cutout is large enough to be drawn
fn dl_of_view(scene: &Scene, layers: Layers, imagery: bool) -> DrawList {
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
    build_draw_list(scene, &v, &Theme::default(), &tw)
}
/// A number that changes when the layer's own output changes: the JSON of the draw list plus the counts the JSON leaves out.
fn sig(d: &DrawList) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}",
        d.to_json(),
        d.lines.len(),
        d.grid.len(),
        d.boundaries.len(),
        d.objects.len(),
        d.ground.len()
    )
}

#[test]
fn the_catalogue_is_complete_and_ids_are_snake_case_and_unique() {
    let mut seen = std::collections::HashSet::new();
    for d in LAYER_DEFS {
        assert!(seen.insert(d.id), "duplicate {}", d.id);
        assert!(d.id.chars().all(|c| c.is_ascii_lowercase() || c == '_'));
        assert!(["sky", "lines", "overlays"].contains(&d.group));
        assert_eq!(Layers::default().get(d.id), Some(d.default));
    }
    // the ids of the contract (docs/layers.md): this list only ever grows
    for id in [
        "stars",
        "star_labels",
        "constellation_lines",
        "constellation_names",
        "constellation_boundaries",
        "deep_sky_objects",
        "deep_sky_labels",
        "planets",
        "satellites",
        "comets",
        "milky_way",
        "meridian",
        "equator",
        "ecliptic",
        "grid_equatorial",
        "grid_altaz",
        "horizon",
        "horizon_fill",
        "cardinals",
        "fov",
        "fov_compass",
        "mount_crosshair",
        "selection",
    ] {
        assert!(seen.contains(id), "released id {id} is gone");
    }
}

#[test]
fn unknown_ids_are_ignored_and_old_ids_still_work() {
    let l = Layers::from_json(r#"{"stars": false, "no_such_layer": true, "grid": true, "labels": false, "horizon": "yes"}"#).unwrap();
    assert!(
        !l.stars && l.grid_equatorial && l.horizon,
        "a non-boolean value is ignored too"
    );
    assert!(
        !l.star_labels && !l.deep_sky_labels && !l.constellation_names,
        "the old `labels` switches the three label layers"
    );
    assert!(Layers::from_json("[1]").is_err());
    let json = Layers::default().to_json();
    assert_eq!(
        Layers::from_json(&json).unwrap(),
        Layers::default(),
        "the JSON round-trips"
    );
}

/// Three user objects of the host around the middle of the view (a test fixture: the shared scenes have none, so their goldens stay).
fn with_user_objects(mut scene: Scene, v: &View) -> Scene {
    let (ra, dec) = v.centre_eq();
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
    // a coarse all-sky survey, ready, so the `allsky` layer has tiles to draw (the other layers' pictures are unchanged: tiles are
    // drawn under them and do not change what the others add)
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
    scene
}

#[test]
fn every_layer_draws_when_on_and_disappears_when_off() {
    let scene = Scene::synthetic_imagery();
    let scene = with_user_objects(scene, &Scene::synthetic_imagery().imagery_view());
    for d in LAYER_DEFS {
        let im = false;
        let base = sig(&dl_of_view(&scene, none(), im));
        let mut l = none();
        l.set(d.id, true);
        // labels and selection need their parent layers
        match d.id {
            "star_labels" => l.stars = true,
            "deep_sky_labels" | "selection" => l.deep_sky_objects = true,
            "fov_compass" => l.fov = true,
            _ => {}
        }
        let on = sig(&dl_of_view(&scene, l.clone(), im));
        if d.later {
            assert_eq!(on, base, "{} draws nothing yet", d.id);
            continue;
        }
        assert_ne!(on, base, "{} draws nothing", d.id);
        // off again: the same picture as the base (plus the parent layer, which is checked on its own)
        let mut off = l.clone();
        off.set(d.id, false);
        let mut parents_only = none();
        parents_only.stars = off.stars;
        parents_only.deep_sky_objects = off.deep_sky_objects;
        parents_only.fov = off.fov;
        assert_eq!(
            sig(&dl_of_view(&scene, off, im)),
            sig(&dl_of_view(&scene, parents_only, im)),
            "{} stays after it is switched off",
            d.id
        );
    }
}

/// which hit targets a layer owns
fn kind_of(layer: &str) -> Option<&'static str> {
    match layer {
        "stars" => Some("star"),
        "planets" => Some("body"),
        "deep_sky_objects" => Some("object"),
        "user_objects" => Some("user"),
        _ => None,
    }
}
fn kind_of_hit(h: &Hit) -> &'static str {
    if h.is_body {
        "body"
    } else if h.id >= USER_ID_BASE {
        "user"
    } else if h.id >= DSO_ID_BASE {
        "object"
    } else {
        "star"
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    /// Toggling a layer never changes the answer of hit-testing when that answer belongs to another layer (the landscape is the
    /// one layer that does take taps: on the ground, `tests/landscape.rs`).
    #[test]
    fn toggling_a_layer_never_changes_the_hit_of_the_others(mask in 0u32..(1 << 27), which in 0usize..27, px in 0.0f64..320.0, py in 0.0f64..240.0) {
        let scene = Scene::synthetic_rich();
        let scene = with_user_objects(scene, &Scene::synthetic_rich().fixture_view());
        let mut l = none();
        for (i, d) in LAYER_DEFS.iter().enumerate() {
            l.set(d.id, mask >> i & 1 == 1);
        }
        let id = LAYER_DEFS[which].id;
        // the one stated exception: the landscape takes the taps on the ground (tests/landscape.rs), so it is left out here
        // and the host's own objects, which sit on top of a star or object under the same marker on purpose (tests/userobjects.rs)
        prop_assume!(id != "user_objects");
        prop_assume!(id != "landscape");
        l.set("landscape", false);
        let mut a = l.clone();
        a.set(id, true);
        let mut b = l;
        b.set(id, false);
        let (da, db) = (dl_of(&scene, a), dl_of(&scene, b));
        let (ha, hb) = (hit_test(&scene, &da, px, py, 22.0), hit_test(&scene, &db, px, py, 22.0));
        // the stated rule: a star right under the finger wins over the catalogue object behind it, so the stars layer may turn an
        // object hit into a star hit
        let star_over_object = |h: &Hit| id == "stars" && kind_of_hit(h) == "object";
        if let Some(h) = ha.as_ref().filter(|h| !star_over_object(h)) {
            if Some(kind_of_hit(h)) != kind_of(id) {
                prop_assert_eq!(hb.as_ref().map(|x| x.id), Some(h.id), "layer {} changed another layer's hit", id);
            }
        }
        if let Some(h) = hb.as_ref().filter(|h| !star_over_object(h)) {
            if Some(kind_of_hit(h)) != kind_of(id) {
                prop_assert_eq!(ha.as_ref().map(|x| x.id), Some(h.id), "layer {} changed another layer's hit", id);
            }
        }
    }
}

#[test]
fn the_reference_documents_every_layer() {
    let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/layers.md"))
        .unwrap();
    for d in LAYER_DEFS {
        let row = format!(
            "| `{}` | {} | {} |",
            d.id,
            d.group,
            if d.default { "on" } else { "off" }
        );
        assert!(doc.contains(&row), "docs/layers.md has no row `{row}`");
    }
}

#[test]
fn milky_way_is_deprecated_and_always_reads_and_writes_the_same_as_allsky() {
    let d = LAYER_DEFS
        .iter()
        .find(|d| d.id == "milky_way")
        .expect("the id stays (ADR 0010)");
    assert!(d.deprecated && !d.later);
    assert!(LAYER_DEFS.iter().filter(|d| d.deprecated).count() == 1);
    let mut l = Layers::default();
    assert_eq!((l.milky_way, l.allsky), (true, true));
    assert!(l.set("milky_way", false));
    assert_eq!((l.milky_way, l.allsky), (false, false));
    assert!(l.set("allsky", true));
    assert_eq!((l.milky_way, l.allsky), (true, true));
    let l = Layers::from_json(r#"{"milky_way": false}"#).unwrap();
    assert!(!l.allsky, "the old id switches the picture");
}
