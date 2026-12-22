//! skyview-core: pure. A scene from a `Pack`, a stereographic `View`, culling, label placement, hit-testing, gestures and
//! themes, producing a `DrawList` that any backend (CPU raster, WebGL2) draws without knowing any astronomy.
use packfmt::objects::ObjectRec;
use packfmt::SkyData;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::fmt::Write as _;

pub mod comets;
pub mod coords;
pub mod ephemeris;
pub mod gesture;
pub mod healpix;
pub mod hips;
pub mod landscape;
pub mod layers;
pub mod limits;
pub mod lunar;
pub mod markers;
pub mod moons;
mod moons_data;
pub mod moving;
pub mod pack;
pub mod packfmt;
pub mod satellites;
pub mod scrub;
pub mod search;
pub mod sgp4;
pub mod theme;
pub mod userobjects;
pub use hips::{Survey, SurveyLook, TileDraw, TileKey, Tone};
pub use layers::{LayerDef, Layers, LAYER_DEFS};
pub use moving::{COMET_ID_BASE, MOON_ID_BASE, SAT_ID_BASE};
pub use pack::{BinPack, Pack, StarRec, SyntheticPack};
pub use theme::Theme;
pub use userobjects::{ListState, UserObject, USER_ID_BASE};

pub const BODY_ID_BASE: u32 = 1_000_000;
/// ids of deep-sky objects (index in `Scene::objects`) and constellation labels
pub const DSO_ID_BASE: u32 = 2_000_000;
pub const CON_ID_BASE: u32 = 3_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct ConLabel {
    pub abbr: String,
    pub name: String,
    pub ra: f64,
    pub dec: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Body {
    pub id: u32,
    pub name: String,
    /// "moon", "planet" or "sun"
    pub kind: String,
    pub ra_deg: f64,
    pub dec_deg: f64,
    /// apparent diameter in degrees (Moon about 0.52, Jupiter 0.0137)
    pub size_deg: f64,
    /// lit fraction 0..1 (the Moon)
    #[serde(default = "one")]
    pub phase: f64,
    /// position angle of the bright limb in degrees from north through east (the Moon and the planets; the host may leave it out)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limb_deg: Option<f64>,
    /// which picture to draw ([`BODY_IMAGES`]), for a host whose `name` is translated; without it the Moon is known by
    /// its `kind` and a planet by its English name
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}
/// Cells in a row of `bodies.webp`.
pub const BODY_COLUMNS: u32 = 4;
/// The pictures of `bodies.webp`, in the order of its cells.
pub const BODY_IMAGES: [&str; 8] = [
    "moon", "mercury", "venus", "mars", "jupiter", "saturn", "uranus", "neptune",
];
/// The north pole (ra, dec in degrees, J2000) that turns each picture: the IAU rotation axes, and for the Moon the pole
/// of the ecliptic, which its axis is within 1.6 degrees of.
const POLES: [(f64, f64); 8] = [
    (270.0, 66.56),
    (281.01, 61.41),
    (272.76, 67.16),
    (317.68, 52.89),
    (268.06, 64.50),
    (40.59, 83.54),
    (257.31, -15.18),
    (299.36, 43.46),
];
impl Body {
    pub(crate) fn picture(&self) -> Option<usize> {
        if self.kind == "sun" {
            return None;
        }
        if self.kind == "moon" {
            return Some(0);
        }
        let key = self.image.as_deref().unwrap_or(&self.name);
        BODY_IMAGES.iter().position(|n| n.eq_ignore_ascii_case(key))
    }
}
fn one() -> f64 {
    1.0
}

pub struct Scene {
    /// brightest first
    pub ids: Vec<u32>,
    pub ra: Vec<f64>,
    pub dec: Vec<f64>,
    pub mag: Vec<f64>,
    pub class: Vec<u8>,
    pub names: Vec<Option<String>>,
    /// the unit vectors of the stars: projected with the view's rotation, no trigonometry per star and frame
    unit: Vec<[f64; 3]>,
    id_index: HashMap<u32, usize>,
    pub segs: Vec<(usize, usize)>,
    pub label_stars: Vec<usize>,
    pub bodies: Vec<Body>,
    /// deep-sky objects, brightest first (ra/dec in degrees)
    pub objects: Vec<ObjectRec>,
    /// constellation figure polylines and boundary polygons, (ra, dec) in radians
    pub polylines: Vec<Vec<(f64, f64)>>,
    pub boundaries: Vec<Vec<(f64, f64)>>,
    pub con_labels: Vec<ConLabel>,
    /// the host's own objects (ADR 0014)
    pub user_objects: Vec<UserObject>,
    /// the host's satellites and comets, and where they are at the component's time (docs/layers.md)
    pub moving: moving::Moving,
    host_index: std::cell::RefCell<userobjects::HostIndex>,
    /// the all-sky pictures (ADR 0016): the surveys, and which of their tiles the host has loaded, with how visible each is (0 to 1,
    /// the host raises it over a few frames so a finer tile fades in over its parent)
    pub surveys: Vec<Survey>,
    pub tiles_ready: HashMap<TileKey, f32>,
    /// tiles the host found do not exist (a sparse survey: nothing finer is asked for or drawn under them)
    pub tiles_absent: std::collections::HashSet<TileKey>,
    /// how a survey is shown, by survey id (none: as its pictures are)
    pub looks: HashMap<u8, SurveyLook>,
    pub lat: f64,
    pub lst: f64,
    /// the host has given a site (`set_site`): the layers that need one (`meridian`, `cardinals`) draw nothing until then, so a default-on
    /// layer never shows a place nobody chose. The fixtures (`synthetic*`) have one.
    pub site_set: bool,
}

impl Scene {
    pub fn from_pack(p: &dyn Pack) -> Scene {
        let mut s = p.stars();
        s.sort_by(|a, b| a.mag.total_cmp(&b.mag).then(a.id.cmp(&b.id)));
        let id_index: HashMap<u32, usize> = s.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
        let segs = p
            .segments()
            .into_iter()
            .filter_map(|(a, b)| Some((*id_index.get(&a)?, *id_index.get(&b)?)))
            .collect();
        let label_stars = (0..s.len()).filter(|&i| s[i].name.is_some()).collect();
        Scene {
            unit: s.iter().map(|r| unit_vec(r.ra, r.dec)).collect(),
            ids: s.iter().map(|r| r.id).collect(),
            ra: s.iter().map(|r| r.ra).collect(),
            dec: s.iter().map(|r| r.dec).collect(),
            mag: s.iter().map(|r| r.mag).collect(),
            class: s.iter().map(|r| r.class).collect(),
            names: s.iter().map(|r| r.name.clone()).collect(),
            id_index,
            segs,
            label_stars,
            bodies: vec![],
            objects: vec![],
            polylines: vec![],
            boundaries: vec![],
            con_labels: vec![],
            user_objects: vec![],
            moving: Default::default(),
            host_index: Default::default(),
            surveys: vec![],
            tiles_ready: HashMap::new(),
            tiles_absent: Default::default(),
            looks: HashMap::new(),
            lat: 45f64.to_radians(),
            lst: 0.0,
            site_set: false,
        }
    }
    /// A scene from a loaded pack: stars and their names, objects, constellation figures, boundaries and names.
    pub fn from_sky(sky: &SkyData) -> Scene {
        let mut sc = Scene::from_pack(sky);
        let rad = |p: &(f64, f64)| (p.0.to_radians(), p.1.to_radians());
        sc.objects = sky.objects.clone();
        for c in &sky.constellations {
            sc.polylines
                .extend(c.lines.iter().map(|l| l.iter().map(rad).collect()));
            sc.boundaries
                .extend(c.bounds.iter().map(|l| l.iter().map(rad).collect()));
            let (ra, dec) = rad(&c.label);
            sc.con_labels.push(ConLabel {
                abbr: c.abbr.clone(),
                name: c.name.clone(),
                ra,
                dec,
            });
        }
        sc
    }
    pub fn synthetic() -> Scene {
        let mut s = Scene::from_pack(&SyntheticPack::default());
        s.site_set = true;
        s
    }
    /// The synthetic scene with something for every layer to draw (made-up objects, a polyline, a boundary, a constellation name,
    /// a planet, a site): the fixture of the layer tests and goldens. The site is latitude 40 degrees, sidereal time 100 degrees.
    pub fn synthetic_rich() -> Scene {
        let mut s = Scene::synthetic();
        let (lat, lst) = (40f64.to_radians(), 100f64.to_radians());
        // the view of `fixture_view`: looking south, 30 degrees up
        let (cra, cdec) = altaz_to_eq(30f64.to_radians(), PI, lat, lst);
        let (cd, cr) = (cdec.to_degrees(), cra.to_degrees());
        for k in 0..6 {
            s.objects.push(ObjectRec {
                ra_deg: cr + (k as f64 - 3.0) * 6.0,
                dec_deg: cd + (k as f64 - 2.0) * 3.0,
                mag: Some(5.0 + k as f64),
                major_arcmin: Some(600.0),
                minor_arcmin: Some(300.0),
                pa_deg: Some(30.0 * k as f64),
                kind: 1,
                constellation: None,
                opacity: None,
                names: vec![format!("M {}", k + 1)],
            });
        }
        let p = |dr: f64, dd: f64| ((cr + dr).to_radians(), (cd + dd).to_radians());
        s.polylines
            .push(vec![p(-8.0, -4.0), p(-2.0, 3.0), p(6.0, -1.0)]);
        s.boundaries.push(vec![
            p(-15.0, -10.0),
            p(15.0, -10.0),
            p(15.0, 10.0),
            p(-15.0, 10.0),
        ]);
        s.con_labels.push(ConLabel {
            abbr: "Tst".into(),
            name: "Test".into(),
            ra: cr.to_radians(),
            dec: cd.to_radians(),
        });
        s.bodies = vec![Body {
            id: 1,
            name: "Jupiter".into(),
            kind: "planet".into(),
            ra_deg: cr + 4.0,
            dec_deg: cd + 2.0,
            size_deg: 0.5,
            phase: 1.0,
            limb_deg: None,
            image: None,
        }];
        s.lat = lat;
        s.lst = lst;
        s
    }
    /// `synthetic_rich`, the scene of the tile and layer fixtures (the name is kept from the days of the cutouts).
    pub fn synthetic_imagery() -> Scene {
        Scene::synthetic_rich()
    }
    /// A view 10 degrees wide on the third object, with the mount on it: the fixture of the tile and layer tests.
    pub fn imagery_view(&self) -> View {
        let mut v = self.fixture_view();
        let o = &self.objects[2];
        v.ra0 = o.ra_deg.to_radians();
        v.dec0 = o.dec_deg.to_radians();
        v.set_fov_deg(10.0);
        v.mount = Some((v.ra0, v.dec0));
        v.layers.horizon = false;
        v
    }
    /// The view of `synthetic_rich`: 100 degrees wide, mount, field rectangle and a selected object in the middle.
    pub fn fixture_view(&self) -> View {
        let mut v = View::new(320.0, 240.0);
        let (ra, dec) = altaz_to_eq(30f64.to_radians(), PI, self.lat, self.lst);
        v.ra0 = ra;
        v.dec0 = dec;
        v.set_fov_deg(100.0);
        v.mag_limit = Some(7.0);
        v.mount = Some((ra, dec));
        v.fov_w_deg = 8.0;
        v.fov_h_deg = 5.0;
        v.selected = Some(DSO_ID_BASE + 2);
        v
    }
    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.id_index.get(&id).copied()
    }
    pub fn len(&self) -> usize {
        self.ra.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ra.is_empty()
    }
}

