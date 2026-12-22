//! The host API. State goes in through setters (JSON for the structured parts), events come out through one callback
//! that receives a JSON string. Nothing here knows astronomy: it owns a core `Scene`/`View`/`Gestures` and a GL renderer.
use skyview_core::gesture::{GEvent, Gestures};
use skyview_core::packfmt::PackReader;
use skyview_core::*;
use skyview_render::gl::GlRenderer;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen]
pub struct SkyView {
    scene: Scene,
    view: View,
    theme: Theme,
    gl: GlRenderer,
    gestures: Gestures,
    last: DrawList,
    on_event: Option<js_sys::Function>,
    widths: RefCell<HashMap<(String, u32), f64>>,
    dirty: bool,
    view_changed: bool,
    reader: PackReader,
    /// the pack index the host trusts (ADR 0017): when set, `pack_manifest` accepts only a manifest it lists
    pack_index: Option<(skyview_core::packfmt::PackIndex, Option<String>, bool)>,
    /// pick-a-point mode: a tap reports the point (`sky-pick`) instead of selecting
    pick_mode: bool,
    /// the Julian date for the of-date coordinates; 0 = the page clock
    jd: f64,
    /// The site (lat, lst in radians) of the last set_site that asked for a frame: a host that sends its clock every second only redraws when the horizon moved.
    site_drawn: Option<(f64, f64)>,
    /// tiles that are fading in: the page time (ms) each became ready at (-1: not stamped yet)
    tile_born: HashMap<TileKey, f64>,
}

/// The id of the pack's own overlay survey (the DSS detail); 0 is its base, 1 is left to the host (the CDS).
const PACK_OVERLAY_SURVEY: u8 = 2;
/// Most texture memory the all-sky tiles may hold (bytes); a phone has little.
const TILE_MEMORY_CAP: usize = 160 << 20;

/// A number the host sends that is not finite is an error; the state stays as it was.
fn finite(what: &str, v: &[f64]) -> Result<(), JsValue> {
    limits::check_finite(what, v).map_err(|e| JsValue::from_str(&e))
}
/// The byte cap of the small JSON inputs, checked before anything is parsed.
/// The `imagery_fade` of a layers object: `{from_deg, to_deg}` with both finite, 0 < to < from <= 360 (anything else, including null: no fade).
fn imagery_fade_of(json: &str) -> Option<(f64, f64)> {
    let v = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let o = v.get("imagery_fade")?;
    let (from, to) = (o.get("from_deg")?.as_f64()?, o.get("to_deg")?.as_f64()?);
    (from.is_finite() && to.is_finite() && to > 0.0 && from > to && from <= 360.0)
        .then_some((from, to))
}
/// The `star_offset` of a layers object: a finite number, clamped to the range the core allows (null, absent or anything else: none).
fn star_offset_of(json: &str) -> Option<f64> {
    let o = serde_json::from_str::<serde_json::Value>(json)
        .ok()?
        .get("star_offset")?
        .as_f64()?;
    o.is_finite().then(|| {
        o.clamp(
            -skyview_core::STAR_OFFSET_RANGE,
            skyview_core::STAR_OFFSET_RANGE,
        )
    })
}
fn small_json(what: &str, json: &str) -> Result<(), JsValue> {
    limits::check_len(what, json, limits::MAX_SMALL_JSON).map_err(|e| JsValue::from_str(&e))
}

fn emit(f: &Option<js_sys::Function>, json: String) {
    if let Some(f) = f {
        let _ = f.call1(&JsValue::NULL, &JsValue::from_str(&json));
    }
}

#[wasm_bindgen]
impl SkyView {
    #[wasm_bindgen(constructor)]
    pub fn new(
        gl_canvas: HtmlCanvasElement,
        overlay: HtmlCanvasElement,
    ) -> Result<SkyView, JsValue> {
        let scene = Scene::synthetic();
        let mut view = View::new(390.0, 700.0);
        // the ground is always level (ADR 0020): the view is a horizon view from the start, at the scene's site
        view.set_frame(skyview_core::Frame::Horizon {
            lat: scene.lat,
            lst: scene.lst,
        });
        Ok(SkyView {
            scene,
            view,
            theme: Theme::default(),
            gl: GlRenderer::new(gl_canvas, overlay)?,
            gestures: Gestures::default(),
            last: DrawList::default(),
            on_event: None,
            widths: RefCell::new(HashMap::new()),
            dirty: true,
            view_changed: false,
            reader: PackReader::new(),
            pack_index: None,
            pick_mode: false,
            jd: 0.0,
            site_drawn: None,
            tile_born: HashMap::new(),
        })
    }

