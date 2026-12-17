//! A1: our own WebGL2 renderer through web-sys. Stars are point sprites with a per-vertex colour (one draw call), lines are
//! GL_LINES / strips; bodies, selection, crosshair and text go to a 2D canvas laid over the GL canvas (the browser's text
//! engine with the host's web font: sharper than a glyph atlas for 9 px labels and no atlas code to maintain).
use skyview_core::{DrawList, MarkKind};
use wasm_bindgen::prelude::*;
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, WebGl2RenderingContext as GL, WebGlProgram,
    WebGlShader,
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

const VS_IMAGE: &str = "#version 300 es
in vec2 p; in vec2 t; uniform vec2 u_size; out vec2 v_t;
void main(){ gl_Position = vec4(p.x/u_size.x*2.0-1.0, 1.0-p.y/u_size.y*2.0, 0.0, 1.0); v_t = t; }";
// a grey picture (the red channel): background subtracted (u_black), asinh stretch, contrast and brightness, the edge faded over
// 15% of the width (cosine), colour = tint * value, added with the screen blend (premultiplied: ONE, ONE_MINUS_SRC_COLOR).
// The same arithmetic as `imagery::shade` and `imagery::edge` in the core.
const FS_IMAGE: &str = "#version 300 es
precision mediump float; in vec2 v_t; uniform sampler2D u_tex; uniform vec3 u_tint; uniform vec3 u_adj; uniform float u_black; uniform float u_ink; out vec4 o;
float ramp(float t){ float d = clamp(min(t, 1.0-t)/0.15, 0.0, 1.0); return 0.5 - 0.5*cos(3.14159265*d); }
void main(){
  float g = texture(u_tex, v_t).r;
  float x = max((g-u_black)/max(1.0-u_black, 1e-6), 0.0);
  float s = asinh(4.0*x)/asinh(4.0);
  float v = clamp(s*u_adj.y + u_adj.z*min(1.0, 8.0*s), 0.0, 1.0) * ramp(v_t.x) * ramp(v_t.y) * u_adj.x;
  o = u_ink > 0.5 ? vec4(vec3(v*0.85), 0.0) : vec4(u_tint*v, 1.0);
}";

