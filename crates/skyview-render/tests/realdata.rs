//! A golden for a view built from the REAL data pack (constellation figures, boundaries, named stars, OpenNGC objects; the star
//! field itself is the synthetic placeholder). It runs only when `SKYVIEW_PACK` names a built pack folder (the CI `pack` job
//! sets it; locally: `SKYVIEW_PACK=pack-a cargo test -p skyview-render --test realdata`). The picture is not stored (it is
//! derived from share-alike data): its FNV-1a hash is, in tests/golden/realdata.hash. `UPDATE_GOLDEN=1` rewrites it.
use skyview_core::packfmt::PackReader;
use skyview_core::*;
use skyview_render::cpu::{fnv1a, to_png, CpuRenderer};

fn load(dir: &str) -> Scene {
    let mut r = PackReader::new();
    let req = r
        .feed_manifest(&std::fs::read(format!("{dir}/manifest.json")).unwrap())
        .unwrap();
    for f in req.iter().filter(|f| !f.optional) {
        r.feed_file(
            &f.path,
            &std::fs::read(format!("{dir}/{}", f.path)).unwrap(),
        )
        .unwrap();
    }
    Scene::from_sky(r.sky())
}

#[test]
fn orion_from_the_real_pack() {
    let Ok(dir) = std::env::var("SKYVIEW_PACK") else {
        eprintln!("SKYVIEW_PACK is not set: skipped");
        return;
    };
    let scene = load(&dir);
    // the search and the info card read the same data
    let m42 = scene.search("M42", 3);
    assert!(
        m42.iter().any(|h| h.kind == "object" && h.label == "M 42"),
        "{m42:?}"
    );
    assert!(scene
        .search("Betelgeuse", 3)
        .iter()
        .any(|h| h.kind == "star"));
    assert!(scene
        .search("Orion", 3)
        .iter()
        .any(|h| h.kind == "constellation"));
    let mut v = View::new(480.0, 360.0);
    v.set_fov_deg(35.0);
    v.ra0 = 83.8f64.to_radians();
    v.dec0 = (-2.0f64).to_radians();
    v.layers.constellation_boundaries = true;
    // the golden predates the star limit that follows the field (2026-12-21): pin the limit the old automatic curve gave at 35 degrees
    v.mag_limit = Some(6.5 + 2.0 * (60.0f64 / v.fov_deg()).log2());
    // the golden predates the four layers that are on by default since 2026-12-18: pin them off (the hash is unchanged)
    v.layers.planet_moons = false;
    v.layers.cardinals = false;
    v.layers.meridian = false;
    v.layers.ecliptic = false;
    let r = CpuRenderer::new();
    let dl = build_draw_list(&scene, &v, &Theme::default(), &|s, px| r.text_width(s, px));
    assert!(!dl.objects.is_empty() && !dl.lines.is_empty() && !dl.boundaries.is_empty());
    let h = format!("{:016x}\n", fnv1a(&to_png(&r.render(&dl))));
    let path = format!("{}/tests/golden/realdata.hash", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &h).unwrap();
    }
    assert_eq!(
        h,
        std::fs::read_to_string(&path).expect("run with UPDATE_GOLDEN=1"),
        "the real-data view changed"
    );
}
