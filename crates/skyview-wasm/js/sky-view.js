// <sky-view>: the framework-agnostic web wrapper around the wasm SkyView. State in through attributes and properties,
// events out as DOM CustomEvents, an accessible list of labelled objects in the shadow DOM, theme from JSON or CSS custom properties.
import init, { SkyView, coord_parse, coord_format } from './skyview_wasm.js';

const CSS_TOKENS = { background: '--sky-background', star_mono: '--sky-star', constellation_line: '--sky-line', label: '--sky-label', horizon: '--sky-horizon', grid: '--sky-grid', fov: '--sky-fov', crosshair: '--sky-crosshair', selection: '--sky-selection', body: '--sky-body', object: '--sky-object', boundary: '--sky-boundary', meridian: '--sky-meridian', equator: '--sky-equator', ecliptic: '--sky-ecliptic', altaz_grid: '--sky-altaz-grid', ground: '--sky-ground', cardinal: '--sky-cardinal', landscape_tint: '--sky-landscape-tint', image_tint: '--sky-image-tint', user_object: '--sky-user-object', list_marker: '--sky-list-marker', list_next: '--sky-list-next', list_path: '--sky-list-path', pick: '--sky-pick' };
const TEMPLATE = document.createElement('template');
TEMPLATE.innerHTML = `<style>
:host { display: block; position: relative; min-height: 160px; touch-action: none; user-select: none; -webkit-user-select: none; }
.box { position: absolute; inset: 0; }
canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
/* visually hidden (still in the accessibility tree) until a button inside has focus */
ul { position: absolute; left: 0; bottom: 0; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); list-style: none; margin: 0; padding: 0; display: flex; gap: 4px; flex-wrap: wrap; }
:host(:focus-within) ul { width: auto; right: 0; height: auto; max-height: 64px; overflow: auto; clip-path: none; padding: 4px; background: rgba(0,0,0,.6); }
button { font: inherit; }
</style><div class="box" part="canvas-box"></div><ul part="list"></ul>`;