// an all-sky tile (RGB): its own colours (dark themes), the luminance times the tint (the night theme: red only) or ink on the
// paper (the light theme). The alpha fades a tile in over its parent.
const VS_TILE: &str = "#version 300 es
in vec2 p; in vec2 t; in float a; uniform vec2 u_size; out vec2 v_t; out float v_a;
void main(){ gl_Position = vec4(p.x/u_size.x*2.0-1.0, 1.0-p.y/u_size.y*2.0, 0.0, 1.0); v_t = t; v_a = a; }";
const FS_TILE: &str = "#version 300 es
precision mediump float; in vec2 v_t; in float v_a; uniform sampler2D u_tex; uniform vec3 u_tint; uniform float u_alpha; uniform float u_mode; uniform float u_over; uniform vec3 u_paper; out vec4 o;
void main(){
  vec3 c = texture(u_tex, v_t).rgb;
  float l = dot(c, vec3(0.299, 0.587, 0.114));
  float al = u_alpha * v_a;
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

pub struct GlRenderer {
    gl: GL,
    ctx: CanvasRenderingContext2d,
    gl_canvas: HtmlCanvasElement,
    overlay: HtmlCanvasElement,
    pp: WebGlProgram,
    lp: WebGlProgram,
    land: WebGlProgram,
    ip: WebGlProgram,
    tp: WebGlProgram,
    /// the all-sky tiles the host has decoded and uploaded: (texture, bytes, the frame it was last drawn in)
    tiles: std::collections::HashMap<skyview_core::TileKey, (web_sys::WebGlTexture, usize, u64)>,
    tile_bytes: usize,
    frame: u64,
    /// the cutouts the host has decoded and uploaded (by `Scene::images` index)
    textures: std::collections::HashMap<u32, web_sys::WebGlTexture>,
    /// the black level (0 to 1) of each cutout, measured by the host
    blacks: std::collections::HashMap<u32, f32>,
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
        let (pp, lp, land, ip, tp) = (
            program(&gl, VS_POINTS, FS_POINTS)?,
            program(&gl, VS_LINES, FS_LINES)?,
            program(&gl, VS_LAND, FS_LAND)?,
            program(&gl, VS_IMAGE, FS_IMAGE)?,
            program(&gl, VS_TILE, FS_TILE)?,
        );
        let buf = gl.create_buffer().ok_or("no buffer")?;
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
            ip,
            tp,
            tiles: std::collections::HashMap::new(),
            tile_bytes: 0,
            frame: 0,
            textures: std::collections::HashMap::new(),
            blacks: std::collections::HashMap::new(),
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
    /// The host uploaded a decoded cutout as a texture (RGBA or R8, top row first, no flip).
    pub fn set_texture(&mut self, index: u32, tex: web_sys::WebGlTexture, black: f32) {
        self.textures.insert(index, tex);
        self.blacks.insert(index, black.clamp(0.0, 0.95));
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
    /// Keep the texture memory under `cap` bytes: the tiles that were not drawn in the last frame go, the longest unused first.
    /// Returns the keys dropped (the core must stop counting them as ready).
    pub fn evict_tiles(&mut self, cap: usize) -> Vec<skyview_core::TileKey> {
        let mut gone = Vec::new();
        if self.tile_bytes <= cap {
            return gone;
        }
        let mut order: Vec<(u64, skyview_core::TileKey)> = self
            .tiles
            .iter()
            .filter(|(_, v)| v.2 < self.frame)
            .map(|(k, v)| (v.2, *k))
            .collect();
        order.sort();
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
        let (gl, t) = (&self.gl, &dl.theme);
        gl.use_program(Some(&self.tp));
        gl.uniform2f(
            gl.get_uniform_location(&self.tp, "u_size").as_ref(),
            dl.w as f32,
            dl.h as f32,
        );
        gl.uniform3f(
            gl.get_uniform_location(&self.tp, "u_tint").as_ref(),
            t.image_tint[0] as f32 / 255.0,
            t.image_tint[1] as f32 / 255.0,
            t.image_tint[2] as f32 / 255.0,
        );
        gl.uniform1i(gl.get_uniform_location(&self.tp, "u_tex").as_ref(), 0);
        let mode = if t.image_ink {
            2.0
        } else if t.image_mono {
            1.0
        } else {
            0.0
        };
        gl.uniform1f(gl.get_uniform_location(&self.tp, "u_mode").as_ref(), mode);
        gl.uniform3f(
            gl.get_uniform_location(&self.tp, "u_paper").as_ref(),
            t.background[0] as f32 / 255.0,
            t.background[1] as f32 / 255.0,
            t.background[2] as f32 / 255.0,
        );
        // the canvas keeps its alpha (it is opaque): only the colour is blended, replacing what is under by the tile's alpha
        gl.blend_func_separate(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA, GL::ZERO, GL::ONE);
        let (lp, lt, la) = (
            gl.get_attrib_location(&self.tp, "p") as u32,
            gl.get_attrib_location(&self.tp, "t") as u32,
            gl.get_attrib_location(&self.tp, "a") as u32,
        );
        for d in &dl.tiles {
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
            gl.uniform1f(
                gl.get_uniform_location(&self.tp, "u_over").as_ref(),
                if d.overlay { 1.0 } else { 0.0 },
            );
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
            gl.uniform1f(
                gl.get_uniform_location(&self.tp, "u_alpha").as_ref(),
                d.alpha as f32,
            );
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
        gl.blend_func(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA);
    }
    pub fn has_texture(&self, index: u32) -> bool {
        self.textures.contains_key(&index)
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

    /// The cutouts, first (under the lines and the stars): each mesh cell is two triangles, the picture's own texture coordinates.
    fn draw_images(&self, dl: &DrawList) {
        if dl.images.is_empty() {
            return;
        }
        let (gl, t) = (&self.gl, &dl.theme);
        gl.use_program(Some(&self.ip));
        gl.uniform2f(
            gl.get_uniform_location(&self.ip, "u_size").as_ref(),
            dl.w as f32,
            dl.h as f32,
        );
        gl.uniform3f(
            gl.get_uniform_location(&self.ip, "u_tint").as_ref(),
            t.image_tint[0] as f32 / 255.0,
            t.image_tint[1] as f32 / 255.0,
            t.image_tint[2] as f32 / 255.0,
        );
        gl.uniform1i(gl.get_uniform_location(&self.ip, "u_tex").as_ref(), 0);
        // the screen blend: the picture adds light, black adds nothing
        gl.uniform1f(
            gl.get_uniform_location(&self.ip, "u_ink").as_ref(),
            if t.image_ink { 1.0 } else { 0.0 },
        );
        gl.blend_func(
            if t.image_ink { GL::ZERO } else { GL::ONE },
            GL::ONE_MINUS_SRC_COLOR,
        );
        let (lp, lt) = (
            gl.get_attrib_location(&self.ip, "p") as u32,
            gl.get_attrib_location(&self.ip, "t") as u32,
        );
        for d in &dl.images {
            let Some(tex) = self.textures.get(&d.index) else {
                continue;
            };
            let n = d.n as usize;
            let mut v: Vec<f32> = Vec::with_capacity(n * n * 24);
            for j in 0..n {
                for i in 0..n {
                    let at = |a: usize, b: usize| {
                        let p = d.pts[b * (n + 1) + a];
                        [
                            p[0] as f32,
                            p[1] as f32,
                            a as f32 / n as f32,
                            b as f32 / n as f32,
                        ]
                    };
                    let (q0, q1, q2, q3) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                    for q in [q0, q1, q2, q0, q2, q3] {
                        v.extend(q);
                    }
                }
            }
            gl.active_texture(GL::TEXTURE0);
            gl.bind_texture(GL::TEXTURE_2D, Some(tex));
            gl.uniform1f(
                gl.get_uniform_location(&self.ip, "u_black").as_ref(),
                self.blacks.get(&d.index).copied().unwrap_or(0.0),
            );
            gl.uniform3f(
                gl.get_uniform_location(&self.ip, "u_adj").as_ref(),
                d.alpha as f32,
                d.contrast as f32,
                d.brightness as f32,
            );
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.buf));
            gl.buffer_data_with_array_buffer_view(
                GL::ARRAY_BUFFER,
                &js_sys::Float32Array::from(v.as_slice()),
                GL::STREAM_DRAW,
            );
            gl.enable_vertex_attrib_array(lp);
            gl.vertex_attrib_pointer_with_i32(lp, 2, GL::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(lt);
            gl.vertex_attrib_pointer_with_i32(lt, 2, GL::FLOAT, false, 16, 8);
            gl.draw_arrays(GL::TRIANGLES, 0, (n * n * 6) as i32);
            gl.disable_vertex_attrib_array(lt);
        }
        gl.blend_func(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA);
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
        self.draw_images(dl);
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
            c.set_fill_style_str(&rgb(t.body));
            c.begin_path();
            let _ = c.arc(b.x, b.y, b.r, 0.0, std::f64::consts::TAU);
            c.fill();
            if b.phase < 0.999 {
                c.set_fill_style_str(&format!(
                    "rgba({},{},{},0.85)",
                    t.background[0], t.background[1], t.background[2]
                ));
                c.begin_path();
                let _ = c.arc(
                    b.x + b.r * (1.0 - b.phase) * 1.6,
                    b.y,
                    b.r,
                    0.0,
                    std::f64::consts::TAU,
                );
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
            let _ = c.ellipse(o.x, o.y, o.rx, o.ry, o.rot, 0.0, std::f64::consts::TAU);
            c.stroke();
        }
        for m in &dl.marks {
            let (col, w) = match m.kind {
                MarkKind::User => (t.user_object, 1.6),
                MarkKind::List => (t.list_marker, 1.6),
                MarkKind::Next => (t.list_next, 2.4),
                MarkKind::Path => (t.list_path, 1.0),
                MarkKind::Pick => (t.pick, 1.6),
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
