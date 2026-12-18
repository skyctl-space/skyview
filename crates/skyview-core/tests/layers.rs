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

/// Two satellites (the ISS by name, one more) and two comets placed near the middle of the view, written straight into the scene's
/// moving state (a test fixture: the shared scenes have none, so their goldens stay). The orbits are real ones; only the places are set.
fn with_moving(mut scene: Scene, v: &View) -> Scene {
    use skyview_core::{comets::*, satellites::*};
    let sat = |id: u32, name: &str| {
        format!(
            r#"{{"OBJECT_NAME":"{name}","NORAD_CAT_ID":{id},"EPOCH":"2026-12-15T12:00:00.000","MEAN_MOTION":15.5,"ECCENTRICITY":0.0005,"INCLINATION":51.6,"RA_OF_ASC_NODE":100.0,"ARG_OF_PERICENTER":50.0,"MEAN_ANOMALY":10.0,"BSTAR":0.0001}}"#
        )
    };
    let (sats, _) = parse_satellites(&format!(
        "[{},{}]",
        sat(25544, "ISS (ZARYA)"),
        sat(99001, "ANON 1")
    ))
    .unwrap();
    let comet = |d: &str, name: &str, h: f64| {
        format!(
            r#"{{"designation":"{d}","name":"{name}","epoch_jd":2461000.5,"perihelion_jd":2461010.5,"q_au":1.2,"e":0.98,"incl_deg":40,"node_deg":10,"peri_deg":20,"h_mag":{h}}}"#
        )
    };
    let (comets, _) = parse_comets(&format!(
        "[{},{}]",
        comet("C/2026 A1", "Bright", 6.0),
        comet("C/2026 B2", "Faint", 14.0)
    ))
    .unwrap();
    let (ra, dec) = v.centre_eq();
    let f = v.fov_deg();
    let at = |dra: f64, ddec: f64| {
        (
            (ra.to_degrees() + dra * f / 100.0).rem_euclid(360.0),
            dec.to_degrees() + ddec * f / 100.0,
        )
    };
    scene.set_satellites(sats);
    scene.set_comets(comets);
    for (i, e) in scene.moving.sats.iter_mut().enumerate() {
        let (r, d) = at(8.0 + i as f64 * 8.0, -5.0);
        e.look = Some(Look {
            ra_deg: r,
            dec_deg: d,
            alt_deg: 20.0,
            az_deg: 180.0,
            range_km: 600.0,
            sunlit: true,
            visible_pass: true,
        });
    }
    for (i, e) in scene.moving.comets.iter_mut().enumerate() {
        let (r, d) = at(-8.0 - i as f64 * 9.0, 5.0);
        e.state = Some(CometState {
            ra_deg: r,
            dec_deg: d,
            r_au: 1.5,
            delta_au: 1.0,
            mag: e.el.h_mag,
            tail_ra_deg: Some(r + 1.0),
            tail_dec_deg: Some(d + 1.0),
        });
    }
    scene.moving.time_ms = Some(1_797_000_000_000.0);
    scene
}

#[test]
fn every_layer_draws_when_on_and_disappears_when_off() {
    let scene = Scene::synthetic_imagery();
    let scene = with_user_objects(scene, &Scene::synthetic_imagery().imagery_view());
    let mut scene = with_moving(scene, &Scene::synthetic_imagery().imagery_view());
    // the Moon, for the `moon_large` layer (it enlarges the Moon, so the fixture's Jupiter is not enough)
    let (cra, cdec) = Scene::synthetic_imagery().imagery_view().centre_eq();
    scene.bodies.push(Body {
        id: 2,
        name: "Moon".into(),
        kind: "moon".into(),
        ra_deg: cra.to_degrees() + 1.0,
        dec_deg: cdec.to_degrees() + 1.0,
        size_deg: 0.52,
        phase: 0.5,
        limb_deg: Some(270.0),
        image: None,
    });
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
            "moon_large" => l.planets = true,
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
        parents_only.planets = off.planets;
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
        "satellites" => Some("satellite"),
        "comets" => Some("comet"),
        _ => None,
    }
}
fn kind_of_hit(h: &Hit) -> &'static str {
    if h.is_body {
        "body"
    } else if h.id >= COMET_ID_BASE {
        "comet"
    } else if h.id >= SAT_ID_BASE {
        "satellite"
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
        let scene = with_moving(scene, &Scene::synthetic_rich().fixture_view());
        let mut l = none();
        for (i, d) in LAYER_DEFS.iter().enumerate() {
            l.set(d.id, mask >> i & 1 == 1);
        }
        let id = LAYER_DEFS[which].id;
        // the one stated exception: the landscape takes the taps on the ground (tests/landscape.rs), so it is left out here
        // and the host's own objects, which sit on top of a star or object under the same marker on purpose (tests/userobjects.rs)
        prop_assume!(id != "user_objects");
        // the same for a satellite or comet marker the host asked to see (the deterministic test is in tests/moving.rs)
        prop_assume!(id != "satellites" && id != "comets");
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
        // the planets layer's own marker (the Sun, the Moon, a planet) answers before a star or object under the finger, as the
        // host's own objects do: so switching it on may turn a star or object hit into a body hit (the Sun and the Moon are in
        // this layer, and a body is large and tapped on purpose)
        let body_of_planets = |h: &Option<Hit>| id == "planets" && h.as_ref().is_some_and(|h| h.is_body);
        prop_assume!(!body_of_planets(&ha) && !body_of_planets(&hb));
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

/// The case the property test found (mask 11310847, planets toggled, tap at 153.0, 132.5): the Sun's marker is 19 px away and a
/// star is under the finger. With `planets` off the star answers; with it on the body answers (a body wins within the tap radius).
#[test]
fn the_planets_layer_marker_answers_before_a_star_under_the_finger() {
    let scene = Scene::synthetic_rich();
    let mut l = none();
    for (i, d) in LAYER_DEFS.iter().enumerate() {
        l.set(d.id, 11310847u32 >> i & 1 == 1);
    }
    l.set("landscape", false);
    let mut hit = |on: bool| {
        l.set("planets", on);
        hit_test(
            &scene,
            &dl_of(&scene, l.clone()),
            153.01479699936885,
            132.4908427213635,
            22.0,
        )
        .unwrap()
    };
    assert!(hit(true).is_body);
    let off = hit(false);
    assert!(!off.is_body && off.id == 27701);
}