/// The frame the view's centre and its "up" belong to ([ADR 0013](../../../docs/adr/0013-horizon-view-the-ground-stays-level.md)).
/// `Equatorial` is the chart: north is up. `Horizon` is the view from the ground: the zenith is up, the horizon never rolls, a
/// horizontal drag changes the azimuth and a vertical one the altitude. The site (latitude, local sidereal time, radians) is the
/// host's, the same one it gives the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    Equatorial,
    Horizon { lat: f64, lst: f64 },
}

/// The lowest altitude the centre of a horizon view can have (a little ground is shown) and the highest (just short of the zenith, so
/// that the azimuth is always defined; at the zenith the azimuth keeps turning around the vertical).
pub const ALT_MIN: f64 = -89.99 * PI / 180.0;
pub const ALT_MAX: f64 = 89.99 * PI / 180.0;

#[derive(Clone, Debug)]
pub struct View {
    /// How the view is oriented; see [`Frame`]. `ra0` and `dec0` are the centre in THIS frame: right ascension and declination for
    /// `Equatorial`; for `Horizon` they are minus the azimuth (so that, as on a chart, east is to the left) and the altitude. Use
    /// `centre_eq`, `centre_altaz` and their setters rather than reading them.
    pub frame: Frame,
    pub ra0: f64,
    pub dec0: f64,
    /// pixels per unit of the stereographic plane
    pub scale: f64,
    pub w: f64,
    pub h: f64,
    pub fov_w_deg: f64,
    pub fov_h_deg: f64,
    pub fov_rot_deg: f64,
    pub mag_limit: Option<f64>,
    /// the host's star density as a shift of the automatic limiting magnitude, in magnitudes (0 = standard, negative = fewer stars,
    /// positive = more); ignored while `mag_limit` is a number
    pub star_offset: f64,
    /// the host's fade of the all-sky imagery by field: `(from_deg, to_deg)`, full at `to_deg` and narrower, gone at `from_deg` and wider
    /// (eased between); None (the default): no fade
    pub imagery_fade: Option<(f64, f64)>,
    pub layers: Layers,
    /// the landscape controls and the panorama the host has loaded
    pub landscape: landscape::LandscapeParams,
    /// the mount position (radians), None hides the crosshair and anchors the FOV rectangle to nothing
    pub mount: Option<(f64, f64)>,
    /// where the camera's frame (the field rectangle) sits when the host or the person placed it somewhere other than the mount (radians);
    /// None: the frame follows the mount. The crosshair always stays on the mount.
    pub frame_at: Option<(f64, f64)>,
    pub selected: Option<u32>,
    /// the observation list the host is working through (ADR 0014)
    pub list: ListState,
    /// the host's target markers (rings with a state); empty: nothing is built or drawn
    pub markers: Vec<markers::Marker>,
    /// pick mode: the point the person tapped last (J2000 radians), drawn as a preview crosshair; None when not picking
    pub pick: Option<(f64, f64)>,
    /// the four cardinal letters (N, E, S, W) and the compass letters come from the host: the component holds no literal text of its own
    pub cardinals: [String; 4],
}

