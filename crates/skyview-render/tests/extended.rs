//! Extended objects with no magnitude: a dark nebula is outlined dashed, an emission region solid, in the one colour of the theme
//! (so the red night theme stays red), and a dashed outline lights fewer pixels than a solid one of the same size.
use skyview_core::packfmt::objects::kind;
use skyview_core::*;
use skyview_render::cpu::CpuRenderer;

fn lit(theme: Theme, k: u8) -> (usize, Vec<[u8; 3]>) {
    let dl = DrawList {
        w: 200.0,
        h: 200.0,
        theme: theme.clone(),
        objects: vec![ObjDraw {
            id: 1,
            x: 100.0,
            y: 100.0,
            rx: 60.0,
            ry: 40.0,
            rot: 0.3,
            kind: k,
        }],
        ..DrawList::default()
    };
    let im = CpuRenderer::new().render(&dl);
    let bg = [im.rgba[0], im.rgba[1], im.rgba[2]];
    let mut colours = Vec::new();
    let mut n = 0;
    for p in im.rgba.chunks(4) {
        if [p[0], p[1], p[2]] != bg {
            n += 1;
            if !colours.contains(&[p[0], p[1], p[2]]) {
                colours.push([p[0], p[1], p[2]]);
            }
        }
    }
    (n, colours)
}

#[test]
fn a_dark_nebula_is_dashed_and_an_emission_region_is_solid() {
    let (dark, _) = lit(Theme::default(), kind::DARK_NEBULA);
    let (emission, _) = lit(Theme::default(), kind::EMISSION_NEBULA);
    assert!(dark > 100 && emission > 100, "both draw: {dark} {emission}");
    assert!(
        dark < emission * 7 / 10,
        "dashed lights clearly fewer pixels: {dark} against {emission}"
    );
}

#[test]
fn the_night_theme_stays_red_for_both_outlines() {
    for k in [kind::DARK_NEBULA, kind::EMISSION_NEBULA] {
        let (_, colours) = lit(Theme::night(), k);
        assert!(
            colours.iter().all(|c| c[1] == 0 && c[2] == 0),
            "kind {k}: {colours:?}"
        );
    }
}