    // ---- state in ----
    pub fn resize(&mut self, w: f64, h: f64, dpr: f64) -> Result<(), JsValue> {
        finite("resize", &[w, h, dpr])?;
        self.view.resize(w, h);
        self.gl.resize(w, h, dpr);
        self.dirty = true;
        Ok(())
    }
    /// A built-in name ("default", "night", "high-contrast", "light") or a JSON object (optionally {"extends": "night", ...}). Takes effect on the next frame, no re-creation.
    pub fn set_theme(&mut self, name_or_json: &str) -> Result<(), JsValue> {
        small_json("theme", name_or_json)?;
        self.theme = if name_or_json.trim_start().starts_with('{') {
            Theme::from_json(name_or_json).map_err(|e| JsValue::from_str(&e))?
        } else {
            Theme::builtin(name_or_json).ok_or_else(|| JsValue::from_str("unknown theme"))?
        };
        self.gl.set_font_family(&self.theme.font_family);
        self.widths.borrow_mut().clear();
        self.dirty = true;
        Ok(())
    }
    pub fn set_view(&mut self, ra_deg: f64, dec_deg: f64, fov_deg: f64) -> Result<(), JsValue> {
        finite("set_view", &[ra_deg, dec_deg, fov_deg])?;
        self.view.set_centre_eq(
            ra_deg.to_radians().rem_euclid(std::f64::consts::TAU),
            dec_deg.to_radians().clamp(-1.55, 1.55),
        );
        self.view.set_fov_deg(fov_deg.clamp(0.2, 170.0));
        self.dirty = true;
        Ok(())
    }
    /// Layers (docs/layers.md): `{"id": bool, ...}` on top of the DEFAULTS (an absent id is its default); unknown ids are ignored.
    /// `mag_limit` is a level in it: a number, or null / absent for automatic; `star_offset` shifts the automatic limit (absent: 0).
    pub fn set_layers(&mut self, json: &str) -> Result<(), JsValue> {
        small_json("layers", json)?;
        self.view.layers = Layers::from_json(json).map_err(|e| JsValue::from_str(&e))?;
        self.view.mag_limit = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| v.get("mag_limit").and_then(|m| m.as_f64()));
        self.view.star_offset = star_offset_of(json).unwrap_or(0.0);
        self.view.imagery_fade = imagery_fade_of(json);
        self.refresh_moving();
        Ok(())
    }
    /// A partial update on top of the current state (what the `layers` property does).
    pub fn merge_layers(&mut self, json: &str) -> Result<(), JsValue> {
        small_json("layers", json)?;
        self.view
            .layers
            .merge_json(json)
            .map_err(|e| JsValue::from_str(&e))?;
        if let Some(m) = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| v.get("mag_limit").cloned())
        {
            self.view.mag_limit = m.as_f64();
        }
        if let Some(o) = star_offset_of(json) {
            self.view.star_offset = o;
        }
        if serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .is_some_and(|v| v.get("imagery_fade").is_some())
        {
            self.view.imagery_fade = imagery_fade_of(json);
        }
        self.refresh_moving();
        Ok(())
    }
    /// The whole layer state as JSON: every layer id with its boolean, `mag_limit` (a number or null for automatic) and `star_offset`
    /// (the star density as a shift of the automatic limit in magnitudes, 0 standard).
    pub fn layers_json(&self) -> String {
        let l = self.view.layers.to_json();
        let m = self
            .view
            .mag_limit
            .map_or("null".to_string(), |m| m.to_string());
        let fade = self
            .view
            .imagery_fade
            .map_or("null".to_string(), |(from, to)| {
                format!("{{\"from_deg\":{from},\"to_deg\":{to}}}")
            });
        format!(
            "{},\"mag_limit\":{m},\"star_offset\":{},\"imagery_fade\":{fade}}}",
            &l[..l.len() - 1],
            self.view.star_offset
        )
    }
    /// The layer catalogue: JSON `[{id, default, group, later, deprecated, doc}]` in display order.
    pub fn layer_defs_json(&self) -> String {
        let v: Vec<serde_json::Value> = LAYER_DEFS.iter().map(|d| serde_json::json!({"id": d.id, "default": d.default, "group": d.group, "later": d.later, "deprecated": d.deprecated, "doc": d.doc})).collect();
        serde_json::Value::Array(v).to_string()
    }
    /// The four cardinal letters for the horizon and the compass: JSON `["N","E","S","W"]` (the host's language).
    pub fn set_cardinals(&mut self, json: &str) -> Result<(), JsValue> {
        small_json("cardinals", json)?;
        let v: Vec<String> =
            serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        if v.len() != 4 || v.iter().any(|c| c.chars().count() > 8) {
            return Err(JsValue::from_str("four letters: north, east, south, west"));
        }
        self.view.cardinals = [v[0].clone(), v[1].clone(), v[2].clone(), v[3].clone()];
        self.dirty = true;
        Ok(())
    }
    pub fn set_bodies(&mut self, json: &str) -> Result<(), JsValue> {
        small_json("bodies", json)?;
        let bodies: Vec<Body> =
            serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        if bodies.len() > limits::MAX_BODIES {
            return Err(JsValue::from_str("bodies: at most 100"));
        }
        self.scene.bodies = bodies;
        self.dirty = true;
        Ok(())
    }
    /// The host's satellites: OMM JSON (docs/api.md), checked before anything is kept. Returns `{"accepted":n,"skipped_deep_space":n}`.
    pub fn set_satellites(&mut self, json: &str) -> Result<String, JsValue> {
        let (v, report) =
            skyview_core::satellites::parse_satellites(json).map_err(|e| JsValue::from_str(&e))?;
        self.scene.set_satellites(v);
        self.refresh_moving();
        Ok(format!(
            "{{\"accepted\":{},\"skipped_deep_space\":{}}}",
            report.accepted, report.skipped_deep_space
        ))
    }
    /// The host's comets: elements JSON (docs/api.md). Returns `{"accepted":n,"skipped_hyperbolic":n}`.
    pub fn set_comets(&mut self, json: &str) -> Result<String, JsValue> {
        let (v, report) =
            skyview_core::comets::parse_comets(json).map_err(|e| JsValue::from_str(&e))?;
        self.scene.set_comets(v);
        self.refresh_moving();
        Ok(format!(
            "{{\"accepted\":{},\"skipped_hyperbolic\":{}}}",
            report.accepted, report.skipped_hyperbolic
        ))
    }
    /// The clock the satellites and comets follow: milliseconds since 1970 and the observer. NaN time: none (nothing is placed); NaN
    /// latitude or longitude: no place (no satellite is placed). Infinity is an error.
    pub fn set_moving_clock(&mut self, ms: f64, lat_deg: f64, lon_deg: f64) -> Result<(), JsValue> {
        if ms.is_infinite() || lat_deg.is_infinite() || lon_deg.is_infinite() {
            return Err(JsValue::from_str(
                "set_moving_clock: numbers must be finite",
            ));
        }
        let time_ms = ms.is_finite().then_some(ms);
        let place = (lat_deg.is_finite() && lon_deg.is_finite() && lat_deg.abs() <= 90.0)
            .then_some(skyview_core::ephemeris::Place { lat_deg, lon_deg });
        // the same clock again (a host that sends it every second while the time is paused, or the place alone) changes nothing
        let same = self.scene.moving.time_ms == time_ms
            && self.scene.moving.place.map(|p| (p.lat_deg, p.lon_deg))
                == place.map(|p| (p.lat_deg, p.lon_deg));
        self.scene.moving.time_ms = time_ms;
        self.scene.moving.place = place;
        if same {
            return Ok(());
        }
        let l = &self.view.layers;
        let drawn = l.satellites || l.comets || l.planet_moons;
        self.scene.update_moving(l.satellites, l.comets);
        self.scene.update_moons(l.planet_moons);
        // a new time or place moves only what is drawn from it: a map with none of those layers on has nothing to draw again
        if drawn {
            self.dirty = true;
        }
        Ok(())
    }
    /// The names the host shows for the planets' moons: a JSON object `{"io": "Io", "titan": "Titan"...}` by key (the keys are
    /// `phobos deimos io europa ganymede callisto mimas enceladus tethys dione rhea titan iapetus miranda ariel umbriel titania oberon
    /// triton`). A moon without an entry is shown by its English name; unknown keys are ignored; at most 40 characters each.
    pub fn set_moon_names(&mut self, json: &str) -> Result<(), JsValue> {
        small_json("moon names", json)?;
        let v: std::collections::HashMap<String, String> =
            serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.scene.moving.moon_names = v
            .into_iter()
            .filter(|(k, _)| skyview_core::moons::MOONS.iter().any(|m| m.key == k))
            .map(|(k, n)| (k, skyview_core::moving::clean_moon_name(&n)))
            .collect();
        self.dirty = true;
        Ok(())
    }
    /// Draw the satellites below the horizon too (default: only those above it).
    pub fn set_satellite_show_all(&mut self, on: bool) {
        self.scene.moving.show_all_sats = on;
        self.dirty = true;
    }
    fn refresh_moving(&mut self) {
        let l = &self.view.layers;
        self.scene.update_moving(l.satellites, l.comets);
        self.scene.update_moons(l.planet_moons);
        self.dirty = true;
    }
    pub fn set_fov_rect(
        &mut self,
        w_deg: f64,
        h_deg: f64,
        rotation_deg: f64,
    ) -> Result<(), JsValue> {
        finite("set_fov_rect", &[w_deg, h_deg, rotation_deg])?;
        self.view.fov_w_deg = w_deg;
        self.view.fov_h_deg = h_deg;
        self.view.fov_rot_deg = rotation_deg;
        self.dirty = true;
        Ok(())
    }
    pub fn set_mount(&mut self, ra_deg: f64, dec_deg: f64) -> Result<(), JsValue> {
        finite("set_mount", &[ra_deg, dec_deg])?;
        self.view.mount = Some((ra_deg.to_radians(), dec_deg.to_radians()));
        self.dirty = true;
        Ok(())
    }
    /// Place the camera's frame (the field rectangle) at a sky position, apart from the mount; `clear_frame` makes it follow the mount again.
    pub fn set_frame(&mut self, ra_deg: f64, dec_deg: f64) -> Result<(), JsValue> {
        finite("set_frame", &[ra_deg, dec_deg])?;
        self.view.frame_at = Some((ra_deg.to_radians(), dec_deg.to_radians()));
        self.dirty = true;
        Ok(())
    }
    pub fn clear_frame(&mut self) {
        self.view.frame_at = None;
        self.dirty = true;
    }
    pub fn clear_mount(&mut self) {
        self.view.mount = None;
        self.dirty = true;
    }
    /// a negative id clears the selection (f64, not i64: a wasm i64 is a BigInt in JS and would throw on a plain number)
    pub fn set_selected(&mut self, id: f64) {
        self.view.selected = if id.is_nan() || id < 0.0 {
            None
        } else {
            Some(id as u32)
        };
        self.dirty = true;
    }
    /// The landscape controls as JSON, merged (see docs/layers.md): `north_offset_deg`, `level_deg`, `tilt_deg`, `tilt_az_deg`,
    /// `opacity`, `brightness` and `pano` (`null` or `{w, h, vspan_deg}`). An invalid value is an error and changes nothing.
    pub fn set_landscape(&mut self, json: &str) -> Result<(), JsValue> {
        small_json("landscape", json)?;
        self.view
            .landscape
            .merge_json(json)
            .map_err(|e| JsValue::from_str(&e))?;
        self.dirty = true;
        Ok(())
    }
    pub fn landscape_json(&self) -> String {
        self.view.landscape.to_json()
    }
    /// The pictures of the Moon and the planets, in the theme's colours; `None` draws plain discs.
    pub fn set_body_atlas(&mut self, atlas: Option<HtmlCanvasElement>) {
        self.gl.set_body_atlas(atlas);
        self.dirty = true;
    }
    /// The host decoded the panorama and uploaded it as a texture; `None` removes it.
    pub fn set_landscape_texture(&mut self, tex: Option<web_sys::WebGlTexture>) {
        self.gl.set_pano_texture(tex);
        self.dirty = true;
    }
    pub fn landscape_texture_ready(&self) -> bool {
        self.gl.has_pano_texture()
    }
    /// NaN means automatic; an infinite number is an error and changes nothing.
    pub fn set_mag_limit(&mut self, m: f64) -> Result<(), JsValue> {
        if m.is_infinite() {
            return finite("set_mag_limit", &[m]);
        }
        self.view.mag_limit = if m.is_nan() { None } else { Some(m) };
        self.dirty = true;
        Ok(())
    }
    /// An SVP1 binary pack (see core/pack.rs); replaces the synthetic stars.
    pub fn load_pack(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        let p = BinPack::parse(bytes).map_err(|e| JsValue::from_str(&e))?;
        let (bodies, moving) = (
            std::mem::take(&mut self.scene.bodies),
            std::mem::take(&mut self.scene.moving),
        );
        self.scene = Scene::from_pack(&p);
        self.scene.bodies = bodies;
        self.scene.moving = moving;
        self.dirty = true;
        Ok(())
    }
    /// The pack index the host trusts (ADR 0017, docs/pack-index.md): once set, `pack_manifest` accepts only a manifest whose sha256
    /// the index lists, refuses a version older than `installed` (`""` = none installed) unless `allow_older`, and a manifest larger
    /// than its entry. A bad index is an error and the previous state stays. `""` as the JSON removes the check.
    pub fn set_pack_index(
        &mut self,
        json: &str,
        installed: &str,
        allow_older: bool,
    ) -> Result<(), JsValue> {
        if json.is_empty() {
            self.pack_index = None;
            return Ok(());
        }
        limits::check_len(
            "pack index",
            json,
            skyview_core::packfmt::index::MAX_INDEX_BYTES,
        )
        .map_err(|e| JsValue::from_str(&e))?;
        let ix = skyview_core::packfmt::PackIndex::parse(json.as_bytes())
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        if !installed.is_empty() {
            skyview_core::packfmt::PackVersion::parse(installed)
                .map_err(|e| JsValue::from_str(&e.to_string()))?;
        }
        let inst = (!installed.is_empty()).then(|| installed.to_string());
        self.pack_index = Some((ix, inst, allow_older));
        Ok(())
    }
    /// The pack interface the host feeds (the data-source interface lives in JS: it fetches and calls these).
    /// Returns the files to fetch as JSON `[{"path","role","bytes","optional"}]`, base files first.
    pub fn pack_manifest(&mut self, bytes: &[u8]) -> Result<String, JsValue> {
        let req = match &self.pack_index {
            Some((ix, installed, older)) => {
                self.reader
                    .feed_manifest_checked(bytes, ix, installed.as_deref(), *older)
            }
            None => self.reader.feed_manifest(bytes),
        }
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let v: Vec<serde_json::Value> = req.iter().map(|r| serde_json::json!({"path": r.path, "role": r.role, "bytes": r.bytes, "optional": r.optional})).collect();
        Ok(serde_json::Value::Array(v).to_string())
    }
    /// An add-on pack's manifest (the deep star pack), fed after the base pack. Same answer as `pack_manifest`, for the add-on's files only;
    /// nothing loaded is dropped. Feed its files with `pack_file`, then call `pack_finish` again to rebuild the scene.
    pub fn pack_manifest_add(&mut self, bytes: &[u8]) -> Result<String, JsValue> {
        let req = self
            .reader
            .feed_manifest_add(bytes)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let v: Vec<serde_json::Value> = req.iter().map(|r| serde_json::json!({"path": r.path, "role": r.role, "bytes": r.bytes, "optional": r.optional})).collect();
        Ok(serde_json::Value::Array(v).to_string())
    }
    /// One file's bytes (size and sha256 are checked against the manifest first).
    pub fn pack_file(&mut self, path: &str, bytes: &[u8]) -> Result<(), JsValue> {
        self.reader
            .feed_file(path, bytes)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }
    /// Build the scene from what has been fed. Returns a JSON summary: the notice, whether any data is synthetic, counts, sources.
    pub fn pack_finish(&mut self) -> Result<String, JsValue> {
        let (surveys, ready, absent) = (
            std::mem::take(&mut self.scene.surveys),
            std::mem::take(&mut self.scene.tiles_ready),
            std::mem::take(&mut self.scene.tiles_absent),
        );
        let moving = std::mem::take(&mut self.scene.moving);
        let looks = std::mem::take(&mut self.scene.looks);
        let (bodies, lat, lst) = (
            std::mem::take(&mut self.scene.bodies),
            self.scene.lat,
            self.scene.lst,
        );
        self.scene = Scene::from_sky(self.reader.sky());
        self.scene.surveys = surveys;
        self.scene.tiles_ready = ready;
        self.scene.tiles_absent = absent;
        self.scene.looks = looks;
        self.scene.bodies = bodies;
        self.scene.moving = moving;
        self.scene.lat = lat;
        self.scene.lst = lst;
        self.dirty = true;
        let m = self.reader.manifest().cloned().unwrap_or_default();
        let sky = self.reader.sky();
        Ok(serde_json::json!({
            "notice": m.notice, "pack_version": m.pack_version, "generated": m.generated,
            "synthetic": m.files.iter().any(|f| f.synthetic),
            "stars": sky.stars.len(), "objects": sky.objects.len(), "tile_files": sky.tiles.len(), "constellations": sky.constellations.len(),
            "sources": m.sources.iter().map(|x| serde_json::json!({"id": x.id, "name": x.name, "spdx": x.spdx, "attribution": x.attribution, "url": x.url, "non_commercial": x.non_commercial})).collect::<Vec<_>>(),
            "files": m.files.iter().map(|f| serde_json::json!({"path": f.path, "role": f.role, "bytes": f.bytes, "spdx": f.spdx, "synthetic": f.synthetic})).collect::<Vec<_>>()
        }).to_string())
    }
    /// The centre and size of the view: JSON `{ra_deg, dec_deg, fov_deg, mode, az_deg, alt_deg, roll_deg}`. `mode` is "horizon" or
    /// "sky"; `roll_deg` is how far the zenith is turned from straight up at the centre (always 0 in a horizon view).
    pub fn view_json(&self) -> String {
        let (ra, dec) = self.view.centre_eq();
        let (alt, az) = self.view.centre_altaz(self.scene.lat, self.scene.lst);
        format!(
            "{{\"ra_deg\":{:.5},\"dec_deg\":{:.5},\"fov_deg\":{:.5},\"mode\":\"{}\",\"az_deg\":{:.5},\"alt_deg\":{:.5},\"roll_deg\":{:.6}}}",
            ra.to_degrees().rem_euclid(360.0),
            dec.to_degrees(),
            self.view.fov_deg(),
            self.view_mode(),
            az.to_degrees(),
            alt.to_degrees(),
            self.view.roll_deg(self.scene.lat, self.scene.lst)
        )
    }
    /// Always "horizon": the ground is kept level (zenith up, horizon horizontal) whatever the host asks (ADR 0020).
    pub fn view_mode(&self) -> String {
        "horizon".into()
    }
    /// Deprecated and ignored (ADR 0020): "horizon" and "sky" are both accepted, the view stays a level one; anything else is an error.
    pub fn set_view_mode(&mut self, mode: &str) -> Result<(), JsValue> {
        match mode {
            "horizon" | "sky" => Ok(()),
            _ => Err(JsValue::from_str("mode is horizon or sky")),
        }
    }
    /// Look at an altitude and azimuth of the site, degrees (the altitude is held between -10 and just under 90 in a horizon view).
    pub fn set_view_altaz(
        &mut self,
        alt_deg: f64,
        az_deg: f64,
        fov_deg: f64,
    ) -> Result<(), JsValue> {
        finite("set_view_altaz", &[alt_deg, az_deg, fov_deg])?;
        self.view.set_centre_altaz(
            alt_deg.to_radians(),
            az_deg.to_radians(),
            self.scene.lat,
            self.scene.lst,
        );
        self.view.set_fov_deg(fov_deg.clamp(0.2, 170.0));
        self.dirty = true;
        self.view_changed = true;
        Ok(())
    }
    /// Site for the horizon: latitude and local sidereal time, degrees.
    pub fn set_site(&mut self, lat_deg: f64, lst_deg: f64) -> Result<(), JsValue> {
        finite("set_site", &[lat_deg, lst_deg])?;
        self.scene.site_set = true;
        self.scene.lat = lat_deg.clamp(-90.0, 90.0).to_radians();
        self.scene.lst = lst_deg.to_radians().rem_euclid(std::f64::consts::TAU);
        self.view.set_site(self.scene.lat, self.scene.lst);
        // sidereal time moves 0.004 degree a second: below 0.01 degree (a fraction of a pixel) nothing is drawn again
        const EPS: f64 = 0.01 * std::f64::consts::PI / 180.0;
        let (lat, lst) = (self.scene.lat, self.scene.lst);
        let moved = match self.site_drawn {
            None => true,
            Some((la, ls)) => {
                let d = (lst - ls).abs();
                (lat - la).abs() > EPS || d.min(std::f64::consts::TAU - d) > EPS
            }
        };
        if moved {
            self.site_drawn = Some((lat, lst));
            self.dirty = true;
        }
        Ok(())
    }
    /// Search by name or identifier: JSON `[{id, kind, matched, label, ra_deg, dec_deg}]`.
    pub fn search(&self, query: &str, limit: u32) -> String {
        let v: Vec<serde_json::Value> = self.scene.search(query, limit as usize).into_iter().map(|h| serde_json::json!({"id": h.id, "kind": h.kind, "matched": h.matched, "label": h.label, "ra_deg": h.ra_deg, "dec_deg": h.dec_deg})).collect();
        serde_json::Value::Array(v).to_string()
    }
    /// The host's own objects: JSON `[{id: "user:<id>", name, ra_deg, dec_deg, kind?, size_arcmin?, mag?, note?}]` (J2000). An error
    /// leaves the previous ones in place. Replaces them all; an empty array removes them.
    pub fn set_user_objects(&mut self, json: &str) -> Result<(), JsValue> {
        let v = userobjects::parse_user_objects(json).map_err(|e| JsValue::from_str(&e))?;
        self.scene.set_user_objects(v);
        self.dirty = true;
        Ok(())
    }
    /// The observation list: JSON `{ids: ["user:..", "dso:M 31", "star:32349", "body:Moon"], path: bool, next: index|null}`.
    pub fn set_list(&mut self, json: &str) -> Result<(), JsValue> {
        self.view.list = ListState::parse(json).map_err(|e| JsValue::from_str(&e))?;
        self.dirty = true;
        Ok(())
    }
    /// The target markers: JSON `[{id, ra_deg, dec_deg | object, label?, state?, selected?}]`; replaces them all, `[]` removes them. An
    /// error leaves the previous ones. A tap on one fires `marker` (not `tap`).
    pub fn set_markers(&mut self, json: &str) -> Result<(), JsValue> {
        self.view.markers =
            skyview_core::markers::parse(json).map_err(|e| JsValue::from_str(&e))?;
        self.dirty = true;
        Ok(())
    }
    /// Pick-a-point mode: while on, a tap on the sky fires `pick` (J2000 and of the date) and shows a preview crosshair.
    pub fn set_pick_mode(&mut self, on: bool) {
        self.pick_mode = on;
        if !on {
            self.view.pick = None;
        }
        self.dirty = true;
    }
    /// The epoch for the of-date coordinates, as a Julian date; 0 (the default) uses the page clock.
    pub fn set_epoch_jd(&mut self, jd: f64) -> Result<(), JsValue> {
        finite("set_epoch_jd", &[jd])?;
        self.jd = jd;
        Ok(())
    }
    /// Make a host id selected (`user:..`, `dso:..`, `star:..`, `body:..`); false when it is unknown now.
    pub fn select_host_id(&mut self, hid: &str) -> bool {
        match self.scene.resolve_host_id(hid) {
            Some(id) => {
                self.view.selected = Some(id);
                self.dirty = true;
                true
            }
            None => false,
        }
    }
    /// J2000 `[ra_deg, dec_deg]` of a host id, or "null" (a view can be pointed at a list entry with it).
    pub fn host_position(&self, hid: &str) -> String {
        self.scene
            .position_of_host_id(hid)
            .map_or("null".into(), |(a, d)| {
                format!("[{:.5},{:.5}]", a.to_degrees(), d.to_degrees())
            })
    }
    /// J2000 to the date and back: JSON `[ra_deg, dec_deg]`.
    pub fn precess(&self, ra_deg: f64, dec_deg: f64, to_date: bool) -> String {
        let (a, d) = userobjects::precess(
            ra_deg.to_radians(),
            dec_deg.to_radians(),
            self.epoch_jd(),
            to_date,
        );
        format!("[{:.5},{:.5}]", a.to_degrees(), d.to_degrees())
    }
    fn epoch_jd(&self) -> f64 {
        if self.jd != 0.0 {
            self.jd
        } else {
            js_sys::Date::now() / 86_400_000.0 + 2_440_587.5
        }
    }
    // ---- the all-sky tiles (ADR 0016): the host loads them, the core says which ----
    /// The surveys: JSON `[{id, order_min, order_max, tile_w, overlay?}]` (`overlay`: light to add, not a picture to replace the sky with). Replaces them; tiles of a survey that goes away are forgotten.
    pub fn set_surveys(&mut self, json: &str) -> Result<(), JsValue> {
        small_json("surveys", json)?;
        let v: serde_json::Value =
            serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let a = v
            .as_array()
            .ok_or_else(|| JsValue::from_str("surveys: an array is expected"))?;
        if a.len() > limits::MAX_SURVEYS {
            return Err(JsValue::from_str("surveys: at most 16"));
        }
        let mut out = Vec::new();
        for o in a {
            let g = |k: &str| o.get(k).and_then(|x| x.as_u64());
            let (Some(id), Some(lo), Some(hi), Some(w)) =
                (g("id"), g("order_min"), g("order_max"), g("tile_w"))
            else {
                return Err(JsValue::from_str(
                    "surveys: id, order_min, order_max and tile_w are numbers",
                ));
            };
            if id > 255 || lo > hi || hi > healpix::MAX_ORDER as u64 || w == 0 || w > 4096 {
                return Err(JsValue::from_str("surveys: out of range"));
            }
            out.push(Survey {
                id: id as u8,
                order_min: lo as u8,
                order_max: hi as u8,
                tile_w: w as u32,
                overlay: o.get("overlay").and_then(|x| x.as_bool()).unwrap_or(false),
            });
        }
        self.scene
            .tiles_ready
            .retain(|k, _| out.iter().any(|s| s.id == k.0));
        self.scene.surveys = out;
        self.dirty = true;
        Ok(())
    }
    /// The surveys the pack's tile files make, JSON `[{id, order_min, order_max, tile_w, overlay}]`: id 0 is the whole-sky base (the
    /// files that replace), id 2 the DSS detail (the files that are light to add), `[]` while no tile file is loaded.
    pub fn pack_surveys(&self) -> String {
        let t = &self.reader.sky().tiles;
        let mut out = Vec::new();
        for (id, over) in [(0u8, false), (PACK_OVERLAY_SURVEY, true)] {
            let fs: Vec<_> = t.iter().filter(|f| f.overlay == over).collect();
            if fs.is_empty() {
                continue;
            }
            let lo = fs.iter().map(|f| f.order_min).min().unwrap_or(0);
            let hi = fs.iter().map(|f| f.order_max).max().unwrap_or(0);
            out.push(format!(
                "{{\"id\":{id},\"order_min\":{lo},\"order_max\":{hi},\"tile_w\":{},\"overlay\":{over}}}",
                fs[0].tile_w
            ));
        }
        format!("[{}]", out.join(","))
    }
    /// The encoded picture (WebP) of a tile of the pack's own surveys (`survey` 0 or 2), or an empty array when the pack has not got it.
    pub fn pack_tile(&self, survey: u8, order: u8, npix: u32) -> Vec<u8> {
        self.reader
            .sky()
            .tiles
            .iter()
            .filter(|f| f.overlay == (survey == PACK_OVERLAY_SURVEY))
            .find_map(|f| f.tile(order, npix))
            .map(|b| b.to_vec())
            .unwrap_or_default()
    }
    /// The host found that a tile does not exist (a sparse survey): nothing finer is asked for or drawn under it.
    pub fn set_tile_absent(&mut self, survey: u8, order: u8, npix: u32) {
        self.scene.tiles_absent.insert((survey, order, npix));
    }
    /// The tiles to load now, most useful first (coarse first, nearest the middle first): JSON `[[survey, order, npix], ...]`.
    /// The host filters out what it is already loading and what failed lately.
    pub fn tiles_wanted(&self, cap: u32) -> String {
        let v = hips::missing(&self.scene, &self.view, cap as usize);
        let parts: Vec<String> = v
            .iter()
            .map(|k| format!("[{},{},{}]", k.0, k.1, k.2))
            .collect();
        format!("[{}]", parts.join(","))
    }
    /// How a survey is shown (`SurveyLook`): `[opacity, gamma, gain]` at `from_deg` wide and wider, then at `to_deg` and narrower.
    #[allow(clippy::too_many_arguments)]
    pub fn set_survey_look(
        &mut self,
        survey: u8,
        far_opacity: f64,
        far_gamma: f64,
        far_gain: f64,
        near_opacity: f64,
        near_gamma: f64,
        near_gain: f64,
        from_deg: f64,
        to_deg: f64,
    ) -> Result<(), JsValue> {
        finite(
            "set_survey_look",
            &[
                far_opacity,
                far_gamma,
                far_gain,
                near_opacity,
                near_gamma,
                near_gain,
                from_deg,
                to_deg,
            ],
        )?;
        let tone = |o: f64, g: f64, k: f64| skyview_core::Tone {
            opacity: o.clamp(0.0, 1.0),
            gamma: g.clamp(0.2, 5.0),
            gain: k.clamp(0.0, 4.0),
        };
        self.scene.looks.insert(
            survey,
            skyview_core::SurveyLook {
                far: tone(far_opacity, far_gamma, far_gain),
                near: tone(near_opacity, near_gamma, near_gain),
                from_deg,
                to_deg,
            },
        );
        self.dirty = true;
        Ok(())
    }

    /// The host decoded a tile and uploaded it as a texture (RGBA, top row first, mipmapped), `w x h` pixels. It fades in.
    pub fn set_tile_texture(
        &mut self,
        survey: u8,
        order: u8,
        npix: u32,
        tex: web_sys::WebGlTexture,
        w: u32,
        h: u32,
    ) {
        let key = (survey, order, npix);
        self.gl.set_tile(key, tex, w, h);
        self.scene.tiles_ready.insert(key, 0.0);
        self.tile_born.insert(key, -1.0);
        self.dirty = true;
    }
    /// Counts for tests and for the host's own display: `{ready, fading, memory_bytes, drawn, finest_drawn}` (`finest_drawn`: the finest order of any tile drawn now).
    pub fn tile_stats(&self) -> String {
        format!(
            "{{\"ready\":{},\"fading\":{},\"memory_bytes\":{},\"drawn\":{},\"finest_drawn\":{}}}",
            self.scene.tiles_ready.len(),
            self.tile_born.len(),
            self.gl.tile_memory(),
            self.last.tiles.len(),
            self.last.tiles.iter().map(|t| t.key.1).max().unwrap_or(0)
        )
    }
    /// Info of one object (star, object or constellation id), JSON, or "null".
    pub fn info(&self, id: f64) -> String {
        self.scene
            .info(id as u32)
            .map_or("null".into(), |v| v.to_string())
    }
    /// The sky point under a screen position, JSON `[ra_deg, dec_deg]`.
    pub fn unproject(&self, x: f64, y: f64) -> String {
        let (ra, dec) = self.view.unproject(x, y);
        format!("[{:.5},{:.5}]", ra.to_degrees(), dec.to_degrees())
    }
    pub fn set_on_event(&mut self, f: js_sys::Function) {
        self.on_event = Some(f);
    }

    // ---- pointer input (the host forwards DOM pointer events; the gesture logic is in the pure core) ----
    pub fn pointer_down(&mut self, id: i32, x: f64, y: f64, t: f64) {
        if ![x, y, t].iter().all(|v| v.is_finite()) {
            return;
        }
        self.gestures.pointer_down(&self.view, id, x, y, t);
    }
    pub fn pointer_move(&mut self, id: i32, x: f64, y: f64) {
        if ![x, y].iter().all(|v| v.is_finite()) {
            return;
        }
        let ev = self.gestures.pointer_move(&mut self.view, id, x, y);
        self.handle(ev);
    }
    pub fn pointer_up(&mut self, id: i32, t: f64) {
        let ev = self.gestures.pointer_up(&self.view, id, t);
        self.handle(ev);
    }
    pub fn pointer_cancel(&mut self) {
        self.gestures.cancel();
    }
    pub fn wheel(&mut self, dy: f64, x: f64, y: f64) {
        if ![dy, x, y].iter().all(|v| v.is_finite()) {
            return;
        }
        let ev = self.gestures.wheel(&mut self.view, dy, x, y);
        self.handle(ev);
    }
    /// Call from the frame loop with the page clock: fires the long press.
    pub fn tick(&mut self, t: f64) {
        let ev = self.gestures.tick(t);
        self.handle(ev);
        // a tile fades in over its parent in a quarter of a second
        if !self.tile_born.is_empty() {
            let mut done = Vec::new();
            for (k, b) in self.tile_born.iter_mut() {
                if *b < 0.0 {
                    *b = t;
                }
                let a = ((t - *b) / 250.0).clamp(0.0, 1.0);
                self.scene.tiles_ready.insert(*k, a as f32);
                if a >= 1.0 {
                    done.push(*k);
                }
            }
            for k in done {
                self.tile_born.remove(&k);
            }
            self.dirty = true;
        }
    }

    fn handle(&mut self, events: Vec<GEvent>) {
        for e in events {
            match e {
                GEvent::ViewChanged => {
                    self.dirty = true;
                    self.view_changed = true;
                }
                GEvent::Tap { x, y } if self.pick_mode => {
                    let (ra, dec) = self.view.unproject(x, y);
                    self.view.pick = Some((ra, dec));
                    self.dirty = true;
                    let (dra, ddec) = userobjects::precess(ra, dec, self.epoch_jd(), true);
                    emit(&self.on_event, format!("{{\"type\":\"pick\",\"ra_deg\":{:.5},\"dec_deg\":{:.5},\"ra_date_deg\":{:.5},\"dec_date_deg\":{:.5},\"x\":{x:.1},\"y\":{y:.1}}}", ra.to_degrees(), dec.to_degrees(), dra.to_degrees(), ddec.to_degrees()));
                }
                GEvent::Tap { x, y } => match skyview_core::hit_marker(&self.last, x, y) {
                    Some(i) => self.emit_marker(i, x, y),
                    None => emit(&self.on_event, self.hit_json("tap", x, y)),
                },
                GEvent::LongPress { x, y } => {
                    emit(&self.on_event, self.hit_json("longpress", x, y))
                }
            }
        }
    }
    /// A tap on the host's marker number `i`: its id (the host's string), its J2000 place and the state it was drawn in.
    fn emit_marker(&self, i: usize, x: f64, y: f64) {
        let Some(m) = self.view.markers.get(i) else {
            return;
        };
        let (ra, dec) = skyview_core::markers::position(&self.scene, m).unwrap_or((0.0, 0.0));
        emit(&self.on_event, format!("{{\"type\":\"marker\",\"id\":{},\"state\":\"{}\",\"selected\":{},\"ra_deg\":{:.5},\"dec_deg\":{:.5},\"x\":{x:.1},\"y\":{y:.1}}}", skyview_core::json_str(&m.id), m.state.name(), m.selected, ra.to_degrees(), dec.to_degrees()));
    }
    fn hit_json(&self, kind: &str, x: f64, y: f64) -> String {
        match hit_test(&self.scene, &self.last, x, y, 24.0) {
            Some(h) => format!("{{\"type\":\"{kind}\",\"host_id\":{},\"id\":{},\"is_body\":{},\"ra_deg\":{:.5},\"dec_deg\":{:.5},\"x\":{x:.1},\"y\":{y:.1},\"dist_px\":{:.2}}}", self.scene.host_id(h.id).map_or("null".to_string(), |s| skyview_core::json_str(&s)), h.id, h.is_body, h.ra.to_degrees(), h.dec.to_degrees(), h.dist_px),
            None => { let (ra, dec) = self.view.unproject(x, y); format!("{{\"type\":\"{kind}\",\"host_id\":null,\"id\":null,\"is_body\":false,\"ra_deg\":{:.5},\"dec_deg\":{:.5},\"x\":{x:.1},\"y\":{y:.1},\"dist_px\":0}}", ra.to_degrees(), dec.to_degrees()) }
        }
    }

    // ---- drawing and state out ----
    pub fn needs_render(&self) -> bool {
        self.dirty
    }
    pub fn render(&mut self) {
        let widths = &self.widths;
        let gl = &self.gl;
        let tw = |s: &str, px: f64| -> f64 {
            // bounded: emptied when it is full (the visible labels fill it again in a frame)
            if widths.borrow().len() >= limits::MAX_WIDTH_CACHE {
                widths.borrow_mut().clear();
            }
            *widths
                .borrow_mut()
                .entry((
                    s.to_string(),
                    px.to_bits() as u32 ^ (px.to_bits() >> 32) as u32,
                ))
                .or_insert_with(|| gl.measure(s, px))
        };
        self.last = build_draw_list(&self.scene, &self.view, &self.theme, &tw);
        self.gl.draw(&self.last);
        // the texture memory cap: tiles not drawn in this frame go, longest unused first, and stop counting as ready
        for k in self.gl.evict_tiles(TILE_MEMORY_CAP) {
            self.scene.tiles_ready.remove(&k);
            self.tile_born.remove(&k);
        }
        self.dirty = false;
        if self.view_changed {
            self.view_changed = false;
            emit(
                &self.on_event,
                format!(
                    "{{\"type\":\"view\",\"ra_deg\":{:.5},\"dec_deg\":{:.5},\"fov_deg\":{:.4},\"mode\":\"{}\",\"az_deg\":{:.5},\"alt_deg\":{:.5}}}",
                    self.view.centre_eq().0.to_degrees(),
                    self.view.centre_eq().1.to_degrees(),
                    self.view.fov_deg(),
                    self.view_mode(),
                    self.view.centre_altaz(self.scene.lat, self.scene.lst).1.to_degrees(),
                    self.view.centre_altaz(self.scene.lat, self.scene.lst).0.to_degrees()
                ),
            );
        }
    }
    pub fn fov_deg(&self) -> f64 {
        self.view.fov_deg()
    }
    pub fn star_count(&self) -> usize {
        self.last.stars.len()
    }
    /// What is drawn, as JSON: the state export for tests and for an accessible list.
    pub fn draw_list_json(&self) -> String {
        self.last.to_json()
    }
    pub fn labels_json(&self) -> String {
        let v: Vec<String> = self
            .last
            .labels
            .iter()
            .map(|l| {
                format!(
                    "{{\"id\":{},\"text\":{},\"x\":{},\"y\":{}}}",
                    l.id,
                    skyview_core::json_str(&l.text),
                    l.x,
                    l.y
                )
            })
            .collect();
        format!("[{}]", v.join(","))
    }
    /// Programmatic tap (what the accessible list uses): same JSON as the tap event.
    pub fn tap_at(&mut self, x: f64, y: f64) {
        if ![x, y].iter().all(|v| v.is_finite()) {
            return;
        }
        emit(&self.on_event, self.hit_json("tap", x, y));
    }
    /// Emit the tap event for a known object id (what the accessible list uses): its own coordinates, not a pixel hit.
    pub fn pick_id(&mut self, id: u32) {
        // the accessible list's button for a marker's label is a tap on the marker
        if let Some(i) = id.checked_sub(skyview_core::markers::MARKER_LABEL_BASE) {
            if (i as usize) < self.view.markers.len() {
                let (x, y) = self
                    .last
                    .targets
                    .iter()
                    .find(|t| t.idx == i)
                    .map_or((0.0, 0.0), |t| (t.x, t.y));
                self.emit_marker(i as usize, x, y);
            }
            return;
        }
        let hit = if id >= skyview_core::SAT_ID_BASE {
            self.scene
                .moving_position(id)
                .map(|(ra, dec)| (false, ra, dec))
        } else if id >= USER_ID_BASE {
            self.scene
                .user_objects
                .get((id - USER_ID_BASE) as usize)
                .map(|o| (false, o.ra_deg, o.dec_deg))
        } else if id >= CON_ID_BASE {
            self.scene
                .con_labels
                .get((id - CON_ID_BASE) as usize)
                .map(|c| (false, c.ra.to_degrees(), c.dec.to_degrees()))
        } else if id >= DSO_ID_BASE {
            self.scene
                .objects
                .get((id - DSO_ID_BASE) as usize)
                .map(|o| (false, o.ra_deg, o.dec_deg))
        } else if id >= BODY_ID_BASE {
            self.scene
                .bodies
                .iter()
                .find(|b| BODY_ID_BASE + b.id == id)
                .map(|b| (true, b.ra_deg, b.dec_deg))
        } else {
            self.scene.index_of(id).map(|i| {
                (
                    false,
                    self.scene.ra[i].to_degrees(),
                    self.scene.dec[i].to_degrees(),
                )
            })
        };
        if let Some((is_body, ra, dec)) = hit {
            let (x, y) = self
                .view
                .project(ra.to_radians(), dec.to_radians())
                .unwrap_or((0.0, 0.0));
            emit(&self.on_event, format!("{{\"type\":\"tap\",\"id\":{id},\"is_body\":{is_body},\"ra_deg\":{ra:.5},\"dec_deg\":{dec:.5},\"x\":{x:.1},\"y\":{y:.1},\"dist_px\":0}}"));
        }
    }
    pub fn theme_json(&self) -> String {
        serde_json::to_string(&self.theme_value()).unwrap()
    }
    fn theme_value(&self) -> serde_json::Value {
        serde_json::json!({"name": self.theme.name, "background": self.theme.background, "density": self.theme.density, "font_px": self.theme.font_px, "star_mode": self.theme.star_mode, "image_tint": self.theme.image_tint, "image_mono": self.theme.image_mono, "image_ink": self.theme.image_ink})
    }

    #[cfg(feature = "test-raster")]
    /// The CPU raster of the last frame, as raw RGBA: lets a test compare the WASM build's pixels with the native goldens.
    pub fn cpu_rgba(&self) -> Vec<u8> {
        skyview_render::cpu::CpuRenderer::new()
            .render(&self.last)
            .rgba
    }
}

