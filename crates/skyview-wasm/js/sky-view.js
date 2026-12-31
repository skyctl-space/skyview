// <sky-view>: the framework-agnostic web wrapper around the wasm SkyView. State in through attributes and properties,
// events out as DOM CustomEvents, an accessible list of labelled objects in the shadow DOM, theme from JSON or CSS custom properties.
import init, { SkyView, coord_parse, coord_format, eph_bodies, eph_lst, scrub_offset, scrub_position } from './skyview_wasm.js';

const CSS_TOKENS = { background: '--sky-background', star_mono: '--sky-star', constellation_line: '--sky-line', label: '--sky-label', horizon: '--sky-horizon', grid: '--sky-grid', fov: '--sky-fov', crosshair: '--sky-crosshair', selection: '--sky-selection', body: '--sky-body', object: '--sky-object', boundary: '--sky-boundary', meridian: '--sky-meridian', equator: '--sky-equator', ecliptic: '--sky-ecliptic', altaz_grid: '--sky-altaz-grid', ground: '--sky-ground', cardinal: '--sky-cardinal', landscape_tint: '--sky-landscape-tint', image_tint: '--sky-image-tint', user_object: '--sky-user-object', list_marker: '--sky-list-marker', list_next: '--sky-list-next', list_path: '--sky-list-path', pick: '--sky-pick', satellite: '--sky-satellite', comet: '--sky-comet', marker_planned: '--sky-marker-planned', marker_running: '--sky-marker-running', marker_done: '--sky-marker-done', marker_skipped: '--sky-marker-skipped' };
/** The field (degrees) under which the deep star pack (attribute pack-deep) is read. */
const DEEP_FOV_DEG = 3;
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

/** a time given as a Date, a number of milliseconds since 1970 or an ISO string, in milliseconds; a bad one throws */
function toMs(t) {
  const ms = t instanceof Date ? t.getTime() : typeof t === 'number' ? t : typeof t === 'string' ? Date.parse(t) : NaN;
  if (!Number.isFinite(ms)) throw new RangeError('time must be a Date, a number of milliseconds or an ISO date string');
  return ms;
}

export // the detail watchdog's numbers (issue #87's design; still to be measured on a throttled Chromium and on Safari over plain HTTP)
const SLOW_FRAME_MS = 45, SLOW_FRAMES = 40, UP_AFTER_MS = 5000, FINEST_TILE_ORDER_LOWERED = 6;
const DETAIL_CAPS = [0, 2, 1.5, 1];   // 0: no cap of its own
class SkyViewElement extends HTMLElement {
  static wasmUrl = new URL('./skyview_wasm_bg.wasm', import.meta.url);
  static fontUrl = new URL('./DejaVuSansMono.ttf', import.meta.url);
  /** the pictures of the Moon and the planets; without the file they are plain discs */
  static bodiesUrl = new URL('./bodies.webp', import.meta.url);
  static observedAttributes = ['theme', 'ra', 'dec', 'fov', 'layers', 'fov-rect', 'mount', 'selected', 'pack', 'density', 'list-label', 'pack-base', 'pack-deep', 'mount-draggable', 'frame', 'frame-draggable', 'cardinals', 'time', 'live', 'place', 'max-fps', 'idle-fps', 'gesture-fps', 'pixel-ratio', 'detail'];

