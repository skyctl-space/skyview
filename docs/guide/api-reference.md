# API reference

Generated from `crates/skyview-wasm/js/sky-view.d.ts` by `node scripts/gen-api-doc.mjs` (CI checks it is current). The prose is in [api](../api.md).

```ts
/** Public TypeScript surface of the `<sky-view>` element (hand-written in the spike; generated from the Rust types in the real repo). */
export type Rgb = [number, number, number] | string; // "#rrggbb" accepted
export interface SkyTheme {
  extends?: 'default' | 'night' | 'high-contrast' | 'light';
  name?: string;
  background?: Rgb; star_mode?: 'mono' | 'spectral'; star_mono?: Rgb; star_spectral?: Rgb[];
  constellation_line?: Rgb; constellation_alpha?: number; label?: Rgb; horizon?: Rgb; grid?: Rgb;
  fov?: Rgb; crosshair?: Rgb; selection?: Rgb; body?: Rgb; object?: Rgb; boundary?: Rgb;
  meridian?: Rgb; equator?: Rgb; ecliptic?: Rgb; altaz_grid?: Rgb; ground?: Rgb; cardinal?: Rgb; landscape_tint?: Rgb; image_tint?: Rgb; image_ink?: boolean; image_mono?: boolean; landscape_mono?: boolean;
  font_family?: string; font_px?: number; density?: number;
}
/** opacity 0..1, brightness -1..1 (added after the contrast), contrast 0..4 (around 0.5), framing_only: only the picture of the selected object and the one under the mount */
export interface SkyImagery { opacity?: number; brightness?: number; contrast?: number; framing_only?: boolean }
/** north_offset_deg: compass azimuth of the picture's centre column; level_deg: the picture's horizon is raised by it; tilt_deg/tilt_az_deg: the horizon is higher by tilt*cos(az-tilt_az); opacity 0..1; brightness 0..2 (multiplier); pano: set by setLandscapeImage (null = procedural) */
export interface SkyLandscape { north_offset_deg?: number; level_deg?: number; tilt_deg?: number; tilt_az_deg?: number; opacity?: number; brightness?: number; pano?: { w: number; h: number; vspan_deg: number } | null }
/** Layer ids are a contract (docs/layers.md): only ever added. Unknown ids are ignored. */
export interface SkyLayers { imagery?: boolean; stars?: boolean; star_labels?: boolean; constellation_lines?: boolean; constellation_names?: boolean; constellation_boundaries?: boolean; deep_sky_objects?: boolean; deep_sky_labels?: boolean; planets?: boolean; satellites?: boolean; comets?: boolean; milky_way?: boolean; meridian?: boolean; equator?: boolean; ecliptic?: boolean; grid_equatorial?: boolean; grid_altaz?: boolean; horizon?: boolean; horizon_fill?: boolean; landscape?: boolean; cardinals?: boolean; fov?: boolean; fov_compass?: boolean; mount_crosshair?: boolean; selection?: boolean; /** limiting magnitude of the stars, null for automatic */ mag_limit?: number | null }
export interface SkyLayerDef { id: string; default: boolean; group: 'sky' | 'lines' | 'overlays'; /** true while the layer draws nothing yet */ later: boolean; doc: string }
export interface SkySearchHit { id: number; kind: 'star' | 'object' | 'constellation'; matched: string; label: string; ra_deg: number; dec_deg: number }
/** names are in the pack's order (primary id first); type_code is the pack's object type (docs/pack-format.md) */
export interface SkyInfo { id: number; kind: 'star' | 'object' | 'constellation'; names: string[]; mag?: number | null; class?: number; type_code?: number; major_arcmin?: number | null; minor_arcmin?: number | null; pa_deg?: number | null; constellation?: string | null; ra_deg: number; dec_deg: number }
export interface SkyPackInfo { notice: string; pack_version: string; generated: string; synthetic: boolean; stars: number; objects: number; constellations: number; sources: { id: string; name: string; spdx: string; attribution: string; url: string; non_commercial: boolean }[]; files: { path: string; role: string; bytes: number; spdx: string; synthetic: boolean }[] }
export interface SkyBody { id: number; name: string; kind: 'moon' | 'planet' | 'sun'; ra_deg: number; dec_deg: number; size_deg: number; phase?: number }
/** tap and long press: `id` is a star id, or 1_000_000 + body id, or null for empty sky (ra/dec are then the sky point under the finger) */
export interface SkyPick { id: number | null; is_body: boolean; ra_deg: number; dec_deg: number; x: number; y: number; dist_px: number }
export interface SkyViewChange { ra_deg: number; dec_deg: number; fov_deg: number; mode?: 'horizon' | 'sky'; az_deg?: number; alt_deg?: number; roll_deg?: number }
export interface SkyViewEventMap { 'sky-tap': CustomEvent<SkyPick>; 'sky-longpress': CustomEvent<SkyPick>; 'sky-view': CustomEvent<SkyViewChange>; 'sky-pack': CustomEvent<SkyPackInfo>; 'sky-pack-error': CustomEvent<{ message: string }>; 'sky-error': CustomEvent<{ message: string }>; 'sky-mount': CustomEvent<{ ra_deg: number; dec_deg: number }>; 'sky-image': CustomEvent<{ index: number }>; 'sky-landscape': CustomEvent<{ w: number; h: number; vspan_deg: number } | null> }
export interface SkySurvey { id: number; order_min: number; order_max: number; tile_w: number; overlay?: boolean }
export interface SkySurvey { id: number; order_min: number; order_max: number; tile_w: number; overlay?: boolean }
export class SkyViewElement extends HTMLElement {
  static wasmUrl: URL; static fontUrl: URL;
  /** resolves when the wasm is running (needed once before parseCoord and formatCoord) */
  static coordsReady(): Promise<void>;
  /** parse a typed coordinate: 'ra' (hours or degrees, 0 to 360), 'dec' (-90 to 90, the sign of a zero is kept) or 'deg' */
  static parseCoord(kind: 'ra' | 'ra_deg' | 'ra_hours' | 'dec' | 'deg', text: string): { ok: true; deg: number; negative_zero: boolean } | { ok: false; error: string; message: string };
  static formatCoord(kind: 'ra' | 'dec' | 'deg', deg: number, decimals?: number): string;
  readonly ready: Promise<SkyViewElement>;
  /** a built-in name, a theme object, or set the attribute theme="css" to read --sky-* custom properties */
  theme: string | SkyTheme;
  refreshCssTheme(): void;
  bodies: SkyBody[];
  setView(raDeg: number, decDeg: number, fovDeg: number): void;
  /** 'horizon': the zenith is up, the ground stays level, a drag turns the azimuth and changes the altitude (held between -10 and 89.99 degrees); 'sky' (default): the chart, north up. The same place stays in view. Needs setSite. */
  viewMode: 'horizon' | 'sky';
  setViewAltAz(altDeg: number, azDeg: number, fovDeg: number): void;
  /** The host's own objects (J2000), replacing the previous ones; throws on a bad one. */
  setUserObjects(list: SkyUserObject[]): void;
  /** Add a survey of HiPS-style tiles; `source(order, npix)` resolves to an ImageBitmap, Blob, bytes or null. Ids 1..255 (0 is the pack's). */
  addSurvey(def: SkySurvey, source: (order: number, npix: number) => Promise<ImageBitmap | Blob | Uint8Array | null>): void;
  removeSurvey(id: number): void;
  readonly tileStats: { ready: number; fading: number; memory_bytes: number; drawn: number } | null;
  /** The observation list: host ids in order, an optional path between them, the index of the next target. */
  setList(list: { ids: string[]; path?: boolean; next?: number | null }): void;
  /** Pick-a-point mode: a tap fires `sky-pick` and shows a preview crosshair. */
  setPickMode(on: boolean): void;
  setEpochJd(jd: number): void;
  selectHostId(hid: string): boolean;
  hostPosition(hid: string): [number, number] | null;
  precess(raDeg: number, decDeg: number, toDate?: boolean): [number, number];
  /** the data-source interface: how the pack's files are fetched (default: fetch next to the `pack-base` attribute) */
  dataSource: ((path: string) => Promise<ArrayBuffer | Uint8Array>) | null;
  /** the layer state; assigning merges (partial update); the component never changes it itself */
  layers: SkyLayers;
  readonly layerDefs: SkyLayerDef[];
  /** the imagery controls (assigning merges; unknown keys are ignored, numbers are clamped) */
  imagery: SkyImagery;
  /** the pictures: how many the pack holds, which have a texture, which the last frame drew */
  readonly images: { total: number; ready: number[]; drawn: { index: number; name: string; alpha: number; x: number; y: number }[] };
  /** the picture under a point of the view (the pixel in the picture) or null */
  imageAt(x: number, y: number): { index: number; name: string; x: number; y: number } | null;
  /** the landscape controls (assigning merges; an invalid pano throws) */
  landscape: SkyLandscape;
  /** use a decoded equirectangular picture as the landscape; only the GPU texture is kept (RangeError over 8192 x 4096 or narrower than tall) */
  setLandscapeImage(img: ImageBitmap | HTMLCanvasElement | OffscreenCanvas, opts?: { vspanDeg?: number }): Promise<void>;
  /** back to the procedural landscape */
  clearLandscapeImage(): void;
  readonly packInfo: SkyPackInfo | null;
  /** the centre and size of the view now */
  getView(): SkyViewChange;
  search(query: string, limit?: number): SkySearchHit[];
  info(id: number): SkyInfo | null;
  /** site for the horizon: latitude and local sidereal time, degrees */
  setSite(latDeg: number, lstDeg: number): void;
  readonly fovDeg: number;
  getState(): { w: number; h: number; theme: string; stars: number[][]; lines: number[][]; labels: { id: number; text: string; x: number; y: number; w: number; h: number }[]; bodies: unknown[]; fov: number[][]; crosshair: number[] | null; selection: number[] | null };
  addEventListener<K extends keyof SkyViewEventMap>(type: K, listener: (this: SkyViewElement, ev: SkyViewEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
declare global { interface HTMLElementTagNameMap { 'sky-view': SkyViewElement } }

export interface SkyUserObject { id: string; name: string; ra_deg: number; dec_deg: number; kind?: string; size_arcmin?: number; mag?: number; note?: string }
export interface SkyPick { ra_deg: number; dec_deg: number; ra_date_deg: number; dec_date_deg: number; x: number; y: number }
```
