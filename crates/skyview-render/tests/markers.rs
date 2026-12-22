//! Golden images of the target markers on the CPU raster: every state, one selected, in the default and the night theme.
//! (A file of its own: the existing goldens are not touched.)
use skyview_core::*;
use skyview_render::cpu::{fnv1a, to_png, CpuRenderer, Image};

fn check(name: &str, img: &Image) {
    let png = to_png(img);
    let dir = format!("{}/tests/golden", env!("CARGO_MANIFEST_DIR"));
    let path = format!("{dir}/{name}.png");
    if std::env::var("UPDATE_GOLDEN").is_ok() && !std::path::Path::new(&path).exists() {
        std::fs::write(&path, &png).unwrap();
    }
    let want = std::fs::read(&path)
        .unwrap_or_else(|_| panic!("no golden {path}: run with UPDATE_GOLDEN=1"));
    assert!(
        png == want,
        "{name}: differs from the golden (fnv {:016x}, golden {:016x})",
        fnv1a(&png),
        fnv1a(&want)
    );
}

fn view() -> View {
    let mut v = View::new(320.0, 240.0);
    v.set_fov_deg(12.0);
    v.mag_limit = Some(99.0);
    let (ra, dec) = v.centre_eq();
    let (ra, dec) = (ra.to_degrees(), dec.to_degrees());
    let st = ["planned", "running", "done", "skipped", "planned"];
    let items: Vec<String> = st
        .iter()
        .enumerate()
        .map(|(i, s)| {
            format!(
                r#"{{"id":"t{i}","ra_deg":{},"dec_deg":{},"label":"{}","state":"{s}","selected":{}}}"#,
                ra + 1.6 * (i as f64 - 2.0),
                dec + 2.0 + 0.8 * ((i % 2) as f64 - 0.5),
                i + 1,
                i == 4
            )
        })
        .collect();
    v.markers = skyview_core::markers::parse(&format!("[{}]", items.join(","))).unwrap();
    v
}

#[test]
fn golden_markers_default_and_night() {
    let (r, s) = (CpuRenderer::new(), Scene::synthetic());
    for (name, th) in [("default", Theme::default()), ("night", Theme::night())] {
        let draw = |r: &CpuRenderer| {
            r.render(&build_draw_list(&s, &view(), &th, &|t, px| {
                r.text_width(t, px)
            }))
        };
        let a = draw(&r);
        assert!(
            a.rgba == draw(&CpuRenderer::new()).rgba,
            "{name}: two renders differ"
        );
        if name == "night" {
            assert!(
                a.rgba.chunks(4).all(|p| p[1] == 0 && p[2] == 0),
                "the night picture is red only, markers included"
            );
        }
        check(&format!("markers_{name}"), &a);
    }
}