  /** the data-source interface: (path) => Promise<ArrayBuffer | Uint8Array>; the default fetches next to `pack-base`. The component never talks to the internet by itself. */
  dataSource = null;
  /** summary of the loaded pack (notice, synthetic, counts, sources) */
  packInfo = null;
  /** The pack index the host trusts (docs/pack-index.md): an object or its text. When set BEFORE `pack-base` loads, only a manifest the index lists is accepted. */
  packIndex = null;
  /** The pack version already installed, `YYYY.M.N`, and whether an older one may replace it (the person asked for it by name). */
  packInstalledVersion = '';
  packAllowOlder = false;
  #bodyPictures = null; #bodyTint = '';
  #glCanvas = null; #viewMode = null; #userObjects = null; #obsList = null; #pendingLandscape = null; #panoTex = null;
  #pendingLayers = null; #markers = null; #moonNames = null; #satellites = null; #comets = null; #showAllSats = false; #site = null; #dragMount = -1; #dragFrame = null; #fovRect = [1.0, 0.6]; #frame = null; #mount = null; #sv = null; #box; #list; #raf = 0; #theme = 'default'; #cssTheme = false; #bodies = []; #labelsKey = '';
  constructor() { super(); this.attachShadow({ mode: 'open' }).append(TEMPLATE.content.cloneNode(true)); this.#box = this.shadowRoot.querySelector('.box'); this.#list = this.shadowRoot.querySelector('ul'); }

  /** Typed coordinates, the same maths as the component's: `await SkyViewElement.coordsReady()` once, then `parseCoord('ra' | 'ra_deg' | 'ra_hours' | 'dec' | 'deg', text)` gives (a bare number up to 24 for `'ra'` is `{ok: false, error: 'ambiguous_unit'}`: say `'ra_hours'` or `'ra_deg'`) `{ok, deg}` or `{ok: false, error, message}` and `formatCoord(kind, deg, decimals)` a string. */
  static coordsReady() { wasmReady ??= init({ module_or_path: SkyViewElement.wasmUrl }); return wasmReady; }
  static parseCoord(kind, text) { return JSON.parse(coord_parse(kind, String(text))); }
  static formatCoord(kind, deg, decimals = 1) { return coord_format(kind, deg, decimals); }

  /** The Sun, Moon and planets the component computes (`await SkyViewElement.coordsReady()` first): `bodiesAt(time, {lat_deg, lon_deg}?)` gives `[{id, name, kind, ra_deg, dec_deg, size_deg, phase, limb_deg?}]` (J2000; the Moon is topocentric when a place is given). `time` is a Date, a number of milliseconds or an ISO string. Accuracy: docs/ephemeris.md. */
  static bodiesAt(time, place = null) { const p = place && Number.isFinite(place.lat_deg) && Number.isFinite(place.lon_deg) ? place : null; return JSON.parse(eph_bodies(toMs(time), p ? p.lat_deg : NaN, p ? p.lon_deg : 0)); }
  /** The apparent local sidereal time in degrees for a time and an east longitude in degrees (`coordsReady()` first). */
  static siderealDeg(time, lonEastDeg) { return eph_lst(toMs(time), +lonEastDeg); }
  /** The time slider's maths (`coordsReady()` first): `scrubOffset(pos)` is the offset in seconds (negative is the past) for a track position from -1 to 1, and `scrubPosition(seconds)` the position for an offset. The track reaches 3 days each side; the middle is fine (a minute), the ends coarse (an hour). */
  static scrubOffset(pos) { return scrub_offset(+pos); }
  static scrubPosition(offsetSeconds) { return scrub_position(+offsetSeconds); }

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
    // the fingers (or the mouse button) on the map: while there are some, pointer events do the pinch
    const held = new Set();
    let wheelAt = -1e9;   // the last wheel (ms)
    this.addEventListener('pointerdown', (e) => {
      if (e.target !== this) return;
      held.add(e.pointerId);
      this.setPointerCapture(e.pointerId);
      const [x, y] = o(e), c = this.hasAttribute('mount-draggable') ? this.getState().crosshair : null;
      if (c && Math.hypot(c[0] - x, c[1] - y) <= 28) { this.#dragMount = e.pointerId; return; }
      if (this.hasAttribute('frame-draggable') && this.#frameHit(x, y)) {
        const [ra, dec] = JSON.parse(this.#sv.unproject(x, y)), at = this.frameCentre;
        this.#dragFrame = { id: e.pointerId, ra, dec, from: at }; return;
      }
      this.#sv.pointer_down(e.pointerId, x, y, performance.now());
    });
    this.addEventListener('pointermove', (e) => {
      if (this.#dragFrame?.id === e.pointerId) {
        // the frame keeps the place the finger took it by: it moves by what the finger moved on the sky, not to the finger
        const d = this.#dragFrame, [ra, dec] = JSON.parse(this.#sv.unproject(...o(e)));
        let dra = ra - d.ra; if (dra > 180) dra -= 360; else if (dra < -180) dra += 360;
        this.#placeFrame((d.from.ra_deg + dra + 360) % 360, Math.max(-90, Math.min(90, d.from.dec_deg + dec - d.dec)), 'drag'); return;
      }
      if (this.#dragMount === e.pointerId) { const [ra, dec] = JSON.parse(this.#sv.unproject(...o(e))); this.#mount = [ra, dec]; this.#sv.set_mount(ra, dec); this.dispatchEvent(new CustomEvent('sky-mount', { detail: { ra_deg: ra, dec_deg: dec } })); return; }
      this.#sv.pointer_move(e.pointerId, ...o(e));
    });
    const up = (e) => { held.delete(e.pointerId); if (this.#dragMount === e.pointerId) { this.#dragMount = -1; return; } if (this.#dragFrame?.id === e.pointerId) { this.#dragFrame = null; return; } this.#sv.pointer_up(e.pointerId, performance.now()); };
    this.addEventListener('pointerup', up); this.addEventListener('pointercancel', (e) => { held.clear(); this.#dragFrame = null; this.#sv.pointer_cancel(); });
    // Safari on a Mac says a trackpad pinch with its own gesture events (other browsers send a wheel event with Ctrl): without
    // this the pinch magnified the whole page instead of the sky. `scale` is the pinch since it began.
    let pinched = 1;
    this.addEventListener('gesturestart', (e) => { e.preventDefault(); pinched = e.scale || 1; });
    this.addEventListener('gesturechange', (e) => {
      e.preventDefault();
      const by = e.scale / pinched; pinched = e.scale;
      // the core zooms by exp(-delta * 0.0015) for a wheel: the delta that gives this factor
      if (held.size === 0 && by > 0 && Number.isFinite(by)) this.#sv.wheel(-Math.log(by) / 0.0015, ...o(e));
    });
    this.addEventListener('gestureend', (e) => e.preventDefault());
    this.addEventListener('wheel', (e) => { e.preventDefault(); wheelAt = performance.now(); this.#sv.wheel(e.deltaY, ...o(e)); }, { passive: false });
    for (const a of SkyViewElement.observedAttributes) if (this.hasAttribute(a)) this.attributeChangedCallback(a, null, this.getAttribute(a));
    if (this.#hostBodies) { try { this.#sv.set_bodies(JSON.stringify(this.#bodies)); } catch (e) { this.#bodies = []; this.#hostBodies = false; console.warn('<sky-view> bodies dropped:', e?.message ?? e); } }
    for (const a of this.#looks.values()) this.#sv.set_survey_look(...a);
    this.#looks.clear();
    this.#applyTheme();
    if (this.#site) { try { this.#sv.set_site(...this.#site); } catch (e) { this.#site = null; console.warn('<sky-view> setSite dropped:', e?.message ?? e); } }
    if (this.#satellites) { try { this.#sv.set_satellites(this.#satellites); } catch (e) { this.#satellites = null; console.warn('<sky-view> setSatellites dropped:', e?.message ?? e); } }
    if (this.#comets) { try { this.#sv.set_comets(this.#comets); } catch (e) { this.#comets = null; console.warn('<sky-view> setComets dropped:', e?.message ?? e); } }
    if (this.#moonNames) { try { this.#sv.set_moon_names(JSON.stringify(this.#moonNames)); } catch (e) { this.#moonNames = null; console.warn('<sky-view> moonNames dropped:', e?.message ?? e); } }
    if (this.#showAllSats) this.#sv.set_satellite_show_all(true);
    this.#recompute();
    if (this.#timeMs !== null) this.#emitTime();
    if (this.#live) this.#startLive();
    // what was handed in before the element was connected could not be checked then: a bad one is dropped with a warning, it never
    // stops the rest (and `ready` still resolves)
    if (this.#userObjects) { try { this.#sv.set_user_objects(JSON.stringify(this.#userObjects)); } catch (e) { this.#userObjects = null; console.warn('<sky-view> setUserObjects dropped:', e?.message ?? e); } }
    if (this.#obsList) { try { this.#sv.set_list(JSON.stringify(this.#obsList)); } catch (e) { this.#obsList = null; console.warn('<sky-view> setList dropped:', e?.message ?? e); } }
    if (this.#markers) { try { this.#sv.set_markers(JSON.stringify(this.#markers)); } catch (e) { this.#markers = null; console.warn('<sky-view> setMarkers dropped:', e?.message ?? e); } }
    if (this.#pendingLandscape) { this.#sv.set_landscape(JSON.stringify(this.#pendingLandscape)); this.#pendingLandscape = null; }
    if (this.#pendingLayers) { this.#sv.merge_layers(JSON.stringify(this.#pendingLayers)); this.#pendingLayers = null; }
    // The frame loop never stops because of one bad frame: an exception is caught, reported once per kind as a `sky-error` event
    // (detail.message) and the next frame is scheduled all the same (security review F3: one object name used to freeze the map).
    // The host's knobs for a slow device (all optional; without them every beat ticks and draws, as before): `max-fps` caps the beats
    // that draw while the view moves, `gesture-fps` caps them while a finger, the mouse or the wheel is on the map (it falls back to
    // `max-fps`), `idle-fps` caps the beats that only look whether anything changed once nothing has been drawn for a beat.
    let last = -1e9, lastDrew = true, prevBeat = -1, prevDrewBeat = false;
    const loop = (t) => {
      if (!this.isConnected) return;
      try {
        const gesturing = held.size > 0 || t - wheelAt < 200;
        this.#watchFrames(t, prevBeat, prevDrewBeat, gesturing);
        const fps = gesturing ? (this.#fps.gesture || this.#fps.max) : lastDrew ? this.#fps.max : this.#fps.idle;
        if (!fps || t - last >= 1000 / fps - 4) {
          last = t;
          this.#sv.tick(t);
          lastDrew = this.#sv.needs_render();
          if (lastDrew) { this.#sv.render(); this.#syncList(); }
          prevDrewBeat = lastDrew;
        } else prevDrewBeat = false;
        prevBeat = t;
        this.#serveTiles();
      } catch (err) {
        const message = String(err?.message ?? err);
        if (message !== this.#lastLoopError) { this.#lastLoopError = message; this.dispatchEvent(new CustomEvent('sky-error', { detail: { message } })); }
      }
      this.#raf = requestAnimationFrame(loop);
    };
    this.#raf = requestAnimationFrame(loop);
    this.#loadBodyPictures();
    this._ready(this);
  }
  async #loadBodyPictures() {
    try {
      const r = await fetch(SkyViewElement.bodiesUrl);
      if (!r.ok) return;
      this.#bodyPictures = await createImageBitmap(await r.blob());
      this.#bodyTint = '';
      this.#tintBodies();
    } catch { /* plain discs */ }
  }
  /** The pictures in the theme's colours, handed to the renderer: a mono theme (night) shows their grey times its tint, so red stays red. */
  #tintBodies() {
    const img = this.#bodyPictures;
    if (!img || !this.#sv) return;
    const { image_mono: mono, image_tint: tint } = JSON.parse(this.#sv.theme_json());
    const key = mono ? tint.join() : 'colour';
    if (key === this.#bodyTint) return;
    this.#bodyTint = key;
    const c = document.createElement('canvas'); c.width = img.width; c.height = img.height;
    const x = c.getContext('2d', { willReadFrequently: mono });
    x.drawImage(img, 0, 0);
    if (mono) {
      const d = x.getImageData(0, 0, c.width, c.height), p = d.data;
      for (let i = 0; i < p.length; i += 4) {
        const l = (p[i] * 0.299 + p[i + 1] * 0.587 + p[i + 2] * 0.114) / 255;
        p[i] = l * tint[0]; p[i + 1] = l * tint[1]; p[i + 2] = l * tint[2];
      }
      x.putImageData(d, 0, 0);
    }
    this.#sv.set_body_atlas(c);
  }
  disconnectedCallback() { cancelAnimationFrame(this.#raf); clearInterval(this.#liveTimer); this.#liveTimer = 0; }

  /** the host's knobs: frames a second (0: no cap) and the pixel ratio cap (0: none beyond 3) */
  #fps = { max: 0, idle: 0, gesture: 0 }; #pixelRatio = 0;
  #resize() { const r = this.getBoundingClientRect(); if (this.#sv && r.width > 0) this.#sv.resize(Math.round(r.width), Math.round(r.height), this.#ratio(DETAIL_CAPS[this.#detail.level])); }
  /** the pixel ratio in use: the device's (at most 3), the host's `pixel-ratio` cap and the detail watchdog's cap, whichever is lowest */
  #ratio(cap) { return Math.min(window.devicePixelRatio || 1, 3, this.#pixelRatio || 3, cap || 3); }

  // ---- the detail watchdog (issue #87): when the map is slow for a while it draws less finely, and says so ----
  // 40 beats in a row that drew and took more than 45 ms each (an animation frame after one that drew, so a host's `max-fps` cap, which skips beats,
  // is not read as a slow device) lower the render resolution one step (the device's ratio, then 2, 1.5, 1: a step that would not lower it is skipped) and,
  // from the first step on, leave the finest pack tiles (order 7 and up) unrequested: never what is drawn (objects, labels, layers), only how finely.
  // After 5 s with no slow beat the map steps back up one level; if it falls again within 10 s the wait doubles (up to 80 s). `detail="off"` never
  // adapts, `detail="low"` starts at the lowest level and stays. `sky-detail` tells the host each change.
  #detail = { level: 0, slow: 0, lastSlowAt: 0, upAfter: UP_AFTER_MS, steppedUpAt: -1e9 };
  #detailMode = 'auto';
  #watchFrames(t, prevBeat, prevDrewBeat, gesturing) {
    const d = this.#detail;
    if (this.#detailMode !== 'auto' || !this.#sv) return;
    if (prevBeat >= 0 && prevDrewBeat && t - prevBeat > SLOW_FRAME_MS && t - prevBeat < 2000) {
      d.lastSlowAt = t;
      if (++d.slow >= SLOW_FRAMES) { d.slow = 0; this.#stepDetail(+1, t); }
    } else if (prevBeat >= 0 && prevDrewBeat) d.slow = 0;
    else if (!prevDrewBeat) d.slow = 0;
    if (d.level > 0 && !gesturing && t - d.lastSlowAt >= d.upAfter) { d.lastSlowAt = t; this.#stepDetail(-1, t); }
  }
  #stepDetail(dir, t) {
    const d = this.#detail, from = d.level;
    let to = from;
    if (dir > 0) {
      const now = this.#ratio(DETAIL_CAPS[from]);
      for (let i = from + 1; i < DETAIL_CAPS.length; i++) if (this.#ratio(DETAIL_CAPS[i]) < now) { to = i; break; }
      // a step that changes nothing about the resolution is still a step for the effects: the first one turns them off
      if (to === from && from === 0) to = 1;
      if (t - d.steppedUpAt < 10000) d.upAfter = Math.min(d.upAfter * 2, UP_AFTER_MS * 16);
    } else {
      to = from - 1;
      d.steppedUpAt = t;
    }
    if (to === from) return;
    this.#setDetailLevel(to, dir > 0 ? 'slow' : 'recovered');
  }
  #setDetailLevel(level, reason) {
    this.#detail.level = level;
    this.#resize();
    this.dispatchEvent(new CustomEvent('sky-detail', { detail: this.detailState(reason) }));
  }
  /** What the map is drawing at: `level` (0 full), the `pixel_ratio` in use, whether the finest tiles are left out and whether it is lowered at all. */
  detailState(reason = 'state') { const l = this.#detail.level; return { level: l, pixel_ratio: this.#ratio(DETAIL_CAPS[l]), lowered: l > 0, effects_off: l > 0, mode: this.#detailMode, reason }; }
  #onEvent(d) {
    const type = d.type; delete d.type;
    // dispatched after the wasm call has returned: a listener may call back into the element (info, search, setView) and the
    // wasm object is still borrowed while it is delivering the event
    queueMicrotask(() => {
      if (type === 'view') { this.dispatchEvent(new CustomEvent('sky-view', { detail: d })); this.#maybeLoadDeep(); }
      else if (type === 'marker') this.dispatchEvent(new CustomEvent('sky-marker', { detail: d, bubbles: true, composed: true }));
      else if (type === 'pick') this.dispatchEvent(new CustomEvent('sky-pick', { detail: d, bubbles: true, composed: true }));
      else this.dispatchEvent(new CustomEvent(type === 'tap' ? 'sky-tap' : 'sky-longpress', { detail: d, bubbles: true, composed: true }));
    });
  }
  // ---- all-sky tiles (ADR 0016): the host (or the pack) supplies pictures, the core says which. No fetch code here. ----
  #lastLoopError = '';
  #looks = new Map(); #surveyState = new Map(); #packTiles = false; #surveys = new Map(); #tilePending = new Set(); #tileFailed = new Map(); #tileLast = 0;
  /** Add a survey of HiPS-style tiles: `def` = {id (1..255), order_min, order_max, tile_w}; `source(order, npix)` returns a Promise of
   * an ImageBitmap, a Blob, bytes, or null when the tile does not exist. The host does the fetching (and any cache); a failed tile is
   * not asked for again for 30 s, at most 6 are in flight. The pack's own offline survey is id 0. */
  addSurvey(def, source) { this.#surveys.set(def.id, { def, source }); this.#syncSurveys(); }
  /** How a survey is shown (0: the pack's own): `{opacity, gamma, gain}`; with `far: {..}, from, to` it is `far` at `from` degrees of
   * field and wider and eases into the values above at `to` and narrower. A missing number is 1. Throws on a non-finite one. */
  setSurveyLook(id, look) {
    const near = { opacity: 1, gamma: 1, gain: 1, ...look }, far = { ...near, ...look?.far };
    const a = [id, far.opacity, far.gamma, far.gain, near.opacity, near.gamma, near.gain, look?.from ?? 0, look?.to ?? 0];
    if (a.some((v) => !Number.isFinite(v))) throw new TypeError('setSurveyLook: numbers only');
    if (this.#sv) this.#sv.set_survey_look(...a); else this.#looks.set(id, a);
  }
  removeSurvey(id) { this.#surveys.delete(id); this.#surveyState.delete(id); this.#syncSurveys(); }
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
      if (this.#detail.level > 0 && o > FINEST_TILE_ORDER_LOWERED && (sid === 0 || sid === 2)) continue;   // lowered detail: the finest pack tiles wait
      const key = `${sid}/${o}/${n}`;
      if (this.#tilePending.has(key) || (this.#tileFailed.get(key) ?? 0) > now) continue;
      if (this.#tilePending.size >= 6) break;
      this.#tilePending.add(key);
      this.#uploadTile(sid, o, n, key);
    }
  }
  /** A host survey's state, told once per change and never per tile: 'unavailable' when its source throws or rejects (offline, an error
   * page), 'ok' when a tile arrives again. Quiet by design: no console error, no `sky-error`; the host decides whether to say anything. */
  #surveyNote(sid, state, err) {
    if (sid === 0 || sid === 2 || this.#surveyState.get(sid) === state) return;
    if (state === 'ok' && !this.#surveyState.has(sid)) { this.#surveyState.set(sid, 'ok'); return; }   // the first tile of a survey says nothing
    this.#surveyState.set(sid, state);
    this.dispatchEvent(new CustomEvent('sky-survey-state', { detail: { survey: sid, state, ...(err ? { message: String(err?.message ?? err) } : {}) } }));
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
      this.#surveyNote(sid, 'ok');
    } catch (err) { this.#tileFailed.set(key, performance.now() + 30000); this.#surveyNote(sid, 'unavailable', err); }
    finally { this.#tilePending.delete(key); }
  }
  /** Tile counts and the texture memory in use: {ready, fading, memory_bytes, drawn, finest_drawn}. */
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
    this.#tintBodies();
  }

  attributeChangedCallback(name, _old, v) {
    const sv = this.#sv; const n = (s) => s.split(',').map(Number);
    if (name === 'theme') { this.#cssTheme = false; if (v === 'css') { this.#cssTheme = true; this.#theme = 'default'; } else this.#theme = v?.trim().startsWith('{') ? JSON.parse(v) : v; this.#applyTheme(); }
    else if (name === 'density') this.#applyTheme();
    else if (name === 'time') { if (v === null || v === '') this.clearTime(); else { try { this.setTime(v); } catch (e) { this.dispatchEvent(new CustomEvent('sky-error', { detail: { message: String(e.message) } })); } } }
    else if (name === 'live') { if (v !== null) this.now(); else this.#setLive(false); }
    else if (name === 'place') { if (v) { const [la, lo] = n(v); this.setPlace(la, lo); } else this.setPlace(null); }
    if (name === 'max-fps' || name === 'idle-fps' || name === 'gesture-fps') { const x = Number(v); this.#fps[name.slice(0, -4)] = v !== null && Number.isFinite(x) && x > 0 ? x : 0; }
    else if (name === 'detail') { const m = v === 'off' || v === 'low' ? v : 'auto'; this.#detailMode = m; this.#detail = { ...this.#detail, level: m === 'low' ? DETAIL_CAPS.length - 1 : 0, slow: 0 }; this.#resize(); this.dispatchEvent(new CustomEvent('sky-detail', { detail: this.detailState('attribute') })); }
    else if (name === 'pixel-ratio') { const x = Number(v); this.#pixelRatio = v !== null && Number.isFinite(x) && x > 0 ? x : 0; this.#resize(); }
    if (!sv) return;
    // a number attribute that is not a number (mount="1,") is an error from the component and changes nothing: warn, never throw
    const warn = (f) => { try { f(); } catch (e) { console.warn(`<sky-view> ${name}="${v}":`, e?.message ?? e); } };
    if (name === 'ra' || name === 'dec' || name === 'fov') warn(() => this.#setViewFromAttrs());
    else if (name === 'layers') sv.set_layers(v ?? '{}');
    else if (name === 'cardinals' && v) sv.set_cardinals(v.trim().startsWith('[') ? v : JSON.stringify(v.split(',').map((x) => x.trim())));
    else if (name === 'fov-rect') warn(() => { const [w, h, r] = n(v); sv.set_fov_rect(w, h, r ?? 0); this.#fovRect = [w, h]; });
    else if (name === 'mount') { if (v) warn(() => { const [a, d] = n(v); sv.set_mount(a, d); this.#mount = [a, d]; }); else { sv.clear_mount(); this.#mount = null; } }
    else if (name === 'frame') { if (v) warn(() => { const [a, d] = n(v); this.setFrame(a, d); }); else this.clearFrame(); }
    else if (name === 'selected') sv.set_selected(v === null ? -1 : +v);
    else if (name === 'pack-base' && v) this.#loadPack(v);
    else if (name === 'pack-deep') { this.#deepBase = v; this.#deepState = 0; this.#maybeLoadDeep(); }
    else if (name === 'pack' && v) fetch(v).then((r) => r.arrayBuffer()).then((b) => sv.load_pack(new Uint8Array(b)));
  }
  // ---- the deep star pack (docs/deep-stars.md): an optional second pack (attribute pack-deep) with the stars of 9 to 12 magnitude near
  // the ecliptic and the framing targets. It is read once, the first time the field is under DEEP_FOV_DEG, after the base pack. ----
  #deepBase = null; #deepState = 0; // 0 not asked, 1 loading, 2 done or failed (a failure is reported once and not retried)
  #maybeLoadDeep() {
    if (!this.#deepBase || this.#deepState !== 0 || !this.#sv || !this.packInfo) return;
    if (this.#sv.fov_deg() > DEEP_FOV_DEG) return;
    this.#deepState = 1;
    this.#loadDeep(this.#deepBase).finally(() => { this.#deepState = 2; });
  }
  async #loadDeep(base) {
    const sv = this.#sv, root = new URL(base.endsWith('/') ? base : base + '/', document.baseURI);
    const get = async (p) => { const b = this.dataSource ? await this.dataSource(p, 'deep') : await fetch(new URL(p, root)).then((r) => { if (!r.ok) throw new Error(`${p}: ${r.status}`); return r.arrayBuffer(); }); return new Uint8Array(b); };
    try {
      const req = JSON.parse(sv.pack_manifest_add(await get('manifest.json')));
      for (const r of req) sv.pack_file(r.path, await get(r.path));
      this.packInfo = JSON.parse(sv.pack_finish());
      this.#syncSurveys();
      this.dispatchEvent(new CustomEvent('sky-deep', { detail: this.packInfo }));
    } catch (err) { this.dispatchEvent(new CustomEvent('sky-deep-error', { detail: { message: String(err) } })); }
  }
  async #loadPack(base) {
    const sv = this.#sv, root = new URL(base.endsWith('/') ? base : base + '/', document.baseURI);
    const get = async (p) => { const b = this.dataSource ? await this.dataSource(p) : await fetch(new URL(p, root)).then((r) => { if (!r.ok) throw new Error(`${p}: ${r.status}`); return r.arrayBuffer(); }); return new Uint8Array(b); };
    try {
      sv.set_pack_index(this.packIndex ? (typeof this.packIndex === 'string' ? this.packIndex : JSON.stringify(this.packIndex)) : '', this.packInstalledVersion || '', !!this.packAllowOlder);
      const req = JSON.parse(sv.pack_manifest(await get('manifest.json')));
      // the picture file is optional in the manifest but loaded by default (attribute no-images: leave it out)
      await Promise.all(req.filter((r) => !r.optional || false).map(async (r) => sv.pack_file(r.path, await get(r.path))));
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
  /** the layer catalogue: [{id, default, group, later, deprecated, doc}] */
  get layerDefs() { return this.#sv ? JSON.parse(this.#sv.layer_defs_json()) : []; }
  /** the centre and size of the view now */
  getView() { return JSON.parse(this.#sv.view_json()); }
  /** search by name or identifier: [{id, kind, matched, label, ra_deg, dec_deg}] */
  search(q, limit = 12) { return this.#sv ? JSON.parse(this.#sv.search(q, limit)) : []; }
  /** the info of a star, object or constellation id (null if unknown) */
  info(id) { return this.#sv ? JSON.parse(this.#sv.info(id)) : null; }
  /** site for the horizon: latitude and local sidereal time, degrees */
  /** DEPRECATED, ignored (ADR 0020): the ground is always kept level (zenith up, horizon horizontal), so this is always 'horizon'. Assigning 'horizon' or 'sky' is accepted and changes nothing; anything else throws. */
  get viewMode() { return 'horizon'; }
  set viewMode(m) { if (m !== 'horizon' && m !== 'sky') throw new RangeError("viewMode is 'horizon' or 'sky' (deprecated and ignored: the ground is always level)"); this.#viewMode = m; }
  /** look at an altitude and azimuth (degrees) of the site */
  /** The host's own objects, replacing the previous ones: [{id: 'user:..', name, ra_deg, dec_deg, kind?, size_arcmin?, mag?, note?}] (J2000). Throws on a bad one. */
  setUserObjects(list) { this.#sv?.set_user_objects(JSON.stringify(list)); this.#userObjects = list; } // remembered only after the component accepted it
  /** The host's satellites as OMM JSON (the GP JSON of CelesTrak and Space-Track): an array of objects, or its text. Replaces the previous ones ([] clears). Throws on a bad input and keeps the old; returns `{accepted, skipped_deep_space}`. Drawn by the `satellites` layer at the component's time and place; the component never fetches elements. See docs/api.md. */
  setSatellites(list) { const text = typeof list === 'string' ? list : JSON.stringify(list); const r = this.#sv ? JSON.parse(this.#sv.set_satellites(text)) : null; this.#satellites = text; return r; } // remembered only after the component accepted it
  /** The host's comets (heliocentric orbital elements, docs/api.md): an array of objects, or its text. Replaces the previous ones. Throws on a bad input and keeps the old; returns `{accepted, skipped_hyperbolic}`. */
  setComets(list) { const text = typeof list === 'string' ? list : JSON.stringify(list); const r = this.#sv ? JSON.parse(this.#sv.set_comets(text)) : null; this.#comets = text; return r; }
  /** The names shown for the planets' moons (layer `planet_moons`): an object by key, `{ io: 'Io', titan: 'Titan' }`; keys: phobos deimos io europa ganymede callisto mimas enceladus tethys dione rhea titan iapetus miranda ariel umbriel titania oberon triton. A moon without an entry is shown by its English name; `null` clears. The component has no text of its own for any other language. */
  get moonNames() { return this.#moonNames; }
  set moonNames(v) { const o = v && typeof v === 'object' ? v : null; this.#sv?.set_moon_names(JSON.stringify(o ?? {})); this.#moonNames = o; }
  /** true: draw the satellites below the horizon too (default false: only those above it at the place). */
  get showAllSatellites() { return this.#showAllSats; }
  set showAllSatellites(on) { this.#showAllSats = !!on; this.#sv?.set_satellite_show_all(!!on); }
  /** The observation list: {ids: ['user:..', 'dso:M 31', ...], path?: boolean, next?: index}. */
  setList(list) { this.#sv?.set_list(JSON.stringify(list)); this.#obsList = list; }
  /** The host's target markers (a night's plan), replacing the previous ones: `[{id, ra_deg, dec_deg | object, label?, state?, selected?}]`, `state` one of planned (default), running, done, skipped. Drawn as rings whose shape tells the state (colour is never the only cue); the label is drawn as text. A tap on one fires `sky-marker` (`{id, state, selected, ra_deg, dec_deg, x, y}`) and not `sky-tap`; the component moves nothing. `[]` clears them. Throws on a bad list and keeps the old. */
  setMarkers(list) { this.#sv?.set_markers(JSON.stringify(list)); this.#markers = list; }
  /** The markers last handed in (null when none). */
  get markers() { return this.#markers; }
  /** Pick-a-point mode: a tap fires 'sky-pick' ({ra_deg, dec_deg, ra_date_deg, dec_date_deg, x, y}) and shows a preview crosshair. */
  setPickMode(on) { this.#sv?.set_pick_mode(!!on); this.toggleAttribute('picking', !!on); }
  /** Epoch of the of-date coordinates as a Julian date (default: now). */
  setEpochJd(jd) { this.#sv?.set_epoch_jd(jd); }
  selectHostId(hid) { return this.#sv ? this.#sv.select_host_id(hid) : false; }
  hostPosition(hid) { return this.#sv ? JSON.parse(this.#sv.host_position(hid)) : null; }
  precess(raDeg, decDeg, toDate = true) { return this.#sv ? JSON.parse(this.#sv.precess(raDeg, decDeg, toDate)) : null; }
  setViewAltAz(altDeg, azDeg, fovDeg) { this.#sv.set_view_altaz(altDeg, azDeg, fovDeg); }
  setSite(latDeg, lstDeg) { if (!Number.isFinite(latDeg) || !Number.isFinite(lstDeg)) throw new RangeError('setSite: numbers must be finite'); this.#sv?.set_site(latDeg, lstDeg); this.#place = null; this.#site = [latDeg, lstDeg]; this.#syncMoving(); }

  // ---- the camera's frame (docs/api.md): the field rectangle (`fov-rect`), where it sits, and whether it is drawn ----
  /** Where the frame sits, `{ra_deg, dec_deg}` (J2000): its own place if one was set or dragged, else the mount's, else null. */
  get frameCentre() { const f = this.#frame ?? this.#mount; return f ? { ra_deg: f[0], dec_deg: f[1] } : null; }
  /** Whether the frame is drawn (the `fov` layer). Assigning is `showFrame(on)`. */
  get frameVisible() { return !!this.layers.fov; }
  set frameVisible(on) { this.showFrame(on); }
  /** Draw or hide the frame; turning it on with nothing to anchor it to (no mount, no place set) puts it in the middle of the view. Fires `sky-frame`. */
  showFrame(on = !this.frameVisible) {
    on = !!on; this.layers = { fov: on };
    if (on && !this.frameCentre && this.#sv) { const v = this.getView(); this.#frame = [v.ra_deg, v.dec_deg]; this.#sv.set_frame(v.ra_deg, v.dec_deg); }
    this.#emitFrame('api');
  }
  /** Put the frame at a place on the sky (degrees, J2000), apart from the mount, and draw it. Fires `sky-frame`. */
  setFrame(raDeg, decDeg) { this.#placeFrame(raDeg, decDeg, 'api'); this.layers = { fov: true }; }
  /** The frame follows the mount again (hidden if there is no mount). Fires `sky-frame`. */
  clearFrame() { this.#frame = null; this.#sv?.clear_frame(); this.#emitFrame('api'); }
  #placeFrame(ra, dec, source) { if (![ra, dec].every(Number.isFinite)) throw new RangeError('setFrame takes finite numbers'); this.#sv.set_frame(ra, dec); this.#frame = [ra, dec]; this.#emitFrame(source); }
  #emitFrame(source) { const c = this.frameCentre; this.dispatchEvent(new CustomEvent('sky-frame', { detail: { visible: this.frameVisible, ra_deg: c ? c.ra_deg : null, dec_deg: c ? c.dec_deg : null, source } })); }
  /** is the point (css px) inside the drawn frame: a test on the sky (the inscribed circle of the rectangle, whatever its rotation), with no draw list built on a touch */
  #frameHit(x, y) {
    const c = this.frameCentre, r = this.#fovRect; if (!c || !r || !this.frameVisible) return false;
    const half = Math.min(r[0], r[1]) / 2;
    // a frame that covers most of the screen would take every drag from the map: then the map pans and the frame is placed with `setFrame`
    if (half * 2 > 0.6 * this.#sv.fov_deg()) return false;
    const [ra, dec] = JSON.parse(this.#sv.unproject(x, y)), d = Math.PI / 180;
    const cosd = Math.sin(dec * d) * Math.sin(c.dec_deg * d) + Math.cos(dec * d) * Math.cos(c.dec_deg * d) * Math.cos((ra - c.ra_deg) * d);
    return Math.acos(Math.max(-1, Math.min(1, cosd))) / d <= half;
  }

  // ---- time (docs/api.md, ADR 0018): the component keeps a time only when the host sets one (or asks for the clock) ----
  #timeMs = null; #live = false; #liveTimer = 0; #place = null; #hostBodies = false; #computed = [];
  /** The time the sky is drawn for, a Date, or null when none was set (then nothing is computed from a time). Assigning a Date, milliseconds or an ISO string is `setTime`; null is `clearTime`. */
  get time() { return this.#timeMs === null ? null : new Date(this.#timeMs); }
  set time(v) { if (v === null || v === undefined) this.clearTime(); else this.setTime(v); }
  /** true while the sky follows the clock (after `now()`); `setTime`, `stepTime` and `clearTime` stop it. Assigning is `now()` or stop. */
  get live() { return this.#live; }
  set live(on) { if (on) this.now(); else this.#setLive(false); }
  /** Draw the sky for a time (a Date, milliseconds or an ISO string; a bad value throws a RangeError). Stops live mode. Fires `sky-time`. */
  setTime(t) { const ms = toMs(t); this.#setLive(false); this.#setTimeMs(ms); }
  /** Move the time by a number of seconds (negative goes back), from the time set or, when none, from the clock. Stops live mode. Fires `sky-time`. */
  stepTime(seconds) { const s = Number(seconds); if (!Number.isFinite(s)) throw new RangeError('stepTime takes a number of seconds'); const base = this.#timeMs ?? Date.now(); this.#setLive(false); this.#setTimeMs(base + s * 1000); }
  /** Follow the clock: the time is the device's clock now and is renewed every second until `setTime`, `stepTime` or `clearTime`. Fires `sky-time`. */
  now() { this.#setLive(true); this.#setTimeMs(Date.now()); }
  /** Forget the time: the bodies are the host's again (none if it gave none); the sidereal time stays where it was. Fires `sky-time` with `time_ms: null`. */
  clearTime() { this.#setLive(false); this.#timeMs = null; this.#recompute(); this.#emitTime(); }
  /** The observer, so that the sidereal time (and so the horizon) follows the time: `{lat_deg, lon_deg}` (east positive) or null. Takes effect with a time; `setSite(lat, lst)` replaces it. */
  get place() { return this.#place ? { lat_deg: this.#place[0], lon_deg: this.#place[1] } : null; }
  set place(p) { if (!p) this.setPlace(null); else this.setPlace(p.lat_deg, p.lon_deg); }
  setPlace(latDeg, lonDeg) {
    if (latDeg === null || latDeg === undefined) { this.#place = null; return; }
    if (![latDeg, lonDeg].every(Number.isFinite) || Math.abs(latDeg) > 90) throw new RangeError('setPlace takes a latitude (-90 to 90) and an east longitude in degrees');
    this.#place = [+latDeg, +lonDeg]; this.#recompute();
  }
  #setTimeMs(ms) { this.#timeMs = ms; this.#recompute(); this.#emitTime(); }
  #setLive(on) {
    this.#live = on; clearInterval(this.#liveTimer); this.#liveTimer = 0;
    if (on) this.#startLive();
  }
  #startLive() { clearInterval(this.#liveTimer); this.#liveTimer = setInterval(() => this.#setTimeMs(Date.now()), 1000); }
  /** the sidereal time, the horizon, the of-date epoch and (unless the host gave its own) the bodies, for the time and the place */
  #rkey = '';
  #recompute() {
    const sv = this.#sv, ms = this.#timeMs;
    if (!sv) return;
    this.#syncMoving();
    // the same time, place and bodies source as the last time: the epoch, the site and the bodies are the same, so nothing is sent (and nothing is drawn again)
    const key = `${ms}|${this.#place}|${this.#hostBodies}`;
    if (key === this.#rkey) return;
    this.#rkey = key;
    if (ms === null) { if (!this.#hostBodies && this.#computed.length) { this.#computed = []; sv.set_bodies('[]'); } return; }
    sv.set_epoch_jd(ms / 86400000 + 2440587.5);
    const p = this.#place;
    if (p) { const lst = eph_lst(ms, p[1]); this.#site = [p[0], lst]; sv.set_site(p[0], lst); }
    if (!this.#hostBodies) { const json = eph_bodies(ms, p ? p[0] : NaN, p ? p[1] : 0); this.#computed = JSON.parse(json); sv.set_bodies(json); }
  }
  /** the clock the satellites and comets follow: the time and the place (no time: nothing is placed; no place: no satellite) */
  #syncMoving() { const p = this.#place; this.#sv?.set_moving_clock(this.#timeMs ?? NaN, p ? p[0] : NaN, p ? p[1] : NaN); }
  #emitTime() {
    const ms = this.#timeMs;
    const detail = ms === null ? { time_ms: null, iso: null, jd: null, live: false, lst_deg: null } : { time_ms: ms, iso: new Date(ms).toISOString(), jd: ms / 86400000 + 2440587.5, live: this.#live, lst_deg: this.#place && this.#sv ? eph_lst(ms, this.#place[1]) : null };
    this.dispatchEvent(new CustomEvent('sky-time', { detail }));
  }
  #setViewFromAttrs() { const g = (a, d) => (this.hasAttribute(a) ? +this.getAttribute(a) : d); this.#sv.set_view(g('ra', 60), g('dec', 20), g('fov', 60)); }

  // properties (typed in sky-view.d.ts)
  get theme() { return this.#theme; }
  set theme(t) { this.#cssTheme = false; this.#theme = t; this.#applyTheme(); }
  /** re-read the --sky-* custom properties (call after the host's own theme class changed) */
  refreshCssTheme() { this.#cssTheme = true; this.#applyTheme(); }
  /** The Sun, Moon and planets drawn. Assigning a list is the host's own (it replaces the computed ones, even an empty list); assigning null gives them back to the component, which computes them once a time is set. */
  get bodies() { return this.#hostBodies ? this.#bodies : this.#computed; }
  set bodies(b) { this.#rkey = ''; if (b === null || b === undefined) { this.#hostBodies = false; this.#bodies = []; this.#computed = []; this.#sv?.set_bodies('[]'); this.#recompute(); return; } this.#sv?.set_bodies(JSON.stringify(b)); this.#hostBodies = true; this.#bodies = b; }
  setView(ra, dec, fov) { this.#sv.set_view(ra, dec, fov); this.#maybeLoadDeep(); }
  get fovDeg() { return this.#sv.fov_deg(); }
  /** what is drawn, parsed (the state export) */
  getState() { return JSON.parse(this.#sv.draw_list_json()); }
  get wasm() { return this.#sv; }
}
if (!customElements.get('sky-view')) customElements.define('sky-view', SkyViewElement);