#[cfg(feature = "test-raster")]
#[wasm_bindgen]
/// FNV-1a of the CPU raster of the fixed 320x240 scene in a theme, to compare with `cargo test -p skyview-render print_hash` (cross-toolchain).
pub fn cpu_pixel_hash(theme: &str) -> String {
    use skyview_render::cpu::{fnv1a, CpuRenderer};
    let (r, s) = (CpuRenderer::new(), Scene::synthetic());
    let mut v = View::new(320.0, 240.0);
    v.set_fov_deg(70.0);
    // the same pins as the native test (the hash predates the four layers that are on by default since 2026-12-18)
    v.layers.planet_moons = false;
    v.layers.cardinals = false;
    v.layers.meridian = false;
    v.layers.ecliptic = false;
    let dl = build_draw_list(&s, &v, &Theme::builtin(theme).unwrap(), &|t, px| {
        r.text_width(t, px)
    });
    format!("{:016x}", fnv1a(&r.render(&dl).rgba))
}

/// Parse a typed coordinate: `kind` is "ra" (hours or degrees), "dec" or "deg". JSON `{"ok":true,"deg":83.82,"negative_zero":false}` or
/// `{"ok":false,"error":"out_of_range","message":"..."}`. The sign of a zero declination is kept (`"negative_zero":true`).
#[wasm_bindgen]
pub fn coord_parse(kind: &str, text: &str) -> String {
    use skyview_core::coords::*;
    let r = match kind {
        "ra" => parse_ra(text),
        "ra_deg" => parse_ra_with(text, BareUnit::Degrees),
        "ra_hours" => parse_ra_with(text, BareUnit::Hours),
        "dec" => parse_dec(text),
        "deg" => parse_degrees(text),
        _ => {
            return "{\"ok\":false,\"error\":\"kind\",\"message\":\"kind is ra, ra_deg, ra_hours, dec or deg\"}"
                .into()
        }
    };
    match r {
        Ok(v) => format!(
            "{{\"ok\":true,\"deg\":{v},\"negative_zero\":{}}}",
            v == 0.0 && v.is_sign_negative()
        ),
        // the messages have no quotes or backslashes
        Err(e) => format!(
            "{{\"ok\":false,\"error\":\"{}\",\"message\":\"{e}\"}}",
            e.code()
        ),
    }
}

