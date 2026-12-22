//! A1: our own WebGL2 renderer through web-sys. Stars are point sprites with a per-vertex colour (one draw call), lines are
//! GL_LINES / strips; bodies, selection, crosshair and text go to a 2D canvas laid over the GL canvas (the browser's text
//! engine with the host's web font: sharper than a glyph atlas for 9 px labels and no atlas code to maintain).
use skyview_core::{phase_lit_polygon, DrawList, MarkKind};
use wasm_bindgen::prelude::*;
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, WebGl2RenderingContext as GL, WebGlProgram,
    WebGlShader, WebGlUniformLocation,
};

const VS_POINTS: &str = "#version 300 es
in vec4 a; in vec3 c; uniform vec2 u_size; uniform float u_dpr; out vec4 v_c;
void main(){ gl_Position = vec4(a.x/u_size.x*2.0-1.0, 1.0-a.y/u_size.y*2.0, 0.0, 1.0); gl_PointSize = (a.z*2.0+1.5)*u_dpr; v_c = vec4(c, a.w); }";
const FS_POINTS: &str = "#version 300 es
precision mediump float; in vec4 v_c; out vec4 o;
void main(){ float d = length(gl_PointCoord-vec2(0.5))*2.0; o = vec4(v_c.rgb, smoothstep(1.0,0.55,d)*v_c.a); }";
const VS_LINES: &str = "#version 300 es
in vec2 p; uniform vec2 u_size; void main(){ gl_Position = vec4(p.x/u_size.x*2.0-1.0, 1.0-p.y/u_size.y*2.0, 0.0, 1.0); }";
const FS_LINES: &str = "#version 300 es
precision mediump float; uniform vec4 u_col; out vec4 o; void main(){ o = u_col; }";

const VS_LAND: &str = "#version 300 es
in vec2 p; in vec2 t; in vec4 c; uniform vec2 u_size; out vec2 v_t; out vec4 v_c;
void main(){ gl_Position = vec4(p.x/u_size.x*2.0-1.0, 1.0-p.y/u_size.y*2.0, 0.0, 1.0); v_t = t; v_c = c; }";
// textured: the panorama (repeats in u, clamped in v), its luminance times the theme's tint when mono, times brightness, alpha from
// the texel times opacity; untextured: the vertex colour and alpha (already tinted by the core)
const FS_LAND: &str = "#version 300 es
precision mediump float; in vec2 v_t; in vec4 v_c; uniform sampler2D u_tex; uniform float u_on; uniform float u_mono; uniform vec3 u_tint; uniform vec2 u_adj; out vec4 o;
void main(){
  if (u_on < 0.5) { o = v_c; return; }
  vec4 s = texture(u_tex, v_t);
  vec3 rgb = u_mono > 0.5 ? u_tint * dot(s.rgb, vec3(0.299, 0.587, 0.114)) * u_adj.y : s.rgb * u_adj.y;
  o = vec4(min(rgb, vec3(1.0)), s.a * u_adj.x);
}";

const VS_TILE: &str = "#version 300 es
in vec2 p; in vec2 t; in float a; uniform vec2 u_size; out vec2 v_t; out float v_a;
void main(){ gl_Position = vec4(p.x/u_size.x*2.0-1.0, 1.0-p.y/u_size.y*2.0, 0.0, 1.0); v_t = t; v_a = a; }";
const FS_TILE: &str = "#version 300 es
precision mediump float; in vec2 v_t; in float v_a; uniform sampler2D u_tex; uniform vec3 u_tint; uniform float u_alpha; uniform float u_mode; uniform float u_over; uniform vec3 u_paper; uniform float u_soft; uniform float u_gamma; uniform float u_gain; uniform float u_opacity; out vec4 o;
void main(){
  // the Gaia base is no finer than 81 arcsec a pixel: magnified past two screen pixels a texel its grain is shown as the blocks it is. Sample
  // a coarser mip there (a blur: no detail is made up); the DSS light that is added over it carries the real detail where there is any.
  vec2 ts = vec2(textureSize(u_tex, 0));
  float mag = 1.0 / max(max(length(dFdx(v_t * ts)), length(dFdy(v_t * ts))), 1e-4);
  float soft = u_soft * clamp((log2(mag) - 1.0) * 0.75, 0.0, 1.5);
  vec3 c = (soft > 0.0 ? texture(u_tex, v_t, log2(mag) + soft) : texture(u_tex, v_t)).rgb;
  c = min(pow(c, vec3(u_gamma)) * u_gain, 1.0);
  float l = dot(c, vec3(0.299, 0.587, 0.114));
  float al = u_alpha * u_opacity * v_a;
  if (al < 0.002) discard;
  if (u_over > 0.5) {
    // light added to what is under (premultiplied for ONE, ONE_MINUS_SRC_COLOR) or, on the light theme, ink multiplied over it
    o = u_mode > 1.5 ? vec4(vec3(1.0 - l*0.85*al), 1.0) : vec4(u_tint*l*al, 0.0);
  }
  else if (u_mode > 1.5) { o = vec4(u_paper*(1.0 - l*0.85), al); }
  else if (u_mode > 0.5) { o = vec4(u_tint*l, al); }
  else { o = vec4(c, al); }
}";