let wasmReady = null;
const hex = (c) => { const m = /^#([0-9a-f]{6})$/i.exec(c) || null; if (m) return c; const r = /rgba?\((\d+)[ ,]+(\d+)[ ,]+(\d+)/.exec(c); return r ? '#' + [r[1], r[2], r[3]].map((v) => (+v).toString(16).padStart(2, '0')).join('') : null; };

export class SkyViewElement extends HTMLElement {
  static wasmUrl = new URL('./skyview_wasm_bg.wasm', import.meta.url);
  static fontUrl = new URL('./DejaVuSansMono.ttf', import.meta.url);
  static observedAttributes = ['theme', 'ra', 'dec', 'fov', 'layers', 'fov-rect', 'mount', 'selected', 'pack', 'density', 'list-label', 'pack-base', 'mount-draggable', 'cardinals'];

  /** the data-source interface: (path) => Promise<ArrayBuffer | Uint8Array>; the default fetches next to `pack-base`. The component never talks to the internet by itself. */
  dataSource = null;
  /** summary of the loaded pack (notice, synthetic, counts, sources) */
  packInfo = null;
  #glCanvas = null; #viewMode = null; #userObjects = null; #obsList = null; #pendingLandscape = null; #panoTex = null; #imgPending = new Set(); #pendingImagery = null;
  #pendingLayers = null; #site = null; #dragMount = -1; #sv = null; #box; #list; #raf = 0; #theme = 'default'; #cssTheme = false; #bodies = []; #labelsKey = '';
  constructor() { super(); this.attachShadow({ mode: 'open' }).append(TEMPLATE.content.cloneNode(true)); this.#box = this.shadowRoot.querySelector('.box'); this.#list = this.shadowRoot.querySelector('ul'); }

  /** Typed coordinates, the same maths as the component's: `await SkyViewElement.coordsReady()` once, then `parseCoord('ra' | 'ra_deg' | 'ra_hours' | 'dec' | 'deg', text)` gives (a bare number up to 24 for `'ra'` is `{ok: false, error: 'ambiguous_unit'}`: say `'ra_hours'` or `'ra_deg'`) `{ok, deg}` or `{ok: false, error, message}` and `formatCoord(kind, deg, decimals)` a string. */
  static coordsReady() { wasmReady ??= init({ module_or_path: SkyViewElement.wasmUrl }); return wasmReady; }
  static parseCoord(kind, text) { return JSON.parse(coord_parse(kind, String(text))); }
  static formatCoord(kind, deg, decimals = 1) { return coord_format(kind, deg, decimals); }

  /** resolves when the wasm is running; tests and hosts await it */
  ready = new Promise((r) => { this._ready = r; });

  async connectedCallback() {
    wasmReady ??= init({ module_or_path: SkyViewElement.wasmUrl });
    await wasmReady;
    try { const f = new FontFace('SkyviewMono', `url(${SkyViewElement.fontUrl})`); await f.load(); document.fonts.add(f); } catch { /* falls back to monospace */ }
    const gl = document.createElement('canvas'), ov = document.createElement('canvas');
    this.#box.append(gl, ov);
    this.#glCanvas = gl;
    this.#sv = new SkyView(gl, ov);
    this.#sv.set_on_event((json) => this.#onEvent(JSON.parse(json)));
    const ro = new ResizeObserver(() => this.#resize()); ro.observe(this);
    this.#resize();
    const o = (e) => { const r = this.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
    this.addEventListener('pointerdown', (e) => {
      if (e.target !== this) return;
      this.setPointerCapture(e.pointerId);
      const [x, y] = o(e), c = this.hasAttribute('mount-draggable') ? this.getState().crosshair : null;
      if (c && Math.hypot(c[0] - x, c[1] - y) <= 28) { this.#dragMount = e.pointerId; return; }
      this.#sv.pointer_down(e.pointerId, x, y, performance.now());
    });
    this.addEventListener('pointermove', (e) => {
      if (this.#dragMount === e.pointerId) { const [ra, dec] = JSON.parse(this.#sv.unproject(...o(e))); this.#sv.set_mount(ra, dec); this.dispatchEvent(new CustomEvent('sky-mount', { detail: { ra_deg: ra, dec_deg: dec } })); return; }
      this.#sv.pointer_move(e.pointerId, ...o(e));
    });
    const up = (e) => { if (this.#dragMount === e.pointerId) { this.#dragMount = -1; return; } this.#sv.pointer_up(e.pointerId, performance.now()); };
    this.addEventListener('pointerup', up); this.addEventListener('pointercancel', (e) => { this.#sv.pointer_cancel(); });
    this.addEventListener('wheel', (e) => { e.preventDefault(); this.#sv.wheel(e.deltaY, ...o(e)); }, { passive: false });
    for (const a of SkyViewElement.observedAttributes) if (this.hasAttribute(a)) this.attributeChangedCallback(a, null, this.getAttribute(a));
    if (this.#bodies.length) this.#sv.set_bodies(JSON.stringify(this.#bodies));
    this.#applyTheme();
    if (this.#site) this.#sv.set_site(...this.#site);
    if (this.#viewMode) this.#sv.set_view_mode(this.#viewMode);
    if (this.#userObjects) this.#sv.set_user_objects(JSON.stringify(this.#userObjects));
    if (this.#obsList) this.#sv.set_list(JSON.stringify(this.#obsList));
    if (this.#pendingImagery) { this.#sv.set_imagery(JSON.stringify(this.#pendingImagery)); this.#pendingImagery = null; }
    if (this.#pendingLandscape) { this.#sv.set_landscape(JSON.stringify(this.#pendingLandscape)); this.#pendingLandscape = null; }
    if (this.#pendingLayers) { this.#sv.merge_layers(JSON.stringify(this.#pendingLayers)); this.#pendingLayers = null; }
    // The frame loop never stops because of one bad frame: an exception is caught, reported once per kind as a `sky-error` event
    // (detail.message) and the next frame is scheduled all the same (security review F3: one object name used to freeze the map).
    const loop = (t) => {
      if (!this.isConnected) return;
      try {
        this.#sv.tick(t);
        if (this.#sv.needs_render()) { this.#sv.render(); this.#syncList(); this.#serveImages(); }
        this.#serveTiles();
      } catch (err) {
        const message = String(err?.message ?? err);
        if (message !== this.#lastLoopError) { this.#lastLoopError = message; this.dispatchEvent(new CustomEvent('sky-error', { detail: { message } })); }
      }
      this.#raf = requestAnimationFrame(loop);
    };
    this.#raf = requestAnimationFrame(loop);
    this._ready(this);
  }
  disconnectedCallback() { cancelAnimationFrame(this.#raf); }

  #resize() { const r = this.getBoundingClientRect(); if (this.#sv && r.width > 0) this.#sv.resize(Math.round(r.width), Math.round(r.height), Math.min(window.devicePixelRatio || 1, 3)); }
  #onEvent(d) {
    const type = d.type; delete d.type;
    // dispatched after the wasm call has returned: a listener may call back into the element (info, search, setView) and the
    // wasm object is still borrowed while it is delivering the event
    queueMicrotask(() => {
      if (type === 'view') this.dispatchEvent(new CustomEvent('sky-view', { detail: d }));
      else if (type === 'pick') this.dispatchEvent(new CustomEvent('sky-pick', { detail: d, bubbles: true, composed: true }));
      else this.dispatchEvent(new CustomEvent(type === 'tap' ? 'sky-tap' : 'sky-longpress', { detail: d, bubbles: true, composed: true }));
    });
  }
  /** The sky background of a decoded picture (0 to 1): the 20th percentile of its red channel on a 48 x 48 copy; the same rule as
   * `black_level` in the core. */
  static blackLevel(bmp) {
    const c = new OffscreenCanvas(48, 48), x = c.getContext('2d', { willReadFrequently: true });
    x.drawImage(bmp, 0, 0, 48, 48);
    const d = x.getImageData(0, 0, 48, 48).data, h = new Array(256).fill(0);
    for (let k = 0; k < d.length; k += 4) h[d[k]]++;
    let n = 0; const want = Math.floor(48 * 48 * 0.2);
    for (let v = 0; v < 256; v++) { n += h[v]; if (n > want) return v / 255; }
    return 1;
  }
  /** The cutouts the last frame wants: decode them here (createImageBitmap, the platform's decoder: no codec in the wasm) and
   * hand the core a texture. The core only does the geometry. */
  #serveImages() {
    for (const i of JSON.parse(this.#sv.image_wanted_json())) {
      if (this.#imgPending.has(i)) continue;
      this.#imgPending.add(i);
      this.#uploadImage(i);
    }
  }
  async #uploadImage(i) {
    try {
      const bytes = this.#sv.image_bytes(i);
      const bmp = await createImageBitmap(new Blob([bytes], { type: 'image/webp' }), { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
      const gl = this.#glCanvas.getContext('webgl2');
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bmp);
      for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
      const black = SkyViewElement.blackLevel(bmp);
      bmp.close();
      this.#sv?.set_image_texture(i, tex, black);
      this.dispatchEvent(new CustomEvent('sky-image', { detail: { index: i } }));
    } catch { /* the picture stays out; a new pack load tries again */ }
  }
  // ---- all-sky tiles (ADR 0016): the host (or the pack) supplies pictures, the core says which. No fetch code here. ----
  #lastLoopError = '';
  #packTiles = false; #surveys = new Map(); #tilePending = new Set(); #tileFailed = new Map(); #tileLast = 0;
  /** Add a survey of HiPS-style tiles: `def` = {id (1..255), order_min, order_max, tile_w}; `source(order, npix)` returns a Promise of
   * an ImageBitmap, a Blob, bytes, or null when the tile does not exist. The host does the fetching (and any cache); a failed tile is
   * not asked for again for 30 s, at most 6 are in flight. The pack's own offline survey is id 0. */
  addSurvey(def, source) { this.#surveys.set(def.id, { def, source }); this.#syncSurveys(); }
  removeSurvey(id) { this.#surveys.delete(id); this.#syncSurveys(); }
  #syncSurveys() {
    if (!this.#sv) return;
    const list = [];
    for (const ps of JSON.parse(this.#sv.pack_surveys())) list.push(ps);
    for (const { def } of this.#surveys.values()) list.push(def);
    this.#sv.set_surveys(JSON.stringify(list));
  }
  #serveTiles() {
    if (!this.#sv || (this.#surveys.size === 0 && !this.#packTiles)) return;
    const now = performance.now();
    if (now - this.#tileLast < 80) return;
    this.#tileLast = now;
    if (this.#tilePending.size >= 6) return;
    for (const [sid, o, n] of JSON.parse(this.#sv.tiles_wanted(24))) {
      const key = `${sid}/${o}/${n}`;
      if (this.#tilePending.has(key) || (this.#tileFailed.get(key) ?? 0) > now) continue;
      if (this.#tilePending.size >= 6) break;
      this.#tilePending.add(key);
      this.#uploadTile(sid, o, n, key);
    }
  }
  async #uploadTile(sid, o, n, key) {
    try {
      let src;
      if (sid === 0 || sid === 2) { const b = this.#sv.pack_tile(sid, o, n); src = b.length ? b : null; }
      else src = await this.#surveys.get(sid)?.source(o, n);
      if (!src) { this.#sv?.set_tile_absent(sid, o, n); return; }
      const bmp = src instanceof ImageBitmap ? src : await createImageBitmap(src instanceof Blob ? src : new Blob([src]), { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
      const gl = this.#glCanvas.getContext('webgl2');
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bmp);
      gl.generateMipmap(gl.TEXTURE_2D);
      for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
      const [w, h] = [bmp.width, bmp.height];
      bmp.close?.();
      this.#sv?.set_tile_texture(sid, o, n, tex, w, h);
    } catch { this.#tileFailed.set(key, performance.now() + 30000); }
    finally { this.#tilePending.delete(key); }
  }
  /** Tile counts and the texture memory in use: {ready, fading, memory_bytes, drawn}. */
  get tileStats() { return this.#sv ? JSON.parse(this.#sv.tile_stats()) : null; }
  #syncList() {
    const L = JSON.parse(this.#sv.labels_json());
    const key = L.map((l) => l.id).join();
    if (key === this.#labelsKey) return;
    this.#labelsKey = key;
    this.#list.replaceChildren(...L.map((l) => { const li = document.createElement('li'), b = document.createElement('button'); b.textContent = l.text; b.dataset.id = l.id; b.onclick = () => this.#sv.pick_id(l.id); li.append(b); return li; }));
    this.#list.setAttribute('aria-label', this.getAttribute('list-label') ?? '');
    this.#list.setAttribute('role', 'list');
  }
  #applyTheme() {
    if (!this.#sv) return;
    let t = this.#theme;
    if (this.#cssTheme) {
      const cs = getComputedStyle(this), o = { extends: typeof t === 'string' ? t : t.extends ?? 'default' };
      for (const [k, v] of Object.entries(CSS_TOKENS)) { const c = hex(cs.getPropertyValue(v).trim()); if (c) o[k] = c; }
      const ff = cs.getPropertyValue('--sky-font-family').trim(); if (ff) o.font_family = ff;
      const fs = parseFloat(cs.getPropertyValue('--sky-font-size')); if (fs) o.font_px = fs;
      const d = parseFloat(cs.getPropertyValue('--sky-density')); if (d) o.density = d;
      t = typeof t === 'object' ? { ...t, ...o } : o;
    }
    if (this.hasAttribute('density')) t = typeof t === 'string' ? { extends: t, density: +this.getAttribute('density') } : { ...t, density: +this.getAttribute('density') };
    this.#sv.set_theme(typeof t === 'string' ? t : JSON.stringify(t));
  }

  attributeChangedCallback(name, _old, v) {
    const sv = this.#sv; const n = (s) => s.split(',').map(Number);
    if (name === 'theme') { this.#cssTheme = false; if (v === 'css') { this.#cssTheme = true; this.#theme = 'default'; } else this.#theme = v?.trim().startsWith('{') ? JSON.parse(v) : v; this.#applyTheme(); }
    else if (name === 'density') this.#applyTheme();
    if (!sv) return;
    if (name === 'ra' || name === 'dec' || name === 'fov') this.#setViewFromAttrs();
    else if (name === 'layers') sv.set_layers(v ?? '{}');
    else if (name === 'cardinals' && v) sv.set_cardinals(v.trim().startsWith('[') ? v : JSON.stringify(v.split(',').map((x) => x.trim())));
    else if (name === 'fov-rect') { const [w, h, r] = n(v); sv.set_fov_rect(w, h, r ?? 0); }
    else if (name === 'mount') { if (v) { const [a, d] = n(v); sv.set_mount(a, d); } else sv.clear_mount(); }
    else if (name === 'selected') sv.set_selected(v === null ? -1 : +v);
    else if (name === 'pack-base' && v) this.#loadPack(v);
    else if (name === 'pack' && v) fetch(v).then((r) => r.arrayBuffer()).then((b) => sv.load_pack(new Uint8Array(b)));
  }
  async #loadPack(base) {
    const sv = this.#sv, root = new URL(base.endsWith('/') ? base : base + '/', document.baseURI);
    const get = async (p) => { const b = this.dataSource ? await this.dataSource(p) : await fetch(new URL(p, root)).then((r) => { if (!r.ok) throw new Error(`${p}: ${r.status}`); return r.arrayBuffer(); }); return new Uint8Array(b); };
    try {
      const req = JSON.parse(sv.pack_manifest(await get('manifest.json')));
      // the picture file is optional in the manifest but loaded by default (attribute no-images: leave it out)
      await Promise.all(req.filter((r) => !r.optional || (r.role === 'images' && !this.hasAttribute('no-images'))).map(async (r) => sv.pack_file(r.path, await get(r.path))));
      this.packInfo = JSON.parse(sv.pack_finish());
      this.dispatchEvent(new CustomEvent('sky-pack', { detail: this.packInfo }));
      // the offline all-sky tiles come after the first frame, coarse file first (manifest order); the picture never waits for them
      const tl = req.filter((r) => r.optional && r.role === 'tiles' && !this.hasAttribute('no-images'));
      if (tl.length) {
        await new Promise((res) => requestAnimationFrame(() => requestAnimationFrame(res)));
        this.#packTiles = true;
        for (const r of tl) {
          try { sv.pack_file(r.path, await get(r.path)); this.#syncSurveys(); } catch { /* a missing detail file leaves the coarser tiles */ }
        }
        this.dispatchEvent(new CustomEvent('sky-tiles', { detail: { files: tl.length } }));
      }
    } catch (err) { this.dispatchEvent(new CustomEvent('sky-pack-error', { detail: { message: String(err) } })); }
  }
  /** The layer state, every id with its boolean and `mag_limit` (number or null = automatic). Assigning merges the given ids on top
   * of the current state (partial update, no re-creation; unknown ids are ignored). The component never changes layers by itself,
   * so there is no 'layers-changed' event: the host that sets them knows. */
  get layers() { return this.#sv ? JSON.parse(this.#sv.layers_json()) : {}; }
  set layers(o) { if (this.#sv) this.#sv.merge_layers(JSON.stringify(o)); else this.#pendingLayers = { ...this.#pendingLayers, ...o }; }
  /** The landscape controls: {north_offset_deg, level_deg, tilt_deg, tilt_az_deg, opacity, brightness, pano}. Assigning merges (unknown keys
   * ignored, numbers clamped); an invalid `pano` throws and changes nothing. `pano` is set by `setLandscapeImage`, not by hand. */
  get landscape() { return this.#sv ? JSON.parse(this.#sv.landscape_json()) : { ...this.#pendingLandscape }; }
  set landscape(o) { if (this.#sv) this.#sv.set_landscape(JSON.stringify(o)); else this.#pendingLandscape = { ...this.#pendingLandscape, ...o }; }
  /** Use a decoded equirectangular picture (an ImageBitmap from createImageBitmap, made with premultiplyAlpha 'none', or any
   * TexImageSource) as the landscape. The component keeps only the GPU texture: it never fetches, stores or sends the picture.
   * `vspanDeg`: the altitude the picture's height covers (180 for a 2:1 full sphere). Throws a RangeError for a picture over 8192 x 4096
   * or narrower than tall. A picture wider than the GPU's limit is scaled down to it first. */
  async setLandscapeImage(img, { vspanDeg = 180 } = {}) {
    await this.ready;
    const sv = this.#sv, gl = this.#glCanvas.getContext('webgl2');
    let w = img.width, h = img.height, src = img;
    if (w > 8192 || h > 4096) throw new RangeError('landscape picture over 8192 x 4096');
    if (w < h) throw new RangeError('landscape picture narrower than tall');
    const max = gl.getParameter(gl.MAX_TEXTURE_SIZE);
    if (w > max) { const k = max / w; w = max; h = Math.max(1, Math.round(h * k)); const c = document.createElement('canvas'); c.width = w; c.height = h; c.getContext('2d').drawImage(img, 0, 0, w, h); src = c; }
    sv.set_landscape(JSON.stringify({ pano: { w, h, vspan_deg: vspanDeg } })); // validates first: an invalid one throws before any upload
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, src);
    gl.generateMipmap(gl.TEXTURE_2D);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.REPEAT], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    sv.set_landscape_texture(tex);
    if (this.#panoTex) gl.deleteTexture(this.#panoTex);
    this.#panoTex = tex;
    this.dispatchEvent(new CustomEvent('sky-landscape', { detail: { w, h, vspan_deg: vspanDeg } }));
  }
  /** back to the procedural landscape (the texture is released) */
  clearLandscapeImage() { this.#sv?.set_landscape(JSON.stringify({ pano: null })); this.#sv?.set_landscape_texture(undefined); if (this.#panoTex) { this.#glCanvas.getContext('webgl2').deleteTexture(this.#panoTex); this.#panoTex = null; } this.dispatchEvent(new CustomEvent('sky-landscape', { detail: null })); }
  /** The imagery controls: {opacity 0..1, brightness -1..1, contrast 0..4, framing_only}. Assigning merges (unknown keys ignored). */
  get imagery() { return this.#sv ? JSON.parse(this.#sv.imagery_json()) : { ...this.#pendingImagery }; }
  set imagery(o) { if (this.#sv) this.#sv.set_imagery(JSON.stringify(o)); else this.#pendingImagery = { ...this.#pendingImagery, ...o }; }
  /** The pictures: how many the pack holds, which have a texture, which the last frame drew (with their alpha) */
  get images() { const sv = this.#sv; if (!sv) return { total: 0, ready: [], drawn: [] }; const total = sv.image_count(); const drawn = this.getState().images ?? []; return { total, ready: Array.from({ length: total }, (_, i) => i).filter((i) => sv.image_ready(i)), drawn }; }
  /** the picture under a point of the view, {index, name, x, y} (pixel in the picture) or null */
  imageAt(x, y) { return this.#sv ? JSON.parse(this.#sv.image_at(x, y)) : null; }
  /** the layer catalogue: [{id, default, group, later, doc}] */
  get layerDefs() { return this.#sv ? JSON.parse(this.#sv.layer_defs_json()) : []; }
  /** the centre and size of the view now */
  getView() { return JSON.parse(this.#sv.view_json()); }
  /** search by name or identifier: [{id, kind, matched, label, ra_deg, dec_deg}] */
  search(q, limit = 12) { return this.#sv ? JSON.parse(this.#sv.search(q, limit)) : []; }
  /** the info of a star, object or constellation id (null if unknown) */
  info(id) { return this.#sv ? JSON.parse(this.#sv.info(id)) : null; }
  /** site for the horizon: latitude and local sidereal time, degrees */
  /** 'horizon' (the zenith is up, the ground stays level; a drag turns the azimuth and changes the altitude) or 'sky' (the chart, north up; the default). The same place stays in view. A horizon view needs setSite. */
  get viewMode() { return this.#sv ? this.#sv.view_mode() : (this.#viewMode ?? 'sky'); }
  set viewMode(m) { this.#viewMode = m; if (this.#sv) this.#sv.set_view_mode(m); }
  /** look at an altitude and azimuth (degrees) of the site */
  /** The host's own objects, replacing the previous ones: [{id: 'user:..', name, ra_deg, dec_deg, kind?, size_arcmin?, mag?, note?}] (J2000). Throws on a bad one. */
  setUserObjects(list) { this.#userObjects = list; this.#sv?.set_user_objects(JSON.stringify(list)); }
  /** The observation list: {ids: ['user:..', 'dso:M 31', ...], path?: boolean, next?: index}. */
  setList(list) { this.#obsList = list; this.#sv?.set_list(JSON.stringify(list)); }
  /** Pick-a-point mode: a tap fires 'sky-pick' ({ra_deg, dec_deg, ra_date_deg, dec_date_deg, x, y}) and shows a preview crosshair. */
  setPickMode(on) { this.#sv?.set_pick_mode(!!on); this.toggleAttribute('picking', !!on); }
  /** Epoch of the of-date coordinates as a Julian date (default: now). */
  setEpochJd(jd) { this.#sv?.set_epoch_jd(jd); }
  selectHostId(hid) { return this.#sv ? this.#sv.select_host_id(hid) : false; }
  hostPosition(hid) { return this.#sv ? JSON.parse(this.#sv.host_position(hid)) : null; }
  precess(raDeg, decDeg, toDate = true) { return this.#sv ? JSON.parse(this.#sv.precess(raDeg, decDeg, toDate)) : null; }
  setViewAltAz(altDeg, azDeg, fovDeg) { this.#sv.set_view_altaz(altDeg, azDeg, fovDeg); }
  setSite(latDeg, lstDeg) { this.#site = [latDeg, lstDeg]; this.#sv?.set_site(latDeg, lstDeg); }
  #setViewFromAttrs() { const g = (a, d) => (this.hasAttribute(a) ? +this.getAttribute(a) : d); this.#sv.set_view(g('ra', 60), g('dec', 20), g('fov', 60)); }

  // properties (typed in sky-view.d.ts)
  get theme() { return this.#theme; }
  set theme(t) { this.#cssTheme = false; this.#theme = t; this.#applyTheme(); }
  /** re-read the --sky-* custom properties (call after the host's own theme class changed) */
  refreshCssTheme() { this.#cssTheme = true; this.#applyTheme(); }
  set bodies(b) { this.#bodies = b; this.#sv?.set_bodies(JSON.stringify(b)); }
  setView(ra, dec, fov) { this.#sv.set_view(ra, dec, fov); }
  get fovDeg() { return this.#sv.fov_deg(); }
  /** what is drawn, parsed (the state export) */
  getState() { return JSON.parse(this.#sv.draw_list_json()); }
  get wasm() { return this.#sv; }
}
if (!customElements.get('sky-view')) customElements.define('sky-view', SkyViewElement);