/// Format degrees as text: `kind` "ra" (05h35m17.3s), "dec" (+41°16′09″) or "deg" (decimal). Empty for a value that is not a number.
#[wasm_bindgen]
pub fn coord_format(kind: &str, deg: f64, decimals: u32) -> String {
    use skyview_core::coords::*;
    match kind {
        "ra" => format_ra(deg, decimals),
        "dec" => format_dec(deg, decimals),
        _ => format_degrees(deg, decimals),
    }
}

/// The Sun, Moon and planets for a time (milliseconds since 1970, UTC) as the JSON `set_bodies` reads, J2000 right ascension and declination. A
/// latitude that is not a finite number means no observer (geocentric); with an observer the Moon is topocentric. See `skyview_core::ephemeris`.
#[wasm_bindgen]
pub fn eph_bodies(ms: f64, lat_deg: f64, lon_deg: f64) -> String {
    let place = (lat_deg.is_finite() && lon_deg.is_finite())
        .then_some(skyview_core::ephemeris::Place { lat_deg, lon_deg });
    skyview_core::ephemeris::bodies_json(ms, place)
}

/// The apparent local sidereal time in degrees at a time (milliseconds since 1970, UTC) for an east longitude in degrees.
#[wasm_bindgen]
pub fn eph_lst(ms: f64, lon_deg: f64) -> f64 {
    skyview_core::ephemeris::lst_deg(ms, lon_deg)
}

/// The time slider's maths (`skyview_core::scrub`): the offset in seconds for a track position -1..1, and the position for an offset.
#[wasm_bindgen]
pub fn scrub_offset(pos: f64) -> f64 {
    skyview_core::scrub::offset_for(pos)
}
#[wasm_bindgen]
pub fn scrub_position(offset_s: f64) -> f64 {
    skyview_core::scrub::position_for(offset_s)
}