impl View {
    pub fn new(w: f64, h: f64) -> View {
        let mut v = View {
            frame: Frame::Equatorial,
            ra0: 1.0,
            dec0: 0.3,
            scale: 1.0,
            w,
            h,
            fov_w_deg: 1.0,
            fov_h_deg: 0.6,
            fov_rot_deg: 0.0,
            mag_limit: None,
            star_offset: 0.0,
            imagery_fade: None,
            layers: Layers::default(),
            landscape: landscape::LandscapeParams::default(),
            mount: Some((1.0, 0.3)),
            frame_at: None,
            selected: None,
            list: ListState::default(),
            markers: Vec::new(),
            pick: None,
            cardinals: ["N".into(), "E".into(), "S".into(), "W".into()],
        };
        v.set_fov_deg(60.0);
        v
    }
    pub fn set_fov_deg(&mut self, fov: f64) {
        self.scale = self.w / 2.0 / (2.0 * (fov.to_radians() / 4.0).tan());
    }
    pub fn fov_deg(&self) -> f64 {
        4.0 * (self.w / 2.0 / self.scale / 2.0).atan().to_degrees()
    }
    /// The share (0 to 1) of the all-sky imagery shown at this field: 1 without a fade, else eased from 1 at the narrow end to 0 at the wide end.
    pub fn imagery_factor(&self) -> f64 {
        match self.imagery_fade {
            Some((from, to)) if from > to => {
                let x = ((from - self.fov_deg()) / (from - to)).clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            }
            _ => 1.0,
        }
    }
    pub fn effective_mag_limit(&self) -> f64 {
        self.mag_limit
            .unwrap_or_else(|| auto_mag_limit(self.fov_deg(), self.star_offset))
    }
    /// Named stars are labelled only this much brighter than the limit when the limit is automatic (a wide field would
    /// otherwise carry a name on every star it draws); a host's own `mag_limit` labels every named star it draws.
    pub fn label_mag_limit(&self) -> f64 {
        match self.mag_limit {
            Some(_) => f64::INFINITY,
            None => self.effective_mag_limit() - LABEL_MARGIN_MAG,
        }
    }
    /// East is to the left, as on a sky chart.
    pub fn project(&self, ra: f64, dec: f64) -> Option<(f64, f64)> {
        self.project_sc(ra, dec.sin(), dec.cos())
            .map(|p| (p.0, p.1))
    }
    /// (x, y, local scale factor k)
    #[inline]
    fn project_sc(&self, ra: f64, sd: f64, cd: f64) -> Option<(f64, f64, f64)> {
        let (ra, sd, cd) = self.to_frame(ra, sd, cd);
        let (sd0, cd0) = self.dec0.sin_cos();
        let dra = ra - self.ra0;
        let den = 1.0 + sd0 * sd + cd0 * cd * dra.cos();
        if den < 1e-3 {
            return None;
        }
        let k = 2.0 / den;
        Some((
            self.w / 2.0 - self.scale * k * cd * dra.sin(),
            self.h / 2.0 - self.scale * k * (cd0 * sd - sd0 * cd * dra.cos()),
            k,
        ))
    }
    /// (longitude-like, sin, cos of the latitude-like) of a sky point in the view's frame.
    #[inline]
    fn to_frame(&self, ra: f64, sd: f64, cd: f64) -> (f64, f64, f64) {
        match self.frame {
            Frame::Equatorial => (ra, sd, cd),
            Frame::Horizon { lat, lst } => {
                let (sp, cp) = lat.sin_cos();
                let (sh, ch) = (lst - ra).sin_cos();
                let (e, n) = (-cd * sh, sd * cp - cd * sp * ch);
                // sqrt, not hypot: WebAssembly has no fused multiply-add, and libm emulates it in software (slow)
                (-e.atan2(n), sd * sp + cd * cp * ch, (e * e + n * n).sqrt())
            }
        }
    }
    /// A point of the view's frame (as `unproject_frame` gives it) as (ra, dec).
    fn frame_point_to_eq(&self, a: f64, d: f64) -> (f64, f64) {
        match self.frame {
            Frame::Equatorial => (a, d),
            Frame::Horizon { lat, lst } => altaz_to_eq(d, -a, lat, lst),
        }
    }
    /// The view as one rotation: the rows are the directions right, up and forward (the view's centre) in equatorial unit
    /// vectors. For many points at once (tile meshes, the screen samples): no trigonometry per point.
    pub(crate) fn rotation(&self) -> [[f64; 3]; 3] {
        // the view frame (`to_frame`) of an equatorial unit vector
        let f = match self.frame {
            Frame::Equatorial => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            Frame::Horizon { lat, lst } => {
                let (sp, cp) = lat.sin_cos();
                let (sl, cl) = lst.sin_cos();
                [
                    [-sp * cl, -sp * sl, cp],
                    [sl, -cl, 0.0],
                    [cp * cl, cp * sl, sp],
                ]
            }
        };
        let (sa, ca) = self.ra0.sin_cos();
        let (sd, cd) = self.dec0.sin_cos();
        let mut m = [[0.0; 3]; 3];
        for i in 0..3 {
            let right = ca * f[1][i] - sa * f[0][i];
            let p = ca * f[0][i] + sa * f[1][i];
            m[0][i] = right;
            m[1][i] = cd * f[2][i] - sd * p;
            m[2][i] = sd * f[2][i] + cd * p;
        }
        m
    }
    /// `project` for a unit vector, with the view's `rotation`.
    #[inline]
    pub(crate) fn project_vec(&self, m: &[[f64; 3]; 3], v: &[f64; 3]) -> Option<(f64, f64)> {
        let dot = |r: &[f64; 3]| r[0] * v[0] + r[1] * v[1] + r[2] * v[2];
        let den = 1.0 + dot(&m[2]);
        if den < 1e-3 {
            return None;
        }
        let k = 2.0 * self.scale / den;
        Some((self.w / 2.0 - k * dot(&m[0]), self.h / 2.0 - k * dot(&m[1])))
    }
    /// The unit vector under a screen point, with the view's `rotation` (`unproject` without its trigonometry).
    #[inline]
    pub(crate) fn unproject_vec(&self, m: &[[f64; 3]; 3], sx: f64, sy: f64) -> [f64; 3] {
        let x = (self.w / 2.0 - sx) / self.scale;
        let y = (self.h / 2.0 - sy) / self.scale;
        let r2 = x * x + y * y;
        let k = 4.0 / (4.0 + r2); // sin c / rho
        let c = [x * k, y * k, (4.0 - r2) / (4.0 + r2)];
        [0, 1, 2].map(|i| m[0][i] * c[0] + m[1][i] * c[1] + m[2][i] * c[2])
    }
    pub fn unproject(&self, sx: f64, sy: f64) -> (f64, f64) {
        let (a, d) = self.unproject_frame(sx, sy);
        let (ra, dec) = self.frame_point_to_eq(a, d);
        (ra.rem_euclid(2.0 * PI), dec)
    }
    fn unproject_frame(&self, sx: f64, sy: f64) -> (f64, f64) {
        let x = (self.w / 2.0 - sx) / self.scale;
        let y = (self.h / 2.0 - sy) / self.scale;
        let rho = (x * x + y * y).sqrt();
        if rho < 1e-12 {
            return (self.ra0, self.dec0);
        }
        let c = 2.0 * (rho / 2.0).atan();
        let (sd0, cd0) = self.dec0.sin_cos();
        let dec = (c.cos() * sd0 + y * c.sin() * cd0 / rho)
            .clamp(-1.0, 1.0)
            .asin();
        let ra = self.ra0 + (x * c.sin()).atan2(rho * cd0 * c.cos() - y * sd0 * c.sin());
        (ra.rem_euclid(2.0 * PI), dec)
    }
    pub fn pan_px(&mut self, dx: f64, dy: f64) {
        let (px, mut py) = (self.w / 2.0 - dx, self.h / 2.0 - dy);
        if let Frame::Horizon { .. } = self.frame {
            // never over the zenith: a point above it on the screen is taken at the zenith's row, so the view stops short of it
            // (and not on the other side of it, upside down); the azimuth keeps following the sideways move
            let (sd0, cd0) = self.dec0.sin_cos();
            py = py.max(self.h / 2.0 - self.scale * 2.0 * cd0 / (1.0 + sd0));
            // and never under the nadir, for the same reason (the camera may look down at the ground, not turn over)
            py = py.min(self.h / 2.0 + self.scale * 2.0 * cd0 / (1.0 - sd0));
        }
        let (a, d) = self.unproject_frame(px, py);
        self.ra0 = a;
        self.dec0 = match self.frame {
            Frame::Equatorial => d.clamp(-1.55, 1.55),
            Frame::Horizon { .. } => d.clamp(ALT_MIN, ALT_MAX),
        };
    }
    /// The centre of the view as (ra, dec) in radians.
    pub fn centre_eq(&self) -> (f64, f64) {
        let (ra, dec) = self.frame_point_to_eq(self.ra0, self.dec0);
        (ra.rem_euclid(2.0 * PI), dec)
    }
    /// Look at (ra, dec), radians. In a horizon view the altitude is clamped to `ALT_MIN..=ALT_MAX`.
    pub fn set_centre_eq(&mut self, ra: f64, dec: f64) {
        let (sd, cd) = dec.sin_cos();
        let (a, sa, ca) = self.to_frame(ra, sd, cd);
        self.ra0 = a.rem_euclid(2.0 * PI);
        self.dec0 = match self.frame {
            Frame::Equatorial => dec.clamp(-1.55, 1.55),
            Frame::Horizon { .. } => sa.atan2(ca).clamp(ALT_MIN, ALT_MAX),
        };
    }
    /// The centre as (altitude, azimuth from north through east), radians, for a site; in a horizon view the view's own site.
    pub fn centre_altaz(&self, lat: f64, lst: f64) -> (f64, f64) {
        match self.frame {
            Frame::Horizon { .. } => (self.dec0, (-self.ra0).rem_euclid(2.0 * PI)),
            Frame::Equatorial => {
                let (ra, dec) = self.centre_eq();
                landscape::eq_to_altaz(ra, dec, lat, lst)
            }
        }
    }
    /// Look at an altitude and azimuth (radians) of the view's site (a horizon view only; otherwise it needs the site).
    pub fn set_centre_altaz(&mut self, alt: f64, az: f64, lat: f64, lst: f64) {
        let (ra, dec) = altaz_to_eq(alt, az, lat, lst);
        self.set_centre_eq(ra, dec);
    }
    /// Change the frame, looking at the same place. A horizon view whose centre is below `ALT_MIN` is lifted to it.
    pub fn set_frame(&mut self, frame: Frame) {
        let (ra, dec) = self.centre_eq();
        self.frame = frame;
        self.set_centre_eq(ra, dec);
    }
    /// The site moved on (time passes): a horizon view keeps its azimuth and altitude, so the stars drift under it.
    pub fn set_site(&mut self, lat: f64, lst: f64) {
        if let Frame::Horizon { .. } = self.frame {
            self.frame = Frame::Horizon { lat, lst };
        }
    }
    /// The angle, in degrees clockwise, from "up the screen" to the direction of the zenith at the centre: 0 whenever the
    /// horizon is level. Always 0 in a horizon view; in an equatorial view it is the parallactic-like turn of the chart.
    pub fn roll_deg(&self, lat: f64, lst: f64) -> f64 {
        let (alt, az) = self.centre_altaz(lat, lst);
        let up = ((PI / 2.0 - alt) / 2.0).min(1e-2);
        let (r0, d0) = altaz_to_eq(alt, az, lat, lst);
        let (r1, d1) = altaz_to_eq(alt + up, az, lat, lst);
        match (self.project(r0, d0), self.project(r1, d1)) {
            (Some(a), Some(b)) => (b.0 - a.0).atan2(a.1 - b.1).to_degrees(),
            _ => 0.0,
        }
    }
    /// How far the direction of north is turned on the screen at (ra, dec), radians clockwise from up: 0 in an equatorial view.
    pub fn north_angle(&self, ra: f64, dec: f64) -> f64 {
        if self.frame == Frame::Equatorial {
            return 0.0;
        }
        match (
            self.project(ra, dec),
            self.project(ra, (dec + 1e-4).min(PI / 2.0 - 1e-9)),
        ) {
            (Some(a), Some(b)) => (b.0 - a.0).atan2(a.1 - b.1),
            _ => 0.0,
        }
    }
    /// Exact drag: move the view so that the sky point `anchor` appears at (tx, ty).
    pub fn drag_to(&mut self, anchor: (f64, f64), tx: f64, ty: f64) {
        for _ in 0..40 {
            let Some((qx, qy)) = self.project(anchor.0, anchor.1) else {
                return;
            };
            if (tx - qx).abs() < 1e-4 && (ty - qy).abs() < 1e-4 {
                return;
            }
            self.pan_px(tx - qx, ty - qy);
        }
    }
    /// Wheel or pinch: the sky point under (sx, sy) stays under it.
    pub fn zoom_at(&mut self, factor: f64, sx: f64, sy: f64) {
        let (ra, dec) = self.unproject(sx, sy);
        let fov = (self.fov_deg() / factor).clamp(0.2, 170.0);
        self.set_fov_deg(fov);
        self.drag_to((ra, dec), sx, sy);
    }
    pub fn resize(&mut self, w: f64, h: f64) {
        let f = self.fov_deg();
        self.w = w;
        self.h = h;
        self.set_fov_deg(f);
    }
    /// Corners of the FOV rectangle on the sky around `centre` (position angle in degrees, north through east).
    pub fn fov_corners_sky(&self, centre: (f64, f64)) -> [(f64, f64); 4] {
        let (hw, hh) = (
            self.fov_w_deg.to_radians() / 2.0,
            self.fov_h_deg.to_radians() / 2.0,
        );
        let (s, c) = self.fov_rot_deg.to_radians().sin_cos();
        let mut out = [(0.0, 0.0); 4];
        for (i, (px, py)) in [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
            .iter()
            .enumerate()
        {
            out[i] = tangent_to_sky(centre, px * c + py * s, -px * s + py * c);
        }
        out
    }
}

/// The unit vector of (ra, dec), radians.
pub(crate) fn unit_vec(ra: f64, dec: f64) -> [f64; 3] {
    let (sd, cd) = dec.sin_cos();
    let (sa, ca) = ra.sin_cos();
    [cd * ca, cd * sa, sd]
}

pub fn ang_sep(ra1: f64, d1: f64, ra2: f64, d2: f64) -> f64 {
    (d1.sin() * d2.sin() + d1.cos() * d2.cos() * (ra1 - ra2).cos())
        .clamp(-1.0, 1.0)
        .acos()
}

/// Gnomonic inverse at `centre` for an offset (east, north) in radians.
pub fn tangent_to_sky(centre: (f64, f64), east: f64, north: f64) -> (f64, f64) {
    let rho = east.hypot(north);
    if rho < 1e-15 {
        return centre;
    }
    let c = rho.atan();
    let (sd, cd) = centre.1.sin_cos();
    let dec = (c.cos() * sd + north * c.sin() * cd / rho)
        .clamp(-1.0, 1.0)
        .asin();
    let ra = centre.0 + (east * c.sin()).atan2(rho * cd * c.cos() - north * sd * c.sin());
    (ra.rem_euclid(2.0 * PI), dec)
}

#[derive(Clone, Debug, PartialEq)]
pub struct StarDraw {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub a: f64,
    pub class: u8,
}
#[derive(Clone, Debug, PartialEq)]
pub struct LabelDraw {
    pub id: u32,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct BodyDraw {
    pub id: u32,
    pub name: String,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub phase: f64,
    /// Screen direction of the bright limb, in radians (`atan2(dy, dx)`, y down), taken from the body's `limb_deg` through
    /// the view's own projection, so it stays right when the view rotates, in horizon mode and on a mirrored view.
    /// `None` when the host gave no `limb_deg` (the disc is then drawn whole, without a phase).
    pub limb_px: Option<f64>,
    /// the cell of the picture ([`BODY_IMAGES`]), when there is one
    pub image: Option<usize>,
    /// the screen direction of the body's north pole, like `limb_px`
    pub north_px: f64,
    /// Saturn: the sine of the ring plane's tilt toward us (positive: we see the north face)
    pub ring: Option<f64>,
}

/// The lit part of a disc of radius `r` at (`x`, `y`) as a closed polygon: the half disc facing `limb_px` (the screen
/// angle of the bright limb) closed by the terminator, an ellipse with the same long axis `r` and a semi-minor axis
/// along the limb direction of `r * (1 - 2 * phase)` (positive: a crescent, the terminator bulges toward the lit side;
/// negative: gibbous, it bulges into the dark side). Empty when the disc is whole (`phase` 0.999 or more) or dark.
pub fn phase_lit_polygon(x: f64, y: f64, r: f64, phase: f64, limb_px: f64) -> Vec<[f64; 2]> {
    if !phase.is_finite() || phase >= 0.999 || phase <= 0.001 {
        return Vec::new();
    }
    let (su, cu) = limb_px.sin_cos(); // unit vector u toward the bright limb: (cu, su); v = (-su, cu)
    let k = 1.0 - 2.0 * phase;
    let n = 48;
    let mut pts = Vec::with_capacity(2 * n + 2);
    let put = |pts: &mut Vec<[f64; 2]>, a: f64, scale: f64| {
        let (u, v) = (r * scale * a.cos(), r * a.sin());
        pts.push([x + u * cu - v * su, y + u * su + v * cu]);
    };
    for i in 0..=n {
        put(
            &mut pts,
            -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / n as f64,
            1.0,
        );
    }
    for i in 0..=n {
        put(
            &mut pts,
            std::f64::consts::FRAC_PI_2 - std::f64::consts::PI * i as f64 / n as f64,
            k,
        );
    }
    pts
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextDraw {
    pub text: String,
    pub x: f64,
    pub y: f64,
}
/// North and east arrows: the origin and the end points of the two arrows, and the letters at their ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Compass {
    pub o: [f64; 2],
    pub n: [f64; 2],
    pub e: [f64; 2],
    pub n_text: String,
    pub e_text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjDraw {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    /// semi-axes in px and the rotation of the major axis on screen, radians
    pub rx: f64,
    pub ry: f64,
    pub rot: f64,
    pub kind: u8,
}

/// Everything a backend needs, theme included. Backends hold no sky knowledge.
#[derive(Clone, Debug, Default)]
pub struct DrawList {
    pub w: f64,
    pub h: f64,
    pub theme: Theme,
    /// faint first, so bright stars are drawn on top
    pub stars: Vec<StarDraw>,
    pub lines: Vec<[f64; 4]>,
    pub labels: Vec<LabelDraw>,
    pub grid: Vec<Vec<[f64; 2]>>,
    pub fov: Vec<[f64; 2]>,
    pub crosshair: Option<[f64; 2]>,
    pub horizon: Vec<Vec<[f64; 2]>>,
    pub bodies: Vec<BodyDraw>,
    pub objects: Vec<ObjDraw>,
    pub boundaries: Vec<Vec<[f64; 2]>>,
    pub meridian: Vec<Vec<[f64; 2]>>,
    pub equator: Vec<Vec<[f64; 2]>>,
    pub ecliptic: Vec<Vec<[f64; 2]>>,
    pub altaz: Vec<Vec<[f64; 2]>>,
    /// x, y, w, h of the ground below the horizon
    pub ground: Vec<[f64; 4]>,
    pub cardinals: Vec<TextDraw>,
    pub compass: Option<Compass>,
    /// x, y, radius of the selection ring
    pub selection: Option<[f64; 3]>,
    pub culled: usize,
    /// the landscape's triangles (empty when the layer is off)
    pub landscape: landscape::LandscapeDraw,
    /// the host's own objects that were drawn, for taps (the marker is in `marks`)
    pub user: Vec<UserDraw>,
    /// the satellites and comets that were drawn, for taps (their marks are in `marks`)
    pub moving: Vec<UserDraw>,
    /// the planets' moons that were drawn (the layer `planet_moons`; their tap targets are in `moving`)
    pub pmoons: Vec<MoonDraw>,
    /// outlines of the user objects, the observation list (markers, path, next target) and the pick preview, in drawing order
    pub marks: Vec<MarkDraw>,
    /// the all-sky tiles, bottom first, drawn before everything else
    pub tiles: Vec<TileDraw>,
    /// the host's target markers that were drawn, for taps (their outlines are in `marks`)
    pub targets: Vec<TargetDraw>,
}

/// One target marker as drawn: `idx` is its place in the host's list, `r` the outer radius of what was drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct TargetDraw {
    pub idx: u32,
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

/// One moon of a planet as a dot. `eclipsed` (in the planet's shadow) is drawn as a ring, not a filled dot.
#[derive(Clone, Debug, PartialEq)]
pub struct MoonDraw {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub eclipsed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UserDraw {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub r: f64,
}
/// What a mark is, which picks its colour from the theme: a user object, a list marker, the next target, the path between list
/// markers, the pick preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    User,
    List,
    Next,
    Path,
    Pick,
    Satellite,
    Comet,
    /// a target marker's outline by state (the second cue besides colour is its shape), and the corner brackets of the selected one
    TargetPlanned,
    TargetRunning,
    TargetDone,
    TargetSkipped,
    TargetSelected,
}
#[derive(Clone, Debug, PartialEq)]
pub struct MarkDraw {
    pub kind: MarkKind,
    pub closed: bool,
    pub pts: Vec<[f64; 2]>,
}

/// Faintest star drawn, by field width: (field in degrees, magnitude) anchors of the automatic limit, from the widest field
/// to the narrowest. Between two anchors the limit is interpolated in the logarithm of the field with a smoothstep, so it is
/// continuous, has no kinks at the anchors and never falls as the field narrows. Chosen from star counts of the real pack
/// (docs/layers.md): about 250 stars at 170 degrees, 450 at 90, 700 at 45, then 700 to 1300 down to 5 degrees where the field is
/// small enough for the faint ones, and the catalogue's depth (about 11) from 1 degree.
pub const STAR_LIMIT_ANCHORS: [(f64, f64); 8] = [
    (170.0, 4.3),
    (90.0, 4.9),
    (45.0, 5.7),
    (20.0, 6.6),
    (10.0, 7.8),
    (5.0, 9.0),
    (2.0, 10.8),
    (1.0, 12.0),
];
/// A named star is labelled when it is at least this many magnitudes brighter than the (automatic) limit.
pub const LABEL_MARGIN_MAG: f64 = 1.2;
/// The widest and narrowest shift a host's `star_offset` can make, in magnitudes.
pub const STAR_OFFSET_RANGE: f64 = 3.0;

/// The automatic limiting magnitude for a field of `fov_deg` degrees, shifted by `offset` magnitudes (the host's star density:
/// about -1 for fewer stars, +1 for more).
pub fn auto_mag_limit(fov_deg: f64, offset: f64) -> f64 {
    let a = &STAR_LIMIT_ANCHORS;
    let f = if fov_deg.is_finite() { fov_deg } else { a[0].0 };
    let off = if offset.is_finite() {
        offset.clamp(-STAR_OFFSET_RANGE, STAR_OFFSET_RANGE)
    } else {
        0.0
    };
    let base = if f >= a[0].0 {
        a[0].1
    } else if f <= a[a.len() - 1].0 {
        a[a.len() - 1].1
    } else {
        let i = (0..a.len() - 1)
            .find(|&i| f <= a[i].0 && f > a[i + 1].0)
            .unwrap_or(0);
        let ((f0, m0), (f1, m1)) = (a[i], a[i + 1]);
        let t = ((f0.ln() - f.ln()) / (f0.ln() - f1.ln())).clamp(0.0, 1.0);
        m0 + (m1 - m0) * (t * t * (3.0 - 2.0 * t))
    };
    (base + off).clamp(1.0, 14.0)
}

/// Text measurement: (text, font px) -> width px. The browser passes `measureText`, the CPU raster passes the font's metrics.
pub type TextWidth<'a> = &'a dyn Fn(&str, f64) -> f64;

fn q(v: f64) -> f64 {
    (v * 16.0).round() / 16.0
}
pub fn star_size(mag: f64, density: f64) -> (f64, f64) {
    (
        (0.7 + (6.5 - mag) * 0.5).clamp(0.7, 5.5) * density,
        (0.45 + (6.5 - mag) * 0.15).clamp(0.3, 1.0),
    )
}

fn polyline_break(
    pts: impl Iterator<Item = Option<(f64, f64)>>,
    view: &View,
    out: &mut Vec<Vec<[f64; 2]>>,
) {
    let mut cur: Vec<[f64; 2]> = Vec::new();
    for p in pts {
        match p {
            Some((x, y)) if x.abs() < 20.0 * view.w && y.abs() < 20.0 * view.h => {
                cur.push([q(x), q(y)])
            }
            _ => {
                if cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
            }
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
}

/// The sky position (ra, dec, radians) of an altitude and azimuth (north through east) for a latitude and local sidereal time.
pub fn altaz_to_eq(alt: f64, az: f64, lat: f64, lst: f64) -> (f64, f64) {
    let (sa, ca) = alt.sin_cos();
    let (sp, cp) = lat.sin_cos();
    let dec = (sa * sp + ca * cp * az.cos()).clamp(-1.0, 1.0).asin();
    let hh = (-ca * az.sin()).atan2(sa * cp - ca * sp * az.cos());
    ((lst - hh).rem_euclid(2.0 * PI), dec)
}

pub fn build_draw_list(
    scene: &Scene,
    view: &View,
    theme: &Theme,
    text_width: TextWidth,
) -> DrawList {
    let mut dl = DrawList {
        w: view.w,
        h: view.h,
        theme: theme.clone(),
        ..Default::default()
    };
    dl.tiles = hips::build(scene, view);
    // the view as one rotation, for every point of the frame
    let rot = view.rotation();
    let project = |ra: f64, dec: f64| view.project_vec(&rot, &unit_vec(ra, dec));
    let (lim, margin, dens) = (view.effective_mag_limit(), 8.0, theme.density);
    let font_px = theme.font_px * dens;
    let mut pos: Vec<Option<(f64, f64)>> = vec![None; scene.len()];
    if view.layers.stars {
        // the scene is sorted brightest first: the stars fainter than the limit are one cut off the end, not a test per star
        let n = scene.mag.partition_point(|&m| m <= lim);
        dl.culled += scene.len() - n;
        for i in (0..n).rev() {
            match view.project_vec(&rot, &scene.unit[i]) {
                Some((x, y))
                    if x >= -margin
                        && y >= -margin
                        && x <= view.w + margin
                        && y <= view.h + margin =>
                {
                    let (x, y) = (q(x), q(y));
                    pos[i] = Some((x, y));
                    let (r, a) = star_size(scene.mag[i], dens);
                    dl.stars.push(StarDraw {
                        id: scene.ids[i],
                        x,
                        y,
                        r,
                        a,
                        class: scene.class[i],
                    });
                }
                _ => dl.culled += 1,
            }
        }
    }
    if view.layers.constellation_lines {
        let inside = |p: (f64, f64)| {
            p.0 > -view.w && p.0 < 2.0 * view.w && p.1 > -view.h && p.1 < 2.0 * view.h
        };
        for &(a, b) in &scene.segs {
            if let (Some(pa), Some(pb)) = (
                project(scene.ra[a], scene.dec[a]),
                project(scene.ra[b], scene.dec[b]),
            ) {
                if inside(pa) && inside(pb) {
                    dl.lines.push([q(pa.0), q(pa.1), q(pb.0), q(pb.1)]);
                }
            }
        }
    }
    if view.layers.constellation_lines {
        for pl in &scene.polylines {
            for w in pl.windows(2) {
                if let (Some(a), Some(b)) = (project(w[0].0, w[0].1), project(w[1].0, w[1].1)) {
                    if a.0.abs() < 20.0 * view.w
                        && a.1.abs() < 20.0 * view.h
                        && b.0.abs() < 20.0 * view.w
                        && b.1.abs() < 20.0 * view.h
                    {
                        dl.lines.push([q(a.0), q(a.1), q(b.0), q(b.1)]);
                    }
                }
            }
        }
    }
    if view.layers.constellation_boundaries {
        for poly in &scene.boundaries {
            let n = poly.len();
            polyline_break(
                (0..=n).map(|i| project(poly[i % n].0, poly[i % n].1)),
                view,
                &mut dl.boundaries,
            );
        }
    }
    if view.layers.grid_equatorial {
        for h in 0..24 {
            let ra = h as f64 * 15f64.to_radians();
            polyline_break(
                (-80..=80)
                    .step_by(4)
                    .map(|d| project(ra, (d as f64).to_radians())),
                view,
                &mut dl.grid,
            );
        }
        for d in (-75..=75).step_by(15) {
            let dec = (d as f64).to_radians();
            polyline_break(
                (0..=180).map(|k| project(k as f64 * 2f64.to_radians(), dec)),
                view,
                &mut dl.grid,
            );
        }
    }
    // bodies
    if view.layers.planets {
        for b in &scene.bodies {
            let (ra, dec) = (b.ra_deg.to_radians(), b.dec_deg.to_radians());
            if let Some((x, y, k)) = view.project_sc(ra, dec.sin(), dec.cos()) {
                if x >= -20.0 && y >= -20.0 && x <= view.w + 20.0 && y <= view.h + 20.0 {
                    let picture = b.picture();
                    // the true apparent size, but never too small to see the picture
                    let min = if picture.is_some() { 7.0 } else { 3.5 };
                    let r = (b.size_deg.to_radians() / 2.0 * view.scale * k).max(min * dens);
                    // the screen direction of a position angle: a step of 0.01 rad from the body toward it
                    let toward = |pa: f64| {
                        let eps = 0.01f64;
                        let d2 = (dec + eps * pa.cos()).clamp(-1.55, 1.55);
                        let r2 = ra + eps * pa.sin() / dec.cos().max(0.05);
                        let (x2, y2, _) = view.project_sc(r2, d2.sin(), d2.cos())?;
                        let (dx, dy) = (x2 - x, y2 - y);
                        ((dx * dx + dy * dy) > 1e-18).then(|| dy.atan2(dx))
                    };
                    let limb_px = b.limb_deg.and_then(|pa| toward(pa.to_radians()));
                    let (mut north_px, mut ring) = (-PI / 2.0, None);
                    if let Some(i) = picture {
                        let (pra, pdec) = (POLES[i].0.to_radians(), POLES[i].1.to_radians());
                        let (sa, ca) = (pra - ra).sin_cos();
                        let pa = (pdec.cos() * sa)
                            .atan2(pdec.sin() * dec.cos() - pdec.cos() * dec.sin() * ca);
                        north_px = toward(pa).unwrap_or(north_px);
                        if BODY_IMAGES[i] == "saturn" {
                            ring = Some(-(pdec.sin() * dec.sin() + pdec.cos() * dec.cos() * ca));
                        }
                    }
                    dl.bodies.push(BodyDraw {
                        id: BODY_ID_BASE + b.id,
                        name: b.name.clone(),
                        kind: b.kind.clone(),
                        x: q(x),
                        y: q(y),
                        r: q(r),
                        phase: b.phase,
                        limb_px,
                        image: picture,
                        north_px,
                        ring,
                    });
                }
            }
        }
    }
    // deep-sky objects: an ellipse of the catalogued size (at least 3 px), brightest first, at most 600
    if view.layers.deep_sky_objects {
        let obj_lim = lim + 3.0;
        let mut n = 0;
        for (i, o) in scene.objects.iter().enumerate() {
            let mag = o.mag.unwrap_or(99.0);
            let (ra, dec) = (o.ra_deg.to_radians(), o.dec_deg.to_radians());
            let Some((x, y, k)) = view.project_sc(ra, dec.sin(), dec.cos()) else {
                continue;
            };
            if x < -40.0 || y < -40.0 || x > view.w + 40.0 || y > view.h + 40.0 {
                continue;
            }
            let major = (o.major_arcmin.unwrap_or(0.0) / 60.0).to_radians() / 2.0 * view.scale * k;
            let minor = o
                .minor_arcmin
                .map_or(major, |m| (m / 60.0).to_radians() / 2.0 * view.scale * k);
            if mag > obj_lim && major < 6.0 {
                continue;
            }
            let (rx, ry) = (
                major.max(3.0 * dens),
                minor.max(3.0 * dens * 0.6).min(major.max(3.0 * dens)),
            );
            let pa = o.pa_deg.unwrap_or(0.0).to_radians();
            dl.objects.push(ObjDraw {
                id: DSO_ID_BASE + i as u32,
                x: q(x),
                y: q(y),
                rx: q(rx),
                ry: q(ry),
                rot: match view.frame {
                    Frame::Equatorial => (-pa.cos()).atan2(-pa.sin()),
                    _ => (-pa.cos()).atan2(-pa.sin()) + view.north_angle(ra, dec),
                },
                kind: o.kind,
            });
            n += 1;
            if n >= 600 {
                break;
            }
        }
    }
    // the host's own objects (diamonds), the observation list (rings, numbers, the path, the next target) and the pick preview
    let ring = |x: f64, y: f64, r: f64, n: usize| -> Vec<[f64; 2]> {
        (0..n)
            .map(|k| {
                let a = k as f64 / n as f64 * 2.0 * PI;
                [q(x + r * a.cos()), q(y + r * a.sin())]
            })
            .collect()
    };
    if view.layers.user_objects {
        for (i, o) in scene.user_objects.iter().enumerate() {
            let (ra, dec) = (o.ra_deg.to_radians(), o.dec_deg.to_radians());
            let Some((x, y, k)) = view.project_sc(ra, dec.sin(), dec.cos()) else {
                continue;
            };
            if x < -40.0 || y < -40.0 || x > view.w + 40.0 || y > view.h + 40.0 {
                continue;
            }
            let size = o
                .size_arcmin
                .map_or(0.0, |s| (s / 60.0).to_radians() / 2.0 * view.scale * k);
            let r = size.max(5.5 * dens);
            dl.user.push(UserDraw {
                id: USER_ID_BASE + i as u32,
                x: q(x),
                y: q(y),
                r: q(r),
            });
            dl.marks.push(MarkDraw {
                kind: MarkKind::User,
                closed: true,
                pts: vec![
                    [q(x), q(y - r)],
                    [q(x + r), q(y)],
                    [q(x), q(y + r)],
                    [q(x - r), q(y)],
                ],
            });
        }
    }
    // satellites and comets: the host's elements, placed at the component's time. A marker for each (a square, a small ring with a short
    // tail pointing away from the Sun), a tap target, and a label for the named stations, the brighter comets and the selected one
    let mut moving_cands: Vec<(u32, String, f64, f64, f64)> = Vec::new();
    let on_screen =
        |x: f64, y: f64| x >= -40.0 && y >= -40.0 && x <= view.w + 40.0 && y <= view.h + 40.0;
    if view.layers.satellites {
        for (i, e) in scene.moving.sats.iter().enumerate() {
            let Some(l) = e.look else { continue };
            if !scene.moving.show_all_sats && l.alt_deg <= 0.0 {
                continue;
            }
            let (ra, dec) = (l.ra_deg.to_radians(), l.dec_deg.to_radians());
            let Some((x, y, _)) = view.project_sc(ra, dec.sin(), dec.cos()) else {
                continue;
            };
            if !on_screen(x, y) {
                continue;
            }
            let id = SAT_ID_BASE + i as u32;
            let h = 3.5 * dens;
            dl.moving.push(UserDraw {
                id,
                x: q(x),
                y: q(y),
                r: q(h * 1.7),
            });
            dl.marks.push(MarkDraw {
                kind: MarkKind::Satellite,
                closed: true,
                pts: vec![
                    [q(x - h), q(y - h)],
                    [q(x + h), q(y - h)],
                    [q(x + h), q(y + h)],
                    [q(x - h), q(y + h)],
                ],
            });
            if view.selected == Some(id)
                || satellites::is_named_station(e.sat.norad_id, &e.sat.name)
            {
                let text = if e.sat.name.is_empty() {
                    e.sat.norad_id.to_string()
                } else {
                    e.sat.name.clone()
                };
                moving_cands.push((id, text, x, y, h * 1.7));
            }
        }
    }
    if view.layers.comets {
        for (i, e) in scene.moving.comets.iter().enumerate() {
            let Some(st) = e.state else { continue };
            let (ra, dec) = (st.ra_deg.to_radians(), st.dec_deg.to_radians());
            let Some((x, y, _)) = view.project_sc(ra, dec.sin(), dec.cos()) else {
                continue;
            };
            if !on_screen(x, y) {
                continue;
            }
            let id = COMET_ID_BASE + i as u32;
            let r = 4.0 * dens;
            dl.moving.push(UserDraw {
                id,
                x: q(x),
                y: q(y),
                r: q(r * 1.5),
            });
            dl.marks.push(MarkDraw {
                kind: MarkKind::Comet,
                closed: true,
                pts: ring(x, y, r, 12),
            });
            if let (Some(tr), Some(td)) = (st.tail_ra_deg, st.tail_dec_deg) {
                if let Some((tx, ty)) = project(tr.to_radians(), td.to_radians()) {
                    let (dx, dy) = (tx - x, ty - y);
                    let n = dx.hypot(dy);
                    if n > 1e-6 {
                        let len = 26.0 * dens;
                        dl.marks.push(MarkDraw {
                            kind: MarkKind::Comet,
                            closed: false,
                            pts: vec![
                                [q(x + dx / n * r), q(y + dy / n * r)],
                                [q(x + dx / n * len), q(y + dy / n * len)],
                            ],
                        });
                    }
                }
            }
            if view.selected == Some(id) || st.mag <= moving::COMET_LABEL_MAG {
                let text = if e.el.name.is_empty() {
                    e.el.designation.clone()
                } else {
                    e.el.name.clone()
                };
                moving_cands.push((id, text, x, y, r * 1.5));
            }
        }
    }
    // the planets' moons: each at its true place around the planet as drawn, hidden behind the globe, and where it would only crowd the
    // stand-in disc of a far planet (the planet is drawn at least 7 px wide: a moon inside that is not drawn). A dot by magnitude class.
    if view.layers.planet_moons && view.layers.planets {
        for st in &scene.moving.moons {
            let m = &moons::MOONS[st.def];
            let Some(b) = scene.moon_planet(st.def) else {
                continue;
            };
            let (pra, pdec) = (b.ra_deg.to_radians(), b.dec_deg.to_radians());
            let Some((px, py, pk)) = view.project_sc(pra, pdec.sin(), pdec.cos()) else {
                continue;
            };
            let true_r = b.size_deg.to_radians() / 2.0 * view.scale * pk;
            let r_draw = true_r.max(7.0 * dens);
            let (ra, dec) = tangent_to_sky((pra, pdec), st.xi, st.eta);
            let Some((x, y, _)) = view.project_sc(ra, dec.sin(), dec.cos()) else {
                continue;
            };
            if !on_screen(x, y) {
                continue;
            }
            let dist = (x - px).hypot(y - py);
            let behind = st.behind_km > 0.0;
            if (behind && dist < r_draw) || (!behind && dist < r_draw && true_r < r_draw) {
                continue;
            }
            let id = MOON_ID_BASE + st.def as u32;
            let r = if m.mag <= 6.5 {
                3.4
            } else if m.mag <= 11.0 {
                2.6
            } else {
                1.9
            } * dens;
            dl.pmoons.push(MoonDraw {
                id,
                x: q(x),
                y: q(y),
                r: q(r),
                eclipsed: st.eclipsed,
            });
            dl.moving.push(UserDraw {
                id,
                x: q(x),
                y: q(y),
                r: q(r * 1.8),
            });
            // named only where the moon stands clear of the planet's disc, or when it is the selected one
            if view.selected == Some(id) || dist >= r_draw + 18.0 * dens {
                moving_cands.push((id, scene.moon_name(st.def), x, y, r * 1.8));
            }
        }
    }
    // the list: (position on screen, the sky position) of each id that is known now, with its place in the list
    let mut listed: Vec<(usize, (f64, f64))> = Vec::new();
    if view.layers.observation_list {
        for (i, hid) in view.list.ids.iter().enumerate() {
            if let Some(p) = scene.position_of_host_id(hid) {
                if let Some((x, y)) = project(p.0, p.1) {
                    listed.push((i, (x, y)));
                }
            }
        }
        if view.list.path {
            let known: Vec<(f64, f64)> = view
                .list
                .ids
                .iter()
                .filter_map(|h| scene.position_of_host_id(h))
                .collect();
            for w in known.windows(2) {
                let mut pieces: Vec<Vec<[f64; 2]>> = Vec::new();
                polyline_break(
                    userobjects::great_circle(w[0], w[1])
                        .into_iter()
                        .map(|p| project(p.0, p.1)),
                    view,
                    &mut pieces,
                );
                for pts in pieces {
                    dl.marks.push(MarkDraw {
                        kind: MarkKind::Path,
                        closed: false,
                        pts,
                    });
                }
            }
        }
        for &(i, (x, y)) in &listed {
            if x < -40.0 || y < -40.0 || x > view.w + 40.0 || y > view.h + 40.0 {
                continue;
            }
            let kind = if view.list.next == Some(i) {
                MarkKind::Next
            } else {
                MarkKind::List
            };
            let r = if kind == MarkKind::Next { 15.0 } else { 10.0 } * dens;
            dl.marks.push(MarkDraw {
                kind,
                closed: true,
                pts: ring(x, y, r, if kind == MarkKind::Next { 24 } else { 16 }),
            });
        }
    }
    // the host's target markers: a ring by state (planned a circle, running a double circle, done a square, skipped a circle with a
    // slash: the shape is the second cue besides colour), corner brackets when selected; the label goes through the declutter below
    let mut marker_cands: Vec<(u32, String, f64, f64, f64)> = Vec::new();
    for (i, m) in view.markers.iter().enumerate() {
        let Some((ra, dec)) = markers::position(scene, m) else {
            continue;
        };
        let Some((x, y)) = project(ra, dec) else {
            continue;
        };
        if !on_screen(x, y) {
            continue;
        }
        let r = 14.0 * dens;
        let mut outer = r;
        let mut mark = |kind: MarkKind, closed: bool, pts: Vec<[f64; 2]>| {
            dl.marks.push(MarkDraw { kind, closed, pts });
        };
        match m.state {
            markers::MarkerState::Planned => {
                mark(MarkKind::TargetPlanned, true, ring(x, y, r, 28));
            }
            markers::MarkerState::Running => {
                outer = r + 4.0 * dens;
                mark(MarkKind::TargetRunning, true, ring(x, y, r, 28));
                mark(MarkKind::TargetRunning, true, ring(x, y, outer, 32));
            }
            markers::MarkerState::Done => {
                let h = r * 0.85;
                mark(
                    MarkKind::TargetDone,
                    true,
                    vec![
                        [q(x - h), q(y - h)],
                        [q(x + h), q(y - h)],
                        [q(x + h), q(y + h)],
                        [q(x - h), q(y + h)],
                    ],
                );
            }
            markers::MarkerState::Skipped => {
                let k = r * 0.72;
                mark(MarkKind::TargetSkipped, true, ring(x, y, r, 28));
                mark(
                    MarkKind::TargetSkipped,
                    false,
                    vec![[q(x - k), q(y + k)], [q(x + k), q(y - k)]],
                );
            }
        }
        if m.selected {
            let (c, a) = (outer + 5.0 * dens, 6.0 * dens);
            outer = c;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                mark(
                    MarkKind::TargetSelected,
                    false,
                    vec![
                        [q(x + sx * c), q(y + sy * (c - a))],
                        [q(x + sx * c), q(y + sy * c)],
                        [q(x + sx * (c - a)), q(y + sy * c)],
                    ],
                );
            }
        }
        dl.targets.push(TargetDraw {
            idx: i as u32,
            x: q(x),
            y: q(y),
            r: q(outer),
        });
        if !m.label.is_empty() {
            marker_cands.push((
                markers::MARKER_LABEL_BASE + i as u32,
                m.label.clone(),
                x,
                y,
                outer,
            ));
        }
    }
    if let Some((ra, dec)) = view.pick {
        if let Some((x, y)) = project(ra, dec) {
            let (g, l) = (4.0 * dens, 14.0 * dens);
            for (a, b) in [
                ([x - l, y], [x - g, y]),
                ([x + g, y], [x + l, y]),
                ([x, y - l], [x, y - g]),
                ([x, y + g], [x, y + l]),
            ] {
                dl.marks.push(MarkDraw {
                    kind: MarkKind::Pick,
                    closed: false,
                    pts: vec![[q(a[0]), q(a[1])], [q(b[0]), q(b[1])]],
                });
            }
        }
    }
    // labels: bodies first, then the named stars brightest first; four places around the object, first free one wins
    {
        let mut placed: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut cands: Vec<(u32, String, f64, f64, f64)> = dl
            .bodies
            .iter()
            .map(|b| (b.id, b.name.clone(), b.x, b.y, b.r))
            .collect();
        for u in &dl.user {
            cands.push((
                u.id,
                scene.user_objects[(u.id - USER_ID_BASE) as usize]
                    .name
                    .clone(),
                u.x,
                u.y,
                u.r,
            ));
        }
        cands.append(&mut moving_cands);
        // the markers' labels are the point of them: they are placed first, so a star's name gives way to them
        cands.splice(0..0, marker_cands.iter().cloned());
        let label_lim = view.label_mag_limit();
        for &i in scene.label_stars.iter().filter(|_| view.layers.star_labels) {
            if scene.mag[i] > label_lim {
                continue;
            }
            if let (Some((x, y)), Some(n)) = (pos[i], &scene.names[i]) {
                cands.push((
                    scene.ids[i],
                    n.clone(),
                    x,
                    y,
                    star_size(scene.mag[i], dens).0,
                ));
            }
        }
        if view.layers.deep_sky_objects && view.layers.deep_sky_labels {
            for o in &dl.objects {
                let i = (o.id - DSO_ID_BASE) as usize;
                let ob = &scene.objects[i];
                let messier = ob.names.iter().any(|n| n.starts_with("M "));
                // an object with no magnitude (a dark cloud, an emission region) is labelled by its size alone, and a dark one only when it
                // is large on the screen: there are about two thousand of them along the Milky Way
                let big = o.rx
                    > if ob.mag.is_none() && ob.kind == packfmt::objects::kind::DARK_NEBULA {
                        20.0
                    } else {
                        12.0
                    };
                if messier || ob.mag.is_some_and(|m| m <= lim - 0.5) || big {
                    cands.push((o.id, scene.object_label(i), o.x, o.y, o.rx));
                }
            }
        }
        if view.fov_deg() >= 12.0 && view.layers.constellation_names {
            for (i, c) in scene.con_labels.iter().enumerate() {
                if let Some((x, y)) = project(c.ra, c.dec) {
                    cands.push((CON_ID_BASE + i as u32, c.name.clone(), x, y, 0.0));
                }
            }
        }
        for (id, text, x, y, r) in cands {
            let (w, h) = (text_width(&text, font_px), font_px);
            let off = r + 3.0;
            for (cx, cy) in [
                (x + off, y - h - 1.0),
                (x + off, y + 2.0),
                (x - off - w, y - h - 1.0),
                (x - off - w, y + 2.0),
            ] {
                let (cx, cy) = (cx.round(), cy.round());
                if cx < 0.0 || cy < 0.0 || cx + w > view.w || cy + h > view.h {
                    continue;
                }
                if placed.iter().any(|p| {
                    cx < p.0 + p.2 + 2.0
                        && p.0 < cx + w + 2.0
                        && cy < p.1 + p.3 + 2.0
                        && p.1 < cy + h + 2.0
                }) {
                    continue;
                }
                placed.push((cx, cy, w, h));
                dl.labels.push(LabelDraw {
                    id,
                    text,
                    x: cx,
                    y: cy,
                    w,
                    h,
                });
                break;
            }
        }
    }
    // a marker's label that found no free place is still shown, beside its ring (like the list's numbers)
    for (id, text, x, y, r) in marker_cands {
        if !dl.labels.iter().any(|l| l.id == id) {
            let w = text_width(&text, font_px);
            dl.labels.push(LabelDraw {
                id,
                text,
                x: (x + r + 3.0).round(),
                y: (y - font_px - 1.0).round(),
                w,
                h: font_px,
            });
        }
    }
    // the order numbers of the list, always shown (they are the point of it), beside the rings
    for &(i, (x, y)) in &listed {
        if x < -40.0 || y < -40.0 || x > view.w + 40.0 || y > view.h + 40.0 {
            continue;
        }
        let text = (i + 1).to_string();
        let w = text_width(&text, font_px);
        dl.labels.push(LabelDraw {
            id: u32::MAX - i as u32,
            text,
            x: (x + 8.0 * dens).round(),
            y: (y - 8.0 * dens - font_px).round(),
            w,
            h: font_px,
        });
    }
    if let Some(m) = view.frame_at.or(view.mount) {
        if view.layers.fov {
            let c = view.fov_corners_sky(m);
            for s in 0..4 {
                let (a, b) = (c[s], c[(s + 1) % 4]);
                let mut dra = b.0 - a.0;
                if dra > PI {
                    dra -= 2.0 * PI
                } else if dra < -PI {
                    dra += 2.0 * PI
                }
                for k in 0..8 {
                    let t = k as f64 / 8.0;
                    if let Some((x, y)) = project(a.0 + dra * t, a.1 + (b.1 - a.1) * t) {
                        dl.fov.push([q(x), q(y)]);
                    }
                }
            }
        }
    }
    if let (Some(m), true) = (view.mount, view.layers.mount_crosshair) {
        if let Some((x, y)) = project(m.0, m.1) {
            dl.crosshair = Some([q(x), q(y)]);
        }
    }
    if view.layers.horizon {
        let (sp, cp) = scene.lat.sin_cos();
        polyline_break(
            (0..=180).map(|k| {
                let az = (k as f64 * 2.0).to_radians();
                let dec = (cp * az.cos()).clamp(-1.0, 1.0).asin();
                let hh = (-az.sin()).atan2(-az.cos() * sp);
                project((scene.lst - hh).rem_euclid(2.0 * PI), dec)
            }),
            view,
            &mut dl.horizon,
        );
    }
    let site = (scene.lat, scene.lst);
    if view.layers.equator {
        polyline_break(
            (0..=180).map(|k| project(k as f64 * 2f64.to_radians(), 0.0)),
            view,
            &mut dl.equator,
        );
    }
    if view.layers.ecliptic {
        let eps = 23.439_281f64.to_radians();
        polyline_break(
            (0..=180).map(|k| {
                let l = k as f64 * 2f64.to_radians();
                project(
                    (l.sin() * eps.cos()).atan2(l.cos()).rem_euclid(2.0 * PI),
                    (l.sin() * eps.sin()).asin(),
                )
            }),
            view,
            &mut dl.ecliptic,
        );
    }
    if view.layers.meridian && scene.site_set {
        for half in [0.0, PI] {
            polyline_break(
                (-90..=90).step_by(3).map(|d| {
                    project(
                        (site.1 + half).rem_euclid(2.0 * PI),
                        (d as f64).to_radians(),
                    )
                }),
                view,
                &mut dl.meridian,
            );
        }
    }
    if view.layers.grid_altaz {
        for alt in [30.0f64, 60.0] {
            polyline_break(
                (0..=120).map(|k| {
                    let (r, d) = altaz_to_eq(
                        (alt).to_radians(),
                        (k as f64 * 3.0).to_radians(),
                        site.0,
                        site.1,
                    );
                    project(r, d)
                }),
                view,
                &mut dl.altaz,
            );
        }
        for az in (0..360).step_by(30) {
            polyline_break(
                (0..=18).map(|k| {
                    let (r, d) = altaz_to_eq(
                        (k as f64 * 5.0).to_radians(),
                        (az as f64).to_radians(),
                        site.0,
                        site.1,
                    );
                    project(r, d)
                }),
                view,
                &mut dl.altaz,
            );
        }
    }
    if view.layers.horizon_fill {
        // the ground: runs of 6 px cells whose centre is below the horizon
        let step = 6.0;
        let (sp, cp) = site.0.sin_cos();
        let mut y = 0.0;
        while y < view.h {
            let mut run: Option<f64> = None;
            let mut x = 0.0;
            while x <= view.w + step {
                let below = x < view.w && {
                    let (ra, dec) = view.unproject(x + step / 2.0, y + step / 2.0);
                    let hh = site.1 - ra;
                    dec.sin() * sp + dec.cos() * cp * hh.cos() < 0.0
                };
                match (below, run) {
                    (true, None) => run = Some(x),
                    (false, Some(x0)) => {
                        dl.ground.push([x0, y, x - x0, step]);
                        run = None;
                    }
                    _ => {}
                }
                x += step;
            }
            y += step;
        }
    }
    if view.layers.cardinals && scene.site_set {
        for (k, name) in view.cardinals.iter().enumerate() {
            let (r, d) = altaz_to_eq(0.0, (k as f64 * 90.0).to_radians(), site.0, site.1);
            if let Some((x, y)) = project(r, d) {
                if x >= 0.0 && y >= 0.0 && x <= view.w && y <= view.h {
                    dl.cardinals.push(TextDraw {
                        text: name.clone(),
                        x: q(x),
                        y: q(y),
                    });
                }
            }
        }
    }
    if let (Some(m), true, true) = (
        view.frame_at.or(view.mount),
        view.layers.fov,
        view.layers.fov_compass,
    ) {
        let c = view.fov_corners_sky(m);
        if let (Some(o), Some(p0), Some(pn), Some(pe)) = (
            project(c[0].0, c[0].1),
            project(m.0, m.1),
            project(m.0, m.1 + 0.01),
            project(m.0 + 0.01 / m.1.cos().max(0.01), m.1),
        ) {
            let unit = |a: (f64, f64)| {
                let (dx, dy) = (a.0 - p0.0, a.1 - p0.1);
                let n = dx.hypot(dy).max(1e-9);
                [q(dx / n * 18.0 * dens), q(dy / n * 18.0 * dens)]
            };
            dl.compass = Some(Compass {
                o: [q(o.0), q(o.1)],
                n: unit(pn),
                e: unit(pe),
                n_text: view.cardinals[0].clone(),
                e_text: view.cardinals[1].clone(),
            });
        }
    }
    if let Some(id) = view.selected.filter(|_| view.layers.selection) {
        let p = dl
            .bodies
            .iter()
            .find(|b| b.id == id)
            .map(|b| (b.x, b.y, b.r))
            .or_else(|| {
                dl.objects
                    .iter()
                    .find(|o| o.id == id)
                    .map(|o| (o.x, o.y, o.rx))
            })
            .or_else(|| dl.user.iter().find(|u| u.id == id).map(|u| (u.x, u.y, u.r)))
            .or_else(|| {
                dl.moving
                    .iter()
                    .find(|u| u.id == id)
                    .map(|u| (u.x, u.y, u.r))
            })
            .or_else(|| {
                dl.stars
                    .iter()
                    .find(|s| s.id == id)
                    .map(|s| (s.x, s.y, s.r))
            });
        if let Some((x, y, r)) = p {
            dl.selection = Some([x, y, r + 6.0 * dens]);
        }
    }
    dl.landscape = landscape::build(scene, view, theme, &view.landscape);
    dl
}

/// The target marker under a tap (its place in the host's list), nearest first: the tap area is 22 px around the middle (a 44 px
/// finger target), or the whole ring when that is larger. Markers answer before anything under them: the host put them there.
pub fn hit_marker(dl: &DrawList, x: f64, y: f64) -> Option<usize> {
    let mut best: Option<(f64, u32)> = None;
    for t in &dl.targets {
        let d = (t.x - x).hypot(t.y - y);
        if d <= 22.0f64.max(t.r) && best.is_none_or(|b| d < b.0) {
            best = Some((d, t.idx));
        }
    }
    best.map(|b| b.1 as usize)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub id: u32,
    pub is_body: bool,
    pub ra: f64,
    pub dec: f64,
    pub dist_px: f64,
}

/// The one output the real feature needs: the nearest drawn object to a tap and its RA/Dec (for a Go to). Bodies win over stars.
pub fn hit_test(scene: &Scene, dl: &DrawList, x: f64, y: f64, radius_px: f64) -> Option<Hit> {
    // the user is tapping the ground: nothing behind it is selected (the rule: below the landscape's horizon, a tap hits no sky object)
    if dl.landscape.on_ground(x, y) {
        return None;
    }
    let radius_px = radius_px * dl.theme.density;
    let mut best: Option<(f64, u32, bool)> = None;
    for b in &dl.bodies {
        let d = (b.x - x).hypot(b.y - y);
        if d <= radius_px.max(b.r) && best.is_none_or(|p| d < p.0) {
            best = Some((d, b.id, true));
        }
    }
    // a moon of a planet wins over the planet when the tap is nearer to it (the moons are small and close to the disc)
    for u in dl.moving.iter().filter(|u| u.id >= MOON_ID_BASE) {
        let d = (u.x - x).hypot(u.y - y);
        if d <= radius_px.max(u.r) && best.is_none_or(|p| d < p.0) {
            best = Some((d, u.id, false));
        }
    }
    // the host's own objects come before a star or a catalogue object under the same marker: someone placed them on purpose
    if best.is_none() {
        for u in &dl.user {
            let d = (u.x - x).hypot(u.y - y);
            if d <= radius_px.max(u.r) && best.is_none_or(|b| d < b.0) {
                best = Some((d, u.id, false));
            }
        }
    }
    // a satellite or comet marker also answers before a star or object under it: the host asked for them to be shown
    if best.is_none() {
        for u in &dl.moving {
            let d = (u.x - x).hypot(u.y - y);
            if d <= radius_px.max(u.r) && best.is_none_or(|b| d < b.0) {
                best = Some((d, u.id, false));
            }
        }
    }
    if best.is_none() {
        let mut obj: Option<(f64, u32)> = None;
        for o in &dl.objects {
            let d = (o.x - x).hypot(o.y - y);
            if d <= radius_px.max(o.rx) && obj.is_none_or(|b| d < b.0) {
                obj = Some((d, o.id));
            }
        }
        let mut star: Option<(f64, u32)> = None;
        for s in &dl.stars {
            let d = (s.x - x).hypot(s.y - y);
            if d <= radius_px && star.is_none_or(|b| d < b.0 || (d == b.0 && s.id < b.1)) {
                star = Some((d, s.id));
            }
        }
        // a star right under the finger wins over the object behind it
        best = match (star, obj) {
            (Some(s), Some(o)) => Some(if s.0 < o.0 + 6.0 {
                (s.0, s.1, false)
            } else {
                (o.0, o.1, false)
            }),
            (Some(s), None) => Some((s.0, s.1, false)),
            (None, Some(o)) => Some((o.0, o.1, false)),
            (None, None) => None,
        };
    }
    best.and_then(|(d, id, is_body)| {
        if is_body {
            let b = scene.bodies.iter().find(|b| BODY_ID_BASE + b.id == id)?;
            Some(Hit {
                id,
                is_body,
                ra: b.ra_deg.to_radians(),
                dec: b.dec_deg.to_radians(),
                dist_px: d,
            })
        } else {
            if id >= SAT_ID_BASE {
                let (ra, dec) = scene.moving_position(id)?;
                return Some(Hit {
                    id,
                    is_body,
                    ra: ra.to_radians(),
                    dec: dec.to_radians(),
                    dist_px: d,
                });
            }
            if id >= USER_ID_BASE {
                let o = scene.user_objects.get((id - USER_ID_BASE) as usize)?;
                return Some(Hit {
                    id,
                    is_body,
                    ra: o.ra_deg.to_radians(),
                    dec: o.dec_deg.to_radians(),
                    dist_px: d,
                });
            }
            if id >= DSO_ID_BASE {
                let o = scene.objects.get((id - DSO_ID_BASE) as usize)?;
                return Some(Hit {
                    id,
                    is_body,
                    ra: o.ra_deg.to_radians(),
                    dec: o.dec_deg.to_radians(),
                    dist_px: d,
                });
            }
            let i = scene.index_of(id)?;
            Some(Hit {
                id,
                is_body,
                ra: scene.ra[i],
                dec: scene.dec[i],
                dist_px: d,
            })
        }
    })
}

/// A string as a JSON literal (quotes included): every text that goes into JSON by hand goes through this, never `format!("\"{}\"")`: a
/// quote, a backslash or a control character in an object name must not break the page's `JSON.parse` (security review F3).
pub fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

impl DrawList {
    /// Deterministic JSON of what is drawn: the "state export" a test or an accessible list reads.
    pub fn to_json(&self) -> String {
        let mut s = String::new();
        let _ = write!(
            s,
            "{{\"w\":{},\"h\":{},\"theme\":{},\"culled\":{},\"stars\":[",
            self.w,
            self.h,
            json_str(&self.theme.name),
            self.culled
        );
        for (i, t) in self.stars.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(
                s,
                "[{},{:.2},{:.2},{:.2},{:.2},{}]",
                t.id, t.x, t.y, t.r, t.a, t.class
            );
        }
        s.push_str("],\"lines\":[");
        for (i, l) in self.lines.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "[{:.2},{:.2},{:.2},{:.2}]", l[0], l[1], l[2], l[3]);
        }
        s.push_str("],\"labels\":[");
        for (i, l) in self.labels.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(
                s,
                "{{\"id\":{},\"text\":{},\"x\":{},\"y\":{},\"w\":{:.2},\"h\":{:.2}}}",
                l.id,
                json_str(&l.text),
                l.x,
                l.y,
                l.w,
                l.h
            );
        }
        s.push_str("],\"bodies\":[");
        for (i, b) in self.bodies.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(
                s,
                "{{\"id\":{},\"name\":{},\"x\":{:.2},\"y\":{:.2},\"r\":{:.2}}}",
                b.id,
                json_str(&b.name),
                b.x,
                b.y,
                b.r
            );
        }
        s.push_str("],\"fov\":[");
        for (i, p) in self.fov.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "[{:.2},{:.2}]", p[0], p[1]);
        }
        s.push_str("],\"crosshair\":");
        match self.crosshair {
            Some(c) => {
                let _ = write!(s, "[{:.2},{:.2}]", c[0], c[1]);
            }
            None => s.push_str("null"),
        }
        // only when there is something: the draw list JSON of a view without user objects or a list is as it always was
        if self.user.is_empty() && self.marks.is_empty() {
            s.push_str(",\"selection\":");
        } else {
            s.push_str(",\"user\":[");
            for (i, u) in self.user.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                let _ = write!(s, "[{},{:.2},{:.2},{:.2}]", u.id, u.x, u.y, u.r);
            }
            s.push_str("],\"marks\":[");
            for (i, m) in self.marks.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                let k = match m.kind {
                    MarkKind::User => "user",
                    MarkKind::List => "list",
                    MarkKind::Next => "next",
                    MarkKind::Path => "path",
                    MarkKind::Pick => "pick",
                    MarkKind::Satellite => "satellite",
                    MarkKind::Comet => "comet",
                    MarkKind::TargetPlanned => "target_planned",
                    MarkKind::TargetRunning => "target_running",
                    MarkKind::TargetDone => "target_done",
                    MarkKind::TargetSkipped => "target_skipped",
                    MarkKind::TargetSelected => "target_selected",
                };
                let _ = write!(s, "{{\"kind\":\"{k}\",\"points\":{}}}", m.pts.len());
            }
            s.push_str("],\"selection\":");
        }
        match self.selection {
            Some(c) => {
                let _ = write!(s, "[{:.2},{:.2},{:.2}]", c[0], c[1], c[2]);
            }
            None => s.push_str("null"),
        }
        if !self.tiles.is_empty() {
            s.push_str(",\"tiles\":[");
            for (i, t) in self.tiles.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                let _ = write!(s, "[{},{},{},{:.2}]", t.key.0, t.key.1, t.key.2, t.alpha);
            }
            s.push(']');
        }
        // the host's satellites and comets that were drawn: [id, x, y], only when there are some
        for (k, lo, hi) in [
            ("satellites", SAT_ID_BASE, COMET_ID_BASE),
            ("comets", COMET_ID_BASE, MOON_ID_BASE),
        ] {
            let v: Vec<&UserDraw> = self
                .moving
                .iter()
                .filter(|u| u.id >= lo && u.id < hi)
                .collect();
            if !v.is_empty() {
                let _ = write!(s, ",\"{k}\":[");
                for (i, u) in v.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    let _ = write!(s, "[{},{:.2},{:.2}]", u.id, u.x, u.y);
                }
                s.push(']');
            }
        }
        if !self.pmoons.is_empty() {
            s.push_str(",\"planet_moons\":[");
            for (i, m) in self.pmoons.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                let _ = write!(
                    s,
                    "[{},{:.2},{:.2},{:.2},{}]",
                    m.id,
                    m.x,
                    m.y,
                    m.r,
                    u8::from(m.eclipsed)
                );
            }
            s.push(']');
        }
        if !self.targets.is_empty() {
            s.push_str(",\"markers\":[");
            for (i, t) in self.targets.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                let _ = write!(s, "[{},{:.2},{:.2},{:.2}]", t.idx, t.x, t.y, t.r);
            }
            s.push(']');
        }
        if !self.objects.is_empty() {
            s.push_str(",\"objects\":[");
            for (i, o) in self.objects.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                let _ = write!(
                    s,
                    "[{},{:.2},{:.2},{:.2},{:.2}]",
                    o.id, o.x, o.y, o.rx, o.ry
                );
            }
            s.push(']');
        }
        for (k, v) in [
            ("meridian", &self.meridian),
            ("equator", &self.equator),
            ("ecliptic", &self.ecliptic),
            ("altaz", &self.altaz),
        ] {
            if !v.is_empty() {
                let _ = write!(s, ",\"{k}_pieces\":{}", v.len());
            }
        }
        if !self.ground.is_empty() {
            let _ = write!(s, ",\"ground_cells\":{}", self.ground.len());
        }
        if !self.landscape.is_empty() {
            let _ = write!(
                s,
                ",\"landscape\":{{\"textured\":{},\"triangles\":{},\"ground_triangles\":{},\"opacity\":{},\"brightness\":{}}}",
                self.landscape.textured,
                self.landscape.triangles(),
                self.landscape.ground.len(),
                self.landscape.opacity,
                self.landscape.brightness
            );
        }
        if !self.cardinals.is_empty() {
            let _ = write!(
                s,
                ",\"cardinals\":[{}]",
                self.cardinals
                    .iter()
                    .map(|c| format!("[\"{}\",{:.1},{:.1}]", c.text, c.x, c.y))
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
        if let Some(c) = &self.compass {
            let _ = write!(s, ",\"compass\":[{:.1},{:.1}]", c.o[0], c.o[1]);
        }
        if !self.boundaries.is_empty() {
            let _ = write!(s, ",\"boundary_pieces\":{}", self.boundaries.len());
        }
        let _ = write!(
            s,
            ",\"horizon_pieces\":{},\"grid_pieces\":{}}}",
            self.horizon.len(),
            self.grid.len()
        );
        s
    }
}
