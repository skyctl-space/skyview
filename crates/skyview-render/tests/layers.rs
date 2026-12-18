//! A golden per layer, ON versus OFF, on the synthetic scene (`Scene::synthetic_imagery`): each layer is proven to draw (its picture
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
fn hash(r: &CpuRenderer, scene: &Scene, layers: Layers, imagery: bool) -> u64 {
    let mut v = if imagery {
        scene.imagery_view()
    } else {
        scene.fixture_view()
    };
    v.layers = layers;
    hash_view(r, scene, v)
}
fn hash_view(r: &CpuRenderer, scene: &Scene, mut v: View) -> u64 {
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
    fnv1a(&to_png(&r.render_with_tiles(&dl, &tiles)))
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
    // two satellites and two comets, written straight into the moving state (the orbits are real, the places are set by hand)
    {
        use skyview_core::{comets::*, satellites::*};
        let sat = |id: u32, name: &str| {
            format!(
                r#"{{"OBJECT_NAME":"{name}","NORAD_CAT_ID":{id},"EPOCH":"2026-12-15T12:00:00.000","MEAN_MOTION":15.5,"ECCENTRICITY":0.0005,"INCLINATION":51.6,"RA_OF_ASC_NODE":100.0,"ARG_OF_PERICENTER":50.0,"MEAN_ANOMALY":10.0,"BSTAR":0.0001}}"#
            )
        };
        scene.set_satellites(
            parse_satellites(&format!(
                "[{},{}]",
                sat(25544, "ISS (ZARYA)"),
                sat(99001, "ANON 1")
            ))
            .unwrap()
            .0,
        );
        let comet = |d: &str, name: &str, h: f64| {
            format!(
                r#"{{"designation":"{d}","name":"{name}","epoch_jd":2461000.5,"perihelion_jd":2461010.5,"q_au":1.2,"e":0.98,"incl_deg":40,"node_deg":10,"peri_deg":20,"h_mag":{h}}}"#
            )
        };
        scene.set_comets(
            parse_comets(&format!(
                "[{},{}]",
                comet("C/2026 A1", "Bright", 6.0),
                comet("C/2026 B2", "Faint", 14.0)
            ))
            .unwrap()
            .0,
        );
        let f = scene.imagery_view().fov_deg();
        for (i, e) in scene.moving.sats.iter_mut().enumerate() {
            e.look = Some(Look {
                ra_deg: ra.to_degrees() + f * (0.08 + 0.08 * i as f64),
                dec_deg: dec.to_degrees() - f * 0.05,
                alt_deg: 20.0,
                az_deg: 180.0,
                range_km: 600.0,
                sunlit: true,
                visible_pass: true,
            });
        }
        for (i, e) in scene.moving.comets.iter_mut().enumerate() {
            let (r, d) = (
                ra.to_degrees() - f * (0.08 + 0.09 * i as f64),
                dec.to_degrees() + f * 0.05,
            );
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
    }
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
        let im = false;
        if d.id == "planet_moons" {
            // the moons separate from their planet only when zoomed in: a view 8 degrees wide on a Jupiter drawn 3 degrees across (a moon
            // in front of the disc shows on it), the planets layer on in both pictures
            let mut sc = Scene::synthetic_imagery();
            sc.bodies[0].size_deg = 3.0;
            sc.moving.time_ms = Some(1_797_000_000_000.0);
            sc.update_moons(true);
            let mut v = sc.fixture_view();
            v.set_centre_eq(
                sc.bodies[0].ra_deg.to_radians(),
                sc.bodies[0].dec_deg.to_radians(),
            );
            v.set_fov_deg(8.0);
            let mut on = none();
            on.planets = true;
            on.planet_moons = true;
            let mut off = on.clone();
            off.planet_moons = false;
            v.layers = on;
            let h_on = hash_view(&r, &sc, v.clone());
            v.layers = off;
            let h_off = hash_view(&r, &sc, v);
            assert_ne!(
                h_on, h_off,
                "planet_moons: no pixel changed when it was switched on"
            );
            lines.push(format!("{} on {h_on:016x} off {h_off:016x}", d.id));
            continue;
        }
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