fn shader(gl: &GL, kind: u32, src: &str) -> Result<WebGlShader, JsValue> {
    let s = gl.create_shader(kind).ok_or("no shader")?;
    gl.shader_source(&s, src);
    gl.compile_shader(&s);
    if gl.get_shader_parameter(&s, GL::COMPILE_STATUS).as_bool() != Some(true) {
        return Err(JsValue::from_str(
            &gl.get_shader_info_log(&s).unwrap_or_default(),
        ));
    }
    Ok(s)
}
fn program(gl: &GL, vs: &str, fs: &str) -> Result<WebGlProgram, JsValue> {
    let p = gl.create_program().ok_or("no program")?;
    gl.attach_shader(&p, &shader(gl, GL::VERTEX_SHADER, vs)?);
    gl.attach_shader(&p, &shader(gl, GL::FRAGMENT_SHADER, fs)?);
    gl.link_program(&p);
    if gl.get_program_parameter(&p, GL::LINK_STATUS).as_bool() != Some(true) {
        return Err(JsValue::from_str(
            &gl.get_program_info_log(&p).unwrap_or_default(),
        ));
    }
    Ok(p)
}
fn rgb(c: [u8; 3]) -> String {
    format!("rgb({},{},{})", c[0], c[1], c[2])
}

struct TileLocations {
    size: Option<WebGlUniformLocation>,
    tint: Option<WebGlUniformLocation>,
    tex: Option<WebGlUniformLocation>,
    mode: Option<WebGlUniformLocation>,
    paper: Option<WebGlUniformLocation>,
    over: Option<WebGlUniformLocation>,
    soft: Option<WebGlUniformLocation>,
    alpha: Option<WebGlUniformLocation>,
    gamma: Option<WebGlUniformLocation>,
    gain: Option<WebGlUniformLocation>,
    opacity: Option<WebGlUniformLocation>,
    p: u32,
    t: u32,
    a: u32,
}

impl TileLocations {
    fn new(gl: &GL, program: &WebGlProgram) -> TileLocations {
        let u = |n: &str| gl.get_uniform_location(program, n);
        let at = |n: &str| gl.get_attrib_location(program, n) as u32;
        TileLocations {
            size: u("u_size"),
            tint: u("u_tint"),
            tex: u("u_tex"),
            mode: u("u_mode"),
            paper: u("u_paper"),
            over: u("u_over"),
            soft: u("u_soft"),
            alpha: u("u_alpha"),
            gamma: u("u_gamma"),
            gain: u("u_gain"),
            opacity: u("u_opacity"),
            p: at("p"),
            t: at("t"),
            a: at("a"),
        }
    }
}

pub struct GlRenderer {
    gl: GL,
    ctx: CanvasRenderingContext2d,
    gl_canvas: HtmlCanvasElement,
    overlay: HtmlCanvasElement,
    pp: WebGlProgram,
    lp: WebGlProgram,
    land: WebGlProgram,
    tp: WebGlProgram,
    /// the tile program's locations, looked up once: in Safari each lookup crosses to the GPU process, and there were about three
    /// per tile and frame
    tile_loc: TileLocations,
    /// the pictures of the Moon and the planets (a row of cells in the order of `BODY_IMAGES`, `BODY_COLUMNS` wide),
    /// already in the theme's colours; None until the host has it
    atlas: Option<HtmlCanvasElement>,
    /// the all-sky tiles the host has decoded and uploaded: (texture, bytes, the frame it was last drawn in)
    tiles: std::collections::HashMap<skyview_core::TileKey, (web_sys::WebGlTexture, usize, u64)>,
    tile_bytes: usize,
    frame: u64,
    /// the panorama the host decoded and uploaded
    pano: Option<web_sys::WebGlTexture>,
    buf: web_sys::WebGlBuffer,
    pub dpr: f64,
    font_family: String,
}

impl GlRenderer {
    pub fn new(
        gl_canvas: HtmlCanvasElement,
        overlay: HtmlCanvasElement,
    ) -> Result<GlRenderer, JsValue> {
        let gl: GL = gl_canvas
            .get_context("webgl2")?
            .ok_or("WebGL2 not available")?
            .dyn_into()?;
        let ctx: CanvasRenderingContext2d =
            overlay.get_context("2d")?.ok_or("no 2d")?.dyn_into()?;
        let (pp, lp, land, tp) = (
            program(&gl, VS_POINTS, FS_POINTS)?,
            program(&gl, VS_LINES, FS_LINES)?,
            program(&gl, VS_LAND, FS_LAND)?,
            program(&gl, VS_TILE, FS_TILE)?,
        );
        let buf = gl.create_buffer().ok_or("no buffer")?;
        let tile_loc = TileLocations::new(&gl, &tp);
        gl.enable(GL::BLEND);
        gl.blend_func(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA);
        Ok(GlRenderer {
            gl,
            ctx,
            gl_canvas,
            overlay,
            pp,
            lp,
            land,
            tile_loc,
            atlas: None,
            tp,
            tiles: std::collections::HashMap::new(),
            tile_bytes: 0,
            frame: 0,
            pano: None,
            buf,
            dpr: 1.0,
            font_family: "monospace".into(),
        })
    }
    pub fn resize(&mut self, w: f64, h: f64, dpr: f64) {
        self.dpr = dpr;
        for c in [&self.gl_canvas, &self.overlay] {
            c.set_width((w * dpr) as u32);
            c.set_height((h * dpr) as u32);
        }
        self.gl.viewport(0, 0, (w * dpr) as i32, (h * dpr) as i32);
    }
    /// The host uploaded the decoded panorama as a texture (RGBA, top row first, repeat in S, clamp in T), or `None` to remove it.
    pub fn set_pano_texture(&mut self, tex: Option<web_sys::WebGlTexture>) {
        self.pano = tex;
    }
    pub fn has_pano_texture(&self) -> bool {
        self.pano.is_some()
    }
    /// The landscape: over the stars and lines, under the overlay (labels, planets, object ellipses).
    fn draw_landscape(&self, dl: &DrawList) {
        let ls = &dl.landscape;
        if ls.is_empty() || (ls.textured && self.pano.is_none()) {
            return;
        }
        let (gl, t) = (&self.gl, &dl.theme);
        let pr = &self.land;
        gl.use_program(Some(pr));
        let u = |n: &str| gl.get_uniform_location(pr, n);
        gl.uniform2f(u("u_size").as_ref(), dl.w as f32, dl.h as f32);
        gl.uniform1f(u("u_on").as_ref(), if ls.textured { 1.0 } else { 0.0 });
        gl.uniform1f(
            u("u_mono").as_ref(),
            if t.landscape_mono { 1.0 } else { 0.0 },
        );
        gl.uniform3f(
            u("u_tint").as_ref(),
            t.landscape_tint[0] as f32 / 255.0,
            t.landscape_tint[1] as f32 / 255.0,
            t.landscape_tint[2] as f32 / 255.0,
        );
        gl.uniform2f(u("u_adj").as_ref(), ls.opacity as f32, ls.brightness as f32);
        gl.uniform1i(u("u_tex").as_ref(), 0);
        if ls.textured {
            gl.active_texture(GL::TEXTURE0);
            gl.bind_texture(GL::TEXTURE_2D, self.pano.as_ref());
        }
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.buf));
        gl.buffer_data_with_array_buffer_view(
            GL::ARRAY_BUFFER,
            &js_sys::Float32Array::from(ls.verts.as_slice()),
            GL::STREAM_DRAW,
        );
        for (name, size, off) in [("p", 2, 0), ("t", 2, 8), ("c", 4, 16)] {
            let l = gl.get_attrib_location(pr, name) as u32;
            gl.enable_vertex_attrib_array(l);
            gl.vertex_attrib_pointer_with_i32(l, size, GL::FLOAT, false, 32, off);
        }
        gl.draw_arrays(GL::TRIANGLES, 0, (ls.verts.len() / 8) as i32);
    }
    /// The host uploaded a decoded all-sky tile (RGBA, top row first, mipmapped): `w x h` pixels.
    pub fn set_tile(
        &mut self,
        key: skyview_core::TileKey,
        tex: web_sys::WebGlTexture,
        w: u32,
        h: u32,
    ) {
        let bytes = (w * h * 4) as usize * 4 / 3;
        if let Some(old) = self.tiles.insert(key, (tex, bytes, self.frame)) {
            self.tile_bytes -= old.1;
            self.gl.delete_texture(Some(&old.0));
        }
        self.tile_bytes += bytes;
    }
    pub fn has_tile(&self, key: &skyview_core::TileKey) -> bool {
        self.tiles.contains_key(key)
    }
    /// Keep the texture memory under `cap` bytes: the tiles that were not drawn in the last 60 frames go, the longest unused first (the finest first among equals).
    /// Returns the keys dropped (the core must stop counting them as ready).
    pub fn evict_tiles(&mut self, cap: usize) -> Vec<skyview_core::TileKey> {
        let mut gone = Vec::new();
        if self.tile_bytes <= cap {
            return gone;
        }
        let mut order: Vec<(u64, std::cmp::Reverse<u8>, skyview_core::TileKey)> = self
            .tiles
            .iter()
            // the coarse base (orders 0 to 2: a few hundred small tiles) is never evicted: it is what covers the whole sky when a finer
            // tile is gone or not yet there, and a parent that is not drawn because its child is opaque is still the child's fallback
            .filter(|(k, v)| v.2 + 60 < self.frame && k.1 > 2)
            .map(|(k, v)| (v.2, std::cmp::Reverse(k.1), *k))
            .collect();
        order.sort();
        let order: Vec<(u64, skyview_core::TileKey)> =
            order.into_iter().map(|(f, _, k)| (f, k)).collect();
        for (_, k) in order {
            if self.tile_bytes <= cap {
                break;
            }
            if let Some((tex, bytes, _)) = self.tiles.remove(&k) {
                self.gl.delete_texture(Some(&tex));
                self.tile_bytes -= bytes;
                gone.push(k);
            }
        }
        gone
    }
    pub fn tile_memory(&self) -> usize {
        self.tile_bytes
    }
    /// The all-sky tiles, first of all: each mesh cell is two triangles; the texture coordinate of mesh vertex (a, b) is
    /// `(b / n, a / n)` (the picture's column along v, its row along u).
    fn draw_tiles(&mut self, dl: &DrawList) {
        self.frame += 1;
        if dl.tiles.is_empty() {
            return;
        }
        let (gl, t, loc) = (&self.gl, &dl.theme, &self.tile_loc);
        gl.use_program(Some(&self.tp));
        gl.uniform2f(loc.size.as_ref(), dl.w as f32, dl.h as f32);
        gl.uniform3f(
            loc.tint.as_ref(),
            t.image_tint[0] as f32 / 255.0,
            t.image_tint[1] as f32 / 255.0,
            t.image_tint[2] as f32 / 255.0,
        );
        gl.uniform1i(loc.tex.as_ref(), 0);
        let mode = if t.image_ink {
            2.0
        } else if t.image_mono {
            1.0
        } else {
            0.0
        };
        gl.uniform1f(loc.mode.as_ref(), mode);
        gl.uniform3f(
            loc.paper.as_ref(),
            t.background[0] as f32 / 255.0,
            t.background[1] as f32 / 255.0,
            t.background[2] as f32 / 255.0,
        );
        // the canvas keeps its alpha (it is opaque): only the colour is blended, replacing what is under by the tile's alpha
        gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        let (lp, lt, la) = (loc.p, loc.t, loc.a);
        // a see-through survey is blended once a pixel: its tiles come finest first and the depth buffer keeps the parent out
        let mut once = None;
        for d in &dl.tiles {
            let survey = d.once.then_some(d.key.0);
            if survey != once {
                once = survey;
                if once.is_some() {
                    gl.enable(GL::DEPTH_TEST);
                    gl.depth_func(GL::LESS);
                    gl.clear(GL::DEPTH_BUFFER_BIT);
                } else {
                    gl.disable(GL::DEPTH_TEST);
                }
            }
            let Some(entry) = self.tiles.get_mut(&d.key) else {
                continue;
            };
            entry.2 = self.frame;
            let n = d.n as usize;
            let mut v: Vec<f32> = Vec::with_capacity(n * n * 30);
            for j in 0..n {
                for i in 0..n {
                    let at = |a: usize, b: usize| {
                        let p = d.pts[b * (n + 1) + a];
                        [
                            p[0] as f32,
                            p[1] as f32,
                            b as f32 / n as f32,
                            a as f32 / n as f32,
                            skyview_core::hips::vertex_alpha(&d.feather, d.n, a as u32, b as u32)
                                as f32,
                        ]
                    };
                    let (q0, q1, q2, q3) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                    for q in [q0, q1, q2, q0, q2, q3] {
                        v.extend(q);
                    }
                }
            }
            gl.active_texture(GL::TEXTURE0);
            gl.bind_texture(GL::TEXTURE_2D, Some(&entry.0));
            gl.uniform1f(loc.over.as_ref(), if d.overlay { 1.0 } else { 0.0 });
            if d.overlay {
                // screen (light) or multiply (ink); the canvas keeps its alpha
                if t.image_ink {
                    gl.blend_func_separate(GL::ZERO, GL::SRC_COLOR, GL::ZERO, GL::ONE);
                } else {
                    gl.blend_func_separate(GL::ONE, GL::ONE_MINUS_SRC_COLOR, GL::ZERO, GL::ONE);
                }
            } else {
                gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
            }
            // only the whole-sky base (survey 0) is softened: a host's own tiles and the DSS detail are real detail
            gl.uniform1f(
                loc.soft.as_ref(),
                if d.key.0 == 0 && !d.overlay { 1.0 } else { 0.0 },
            );
            gl.uniform1f(loc.alpha.as_ref(), d.alpha as f32);
            gl.uniform1f(loc.gamma.as_ref(), d.tone.gamma as f32);
            gl.uniform1f(loc.gain.as_ref(), d.tone.gain as f32);
            gl.uniform1f(loc.opacity.as_ref(), d.tone.opacity as f32);
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.buf));
            gl.buffer_data_with_array_buffer_view(
                GL::ARRAY_BUFFER,
                &js_sys::Float32Array::from(v.as_slice()),
                GL::STREAM_DRAW,
            );
            gl.enable_vertex_attrib_array(lp);
            gl.vertex_attrib_pointer_with_i32(lp, 2, GL::FLOAT, false, 20, 0);
            gl.enable_vertex_attrib_array(lt);
            gl.vertex_attrib_pointer_with_i32(lt, 2, GL::FLOAT, false, 20, 8);
            gl.enable_vertex_attrib_array(la);
            gl.vertex_attrib_pointer_with_i32(la, 1, GL::FLOAT, false, 20, 16);
            gl.draw_arrays(GL::TRIANGLES, 0, (n * n * 6) as i32);
            gl.disable_vertex_attrib_array(lt);
            gl.disable_vertex_attrib_array(la);
        }
        gl.disable(GL::DEPTH_TEST);
        gl.blend_func(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA);
    }
    pub fn set_body_atlas(&mut self, atlas: Option<HtmlCanvasElement>) {
        self.atlas = atlas;
    }
    /// Half of Saturn's rings, in the frame turned so that its north is up: the half `below` the globe's centre or above.
    fn ring_half(&self, c_t: &skyview_core::Theme, r: f64, open: f64, below: bool) {
        let c = &self.ctx;
        let (from, to) = if below {
            (0.0, std::f64::consts::PI)
        } else {
            (std::f64::consts::PI, std::f64::consts::TAU)
        };
        // inner and outer radius (in globe radii) and the opacity of the C, B and A rings; the gap is Cassini's
        for (a, b, alpha) in [(1.24, 1.52, 0.3), (1.53, 1.95, 0.95), (2.03, 2.27, 0.75)] {
            let mid = (a + b) / 2.0 * r;
            let colour = if c_t.image_mono {
                c_t.image_tint
            } else if c_t.image_ink {
                c_t.body
            } else {
                [214, 196, 160]
            };
            let dim = if c_t.image_mono { 0.75 } else { 1.0 };
            c.set_stroke_style_str(&format!(
                "rgba({},{},{},{})",
                colour[0],
                colour[1],
                colour[2],
                alpha * dim
            ));
            // a tilted ring: a circle squeezed, so that its width is squeezed with it
            c.save();
            let _ = c.scale(1.0, open.max(0.015));
            c.set_line_width((b - a) * r);
            c.begin_path();
            let _ = c.arc(0.0, 0.0, mid, from, to);
            c.stroke();
            c.restore();
        }
    }
    /// A body with its picture: turned to its north, Saturn inside its rings, the unlit part shaded by the phase.
    fn draw_picture(&self, t: &skyview_core::Theme, b: &skyview_core::BodyDraw, cell: usize) {
        let (c, Some(atlas)) = (&self.ctx, self.atlas.as_ref()) else {
            return;
        };
        let size = f64::from(atlas.width()) / f64::from(skyview_core::BODY_COLUMNS);
        let (sx, sy) = (
            (cell % skyview_core::BODY_COLUMNS as usize) as f64 * size,
            (cell / skyview_core::BODY_COLUMNS as usize) as f64 * size,
        );
        c.save();
        let _ = c.translate(b.x, b.y);
        let _ = c.rotate(b.north_px + std::f64::consts::FRAC_PI_2);
        // the near half of the rings is on the side away from the north pole when we see their north face
        let near_below = b.ring.is_some_and(|s| s >= 0.0);
        if let Some(s) = b.ring {
            self.ring_half(t, b.r, s.abs(), !near_below);
        }
        let _ = c.draw_image_with_html_canvas_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            atlas,
            sx,
            sy,
            size,
            size,
            -b.r,
            -b.r,
            2.0 * b.r,
            2.0 * b.r,
        );
        if let Some(s) = b.ring {
            self.ring_half(t, b.r, s.abs(), near_below);
        }
        c.restore();
        let lit = match b.limb_px {
            Some(l) => phase_lit_polygon(b.x, b.y, b.r, b.phase, l),
            None => Vec::new(),
        };
        if let Some((first, rest)) = lit.split_first() {
            // the disc less the lit part, filled with the sky's own colour
            c.set_fill_style_str(&format!(
                "rgba({},{},{},0.82)",
                t.background[0], t.background[1], t.background[2]
            ));
            c.begin_path();
            let _ = c.arc(b.x, b.y, b.r, 0.0, std::f64::consts::TAU);
            c.move_to(first[0], first[1]);
            for q in rest {
                c.line_to(q[0], q[1]);
            }
            c.close_path();
            c.fill_with_canvas_winding_rule(web_sys::CanvasWindingRule::Evenodd);
        }
    }
    pub fn set_font_family(&mut self, f: &str) {
        self.font_family = f.to_string();
    }
    pub fn measure(&self, text: &str, px: f64) -> f64 {
        self.ctx.set_font(&format!("{px}px {}", self.font_family));
        self.ctx
            .measure_text(text)
            .map(|m| m.width())
            .unwrap_or(0.6 * px * text.chars().count() as f64)
    }

    pub fn draw(&mut self, dl: &DrawList) {
        {
            let (gl, t) = (&self.gl, &dl.theme);
            gl.clear_color(
                t.background[0] as f32 / 255.0,
                t.background[1] as f32 / 255.0,
                t.background[2] as f32 / 255.0,
                1.0,
            );
            gl.clear(GL::COLOR_BUFFER_BIT);
        }
        self.draw_tiles(dl);
        let (gl, t) = (&self.gl, &dl.theme);
        let f = |c: [u8; 3]| {
            [
                c[0] as f32 / 255.0,
                c[1] as f32 / 255.0,
                c[2] as f32 / 255.0,
            ]
        };
        gl.use_program(Some(&self.lp));
        gl.uniform2f(
            gl.get_uniform_location(&self.lp, "u_size").as_ref(),
            dl.w as f32,
            dl.h as f32,
        );
        let loc = gl.get_attrib_location(&self.lp, "p") as u32;
        let col = gl.get_uniform_location(&self.lp, "u_col");
        let draw = |pts: &[f32], mode: u32, c: [u8; 3], a: f32| {
            if pts.len() < 4 {
                return;
            }
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.buf));
            gl.buffer_data_with_array_buffer_view(
                GL::ARRAY_BUFFER,
                &js_sys::Float32Array::from(pts),
                GL::STREAM_DRAW,
            );
            gl.enable_vertex_attrib_array(loc);
            gl.vertex_attrib_pointer_with_i32(loc, 2, GL::FLOAT, false, 0, 0);
            let c = f(c);
            gl.uniform4f(col.as_ref(), c[0], c[1], c[2], a);
            gl.draw_arrays(mode, 0, (pts.len() / 2) as i32);
        };
        let flat = |p: &[[f64; 2]]| -> Vec<f32> {
            p.iter().flat_map(|q| [q[0] as f32, q[1] as f32]).collect()
        };
        for g in &dl.grid {
            draw(&flat(g), GL::LINE_STRIP, t.grid, 0.8);
        }
        for (v, c) in [
            (&dl.altaz, t.altaz_grid),
            (&dl.equator, t.equator),
            (&dl.ecliptic, t.ecliptic),
            (&dl.meridian, t.meridian),
        ] {
            for g in v {
                draw(&flat(g), GL::LINE_STRIP, c, 0.9);
            }
        }
        for piece in &dl.horizon {
            draw(&flat(piece), GL::LINE_STRIP, t.horizon, 1.0);
        }
        for b in &dl.boundaries {
            draw(&flat(b), GL::LINE_STRIP, t.boundary, 0.7);
        }
        let v: Vec<f32> = dl
            .lines
            .iter()
            .flat_map(|l| [l[0] as f32, l[1] as f32, l[2] as f32, l[3] as f32])
            .collect();
        draw(
            &v,
            GL::LINES,
            t.constellation_line,
            t.constellation_alpha as f32,
        );
        draw(&flat(&dl.fov), GL::LINE_LOOP, t.fov, 1.0);
        // stars: x, y, radius, alpha, r, g, b per vertex
        gl.use_program(Some(&self.pp));
        gl.uniform2f(
            gl.get_uniform_location(&self.pp, "u_size").as_ref(),
            dl.w as f32,
            dl.h as f32,
        );
        gl.uniform1f(
            gl.get_uniform_location(&self.pp, "u_dpr").as_ref(),
            self.dpr as f32,
        );
        let mut sv: Vec<f32> = Vec::with_capacity(dl.stars.len() * 7);
        for s in &dl.stars {
            let c = f(t.star_color(s.class));
            sv.extend([
                s.x as f32, s.y as f32, s.r as f32, s.a as f32, c[0], c[1], c[2],
            ]);
        }
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.buf));
        gl.buffer_data_with_array_buffer_view(
            GL::ARRAY_BUFFER,
            &js_sys::Float32Array::from(&sv[..]),
            GL::STREAM_DRAW,
        );
        let (la, lc) = (
            gl.get_attrib_location(&self.pp, "a") as u32,
            gl.get_attrib_location(&self.pp, "c") as u32,
        );
        gl.enable_vertex_attrib_array(la);
        gl.vertex_attrib_pointer_with_i32(la, 4, GL::FLOAT, false, 28, 0);
        gl.enable_vertex_attrib_array(lc);
        gl.vertex_attrib_pointer_with_i32(lc, 3, GL::FLOAT, false, 28, 16);
        gl.draw_arrays(GL::POINTS, 0, dl.stars.len() as i32);
        self.draw_landscape(dl);
        // overlay
        let (c, d) = (&self.ctx, t.density);
        let _ = c.set_transform(self.dpr, 0.0, 0.0, self.dpr, 0.0, 0.0);
        c.clear_rect(0.0, 0.0, dl.w, dl.h);
        for b in &dl.bodies {
            if let (Some(cell), true) = (b.image, self.atlas.is_some()) {
                self.draw_picture(t, b, cell);
                continue;
            }
            let lit = match b.limb_px {
                Some(l) => phase_lit_polygon(b.x, b.y, b.r, b.phase, l),
                None => Vec::new(),
            };
            c.set_global_alpha(if lit.is_empty() { 1.0 } else { 0.22 });
            c.set_fill_style_str(&rgb(t.body));
            c.begin_path();
            let _ = c.arc(b.x, b.y, b.r, 0.0, std::f64::consts::TAU);
            c.fill();
            c.set_global_alpha(1.0);
            if let Some((first, rest)) = lit.split_first() {
                c.begin_path();
                c.move_to(first[0], first[1]);
                for q in rest {
                    c.line_to(q[0], q[1]);
                }
                c.close_path();
                c.fill();
            }
        }
        c.set_fill_style_str(&format!(
            "rgba({},{},{},0.6)",
            t.ground[0], t.ground[1], t.ground[2]
        ));
        for r in &dl.ground {
            c.fill_rect(r[0], r[1], r[2], r[3]);
        }
        c.set_stroke_style_str(&rgb(t.object));
        c.set_line_width(d);
        for o in &dl.objects {
            c.begin_path();
            if o.kind == skyview_core::packfmt::objects::kind::DARK_NEBULA {
                // dashed: every other chord of a 48-sided ellipse (the same shape as the CPU backend draws)
                let (sr, cr) = o.rot.sin_cos();
                let pt = |k: usize| {
                    let a = k as f64 / 48.0 * std::f64::consts::TAU;
                    let (ex, ey) = (o.rx * a.cos(), o.ry * a.sin());
                    (o.x + ex * cr - ey * sr, o.y + ex * sr + ey * cr)
                };
                for k in (0..48).step_by(2) {
                    let (a, b) = (pt(k), pt(k + 1));
                    c.move_to(a.0, a.1);
                    c.line_to(b.0, b.1);
                }
            } else {
                let _ = c.ellipse(o.x, o.y, o.rx, o.ry, o.rot, 0.0, std::f64::consts::TAU);
            }
            c.stroke();
        }
        // the planets' moons: a filled dot, a ring when the planet's shadow covers it
        for m in &dl.pmoons {
            // a halo in the sky colour, so a moon in front of the planet's disc is told from it
            c.set_fill_style_str(&rgb(t.background));
            c.begin_path();
            let _ = c.arc(m.x, m.y, m.r + 1.4 * d, 0.0, std::f64::consts::TAU);
            c.fill();
            c.begin_path();
            let _ = c.arc(m.x, m.y, m.r, 0.0, std::f64::consts::TAU);
            if m.eclipsed {
                c.set_stroke_style_str(&rgb(t.body));
                c.set_line_width(1.2 * d);
                c.stroke();
            } else {
                c.set_fill_style_str(&rgb(t.body));
                c.fill();
            }
        }
        for m in &dl.marks {
            let (col, w) = match m.kind {
                MarkKind::User => (t.user_object, 1.6),
                MarkKind::List => (t.list_marker, 1.6),
                MarkKind::Next => (t.list_next, 2.4),
                MarkKind::Path => (t.list_path, 1.0),
                MarkKind::Pick => (t.pick, 1.6),
                MarkKind::Satellite => (t.satellite, 1.6),
                MarkKind::Comet => (t.comet, 1.4),
                MarkKind::TargetPlanned => (t.marker_planned, 1.8),
                MarkKind::TargetRunning => (t.marker_running, 2.4),
                MarkKind::TargetDone => (t.marker_done, 2.0),
                MarkKind::TargetSkipped => (t.marker_skipped, 1.8),
                MarkKind::TargetSelected => (t.selection, 2.2),
            };
            c.set_stroke_style_str(&rgb(col));
            c.set_line_width(w * d);
            c.begin_path();
            for (i, p) in m.pts.iter().enumerate() {
                if i == 0 {
                    c.move_to(p[0], p[1]);
                } else {
                    c.line_to(p[0], p[1]);
                }
            }
            if m.closed {
                c.close_path();
            }
            c.stroke();
        }
        if let Some([x, y, r]) = dl.selection {
            c.set_stroke_style_str(&rgb(t.selection));
            c.set_line_width(1.5 * d);
            c.begin_path();
            let _ = c.arc(x, y, r, 0.0, std::f64::consts::TAU);
            c.stroke();
        }
        c.set_font(&format!("{}px {}", t.font_px * d, self.font_family));
        c.set_text_baseline("top");
        c.set_fill_style_str(&rgb(t.label));
        for l in &dl.labels {
            let _ = c.fill_text(&l.text, l.x, l.y);
        }
        c.set_fill_style_str(&rgb(t.cardinal));
        for cd in &dl.cardinals {
            let _ = c.fill_text(
                &cd.text,
                cd.x - t.font_px * d * 0.3,
                cd.y - t.font_px * d * 1.2,
            );
        }
        if let Some(cp) = &dl.compass {
            c.set_stroke_style_str(&rgb(t.fov));
            c.set_fill_style_str(&rgb(t.fov));
            c.set_line_width(d);
            c.begin_path();
            for (e, txt) in [(cp.n, &cp.n_text), (cp.e, &cp.e_text)] {
                c.move_to(cp.o[0], cp.o[1]);
                c.line_to(cp.o[0] + e[0], cp.o[1] + e[1]);
                let _ = c.fill_text(
                    txt,
                    cp.o[0] + e[0] * 1.25 - t.font_px * d * 0.3,
                    cp.o[1] + e[1] * 1.25 - t.font_px * d * 0.5,
                );
            }
            c.stroke();
        }
        if let Some([x, y]) = dl.crosshair {
            c.set_stroke_style_str(&rgb(t.crosshair));
            c.set_line_width(d);
            c.begin_path();
            for (a, b, cc, e) in [
                (-14.0, 0.0, -4.0, 0.0),
                (4.0, 0.0, 14.0, 0.0),
                (0.0, -14.0, 0.0, -4.0),
                (0.0, 4.0, 0.0, 14.0),
            ] {
                c.move_to(x + a * d, y + b * d);
                c.line_to(x + cc * d, y + e * d);
            }
            c.stroke();
        }
    }
}
