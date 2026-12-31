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
  meridian?: Rgb; equator?: Rgb; ecliptic?: Rgb; altaz_grid?: Rgb; ground?: Rgb; cardinal?: Rgb; landscape_tint?: Rgb; image_tint?: Rgb; image_ink?: boolean; image_mono?: boolean; landscape_mono?: boolean; satellite?: Rgb; comet?: Rgb;
  font_family?: string; font_px?: number; density?: number;
}
/** opacity 0..1, brightness -1..1 (added after the contrast), contrast 0..4 (around 0.5), framing_only: only the picture of the selected object and the one under the mount */
/** north_offset_deg: compass azimuth of the picture's centre column; level_deg: the picture's horizon is raised by it; tilt_deg/tilt_az_deg: the horizon is higher by tilt*cos(az-tilt_az); opacity 0..1; brightness 0..2 (multiplier); pano: set by setLandscapeImage (null = procedural) */
export interface SkyLandscape { north_offset_deg?: number; level_deg?: number; tilt_deg?: number; tilt_az_deg?: number; opacity?: number; brightness?: number; pano?: { w: number; h: number; vspan_deg: number } | null }
/** Layer ids are a contract (docs/layers.md): only ever added. Unknown ids are ignored. */
export interface SkyLayers { stars?: boolean; star_labels?: boolean; constellation_lines?: boolean; constellation_names?: boolean; constellation_boundaries?: boolean; deep_sky_objects?: boolean; deep_sky_labels?: boolean; planets?: boolean; satellites?: boolean; comets?: boolean; planet_moons?: boolean; milky_way?: boolean; meridian?: boolean; equator?: boolean; ecliptic?: boolean; grid_equatorial?: boolean; grid_altaz?: boolean; horizon?: boolean; horizon_fill?: boolean; landscape?: boolean; cardinals?: boolean; fov?: boolean; fov_compass?: boolean; mount_crosshair?: boolean; selection?: boolean; /** limiting magnitude of the stars, null for automatic */ mag_limit?: number | null; /** star density: shifts the automatic limit by this many magnitudes (0 standard, about -1 fewer, +1 more; clamped to 3); ignored while mag_limit is a number */ star_offset?: number; /** fades the all-sky imagery (Gaia, DSS, a host's surveys) by field of view: full at `to_deg` wide and narrower, gone at `from_deg` and wider, eased between (0 < to_deg < from_deg <= 360); null or absent: no fade (the default) */ imagery_fade?: { from_deg: number; to_deg: number } | null }
export interface SkyLayerDef { id: string; default: boolean; group: 'sky' | 'lines' | 'overlays'; /** true while the layer draws nothing yet */ later: boolean; /** kept for old hosts: do not offer it to a person (`milky_way` is `allsky`) */ deprecated?: boolean; doc: string }
export interface SkySearchHit { id: number; kind: 'star' | 'object' | 'constellation' | 'user' | 'satellite' | 'comet' | 'body' | 'moon'; matched: string; label: string; ra_deg: number; dec_deg: number }
/** names are in the pack's order (primary id first); type_code is the pack's object type (docs/pack-format.md) */
export interface SkyInfo { id: number; kind: 'star' | 'object' | 'constellation' | 'user' | 'satellite' | 'comet' | 'body' | 'moon'; /** bodies: 'sun', 'moon' or 'planet', and the lit fraction */ body_kind?: string; phase?: number; names: string[]; mag?: number | null; class?: number; type_code?: number; major_arcmin?: number | null; minor_arcmin?: number | null; pa_deg?: number | null; /** a dark nebula of Lynds' catalogue: 1 (lightest) to 6 (darkest); absent otherwise */ opacity?: number; constellation?: string | null; ra_deg: number; dec_deg: number; /** satellites and comets: `sat:<NORAD>` or `comet:<designation>` */ host_id?: string; /** satellites and comets: the element epoch (ISO, UTC), its age in days at the component's time and whether it is stale (more than 14 days either way); null without a time */ epoch?: string; age_days?: number | null; stale?: boolean | null; /** satellites: NORAD number, altitude and azimuth, range (km), in sunlight, a pass a person can see (dark sky, lit satellite); null when not placed */ norad_id?: number; alt_deg?: number | null; az_deg?: number | null; range_km?: number | null; sunlit?: boolean | null; visible_pass?: boolean | null; /** moons (`planet_moons`): `moon:<key>` host id, the planet's key (`jupiter`...), the offset from the planet in arcseconds, whether the planet's shadow covers it and whether it is on the far side of the planet; `mag` is the mean opposition magnitude */ planet?: string; east_arcsec?: number; north_arcsec?: number; separation_arcsec?: number; eclipsed?: boolean; behind_planet_side?: boolean; /** comets: estimated total magnitude, distances from the Sun and the Earth in AU */ r_au?: number | null; delta_au?: number | null }
export interface SkyPackInfo { notice: string; pack_version: string; generated: string; synthetic: boolean; stars: number; objects: number; constellations: number; sources: { id: string; name: string; spdx: string; attribution: string; url: string; non_commercial: boolean }[]; files: { path: string; role: string; bytes: number; spdx: string; synthetic: boolean }[] }
export interface SkyBody { id: number; name: string; kind: 'moon' | 'planet' | 'sun'; ra_deg: number; dec_deg: number; size_deg: number; phase?: number; limb_deg?: number; /** which picture, for a translated name */ image?: 'moon' | 'mercury' | 'venus' | 'mars' | 'jupiter' | 'saturn' | 'uranus' | 'neptune' }
/** tap and long press: `id` is a star id, or 1_000_000 + body id, or null for empty sky (ra/dec are then the sky point under the finger) */
/** What a tap or long press found: the object under the finger, or the empty sky point (then `id` and `host_id` are null). */
export interface SkyPick { host_id: string | null; id: number | null; is_body: boolean; ra_deg: number; dec_deg: number; x: number; y: number; dist_px: number }
export interface SkyViewChange { ra_deg: number; dec_deg: number; fov_deg: number; mode?: 'horizon' | 'sky'; az_deg?: number; alt_deg?: number; roll_deg?: number }
/** Blended over what is under with `opacity`, colours raised to `gamma` (above 1 darkens the dim parts) and multiplied by `gain`. */
export interface SkyTone { opacity?: number; gamma?: number; gain?: number }
/** A tone, or two that change with the field: `far` at `from` degrees wide and wider, the outer values at `to` and narrower. */
export interface SkySurveyLook extends SkyTone { far?: SkyTone; from?: number; to?: number }
/** `sky-survey-state`: a host survey's source failed (`unavailable`, with the reason) or works again (`ok`). Fired once per change, not per tile. */
export interface SkySurveyState { survey: number; state: 'unavailable' | 'ok'; message?: string }
/** `sky-detail`: the map lowered or raised how finely it draws (docs/integration.md, "Lowering the detail by itself") */
export interface SkyDetailState { level: number; pixel_ratio: number; lowered: boolean; effects_off: boolean; mode: 'auto' | 'off' | 'low'; reason: 'slow' | 'recovered' | 'attribute' | 'state' }
export interface SkyViewEventMap { 'sky-survey-state': CustomEvent<SkySurveyState>; 'sky-tap': CustomEvent<SkyPick>; 'sky-longpress': CustomEvent<SkyPick>; 'sky-view': CustomEvent<SkyViewChange>; 'sky-pack': CustomEvent<SkyPackInfo>; 'sky-pack-error': CustomEvent<{ message: string }>; 'sky-deep': CustomEvent<SkyPackInfo>; 'sky-deep-error': CustomEvent<{ message: string }>; 'sky-error': CustomEvent<{ message: string }>; 'sky-detail': CustomEvent<SkyDetailState>; 'sky-mount': CustomEvent<{ ra_deg: number; dec_deg: number }>; 'sky-frame': CustomEvent<SkyFrameChange>; 'sky-marker': CustomEvent<SkyMarkerTap>; 'sky-pick': CustomEvent<SkyPickPoint>; 'sky-landscape': CustomEvent<{ w: number; h: number; vspan_deg: number } | null> }
/** `sky-time`: the time the sky is drawn for (`time_ms`, `iso`, `jd` are null after `clearTime`), whether it follows the clock, and the local sidereal time when a place is set */
export interface SkyTimeChange { time_ms: number | null; iso: string | null; jd: number | null; live: boolean; lst_deg: number | null }
/** A target marker of `setMarkers`: a place (`ra_deg` 0 to 360 and `dec_deg` -90 to 90, J2000) or a host id (`object`: `dso:M 31`, `user:..`, `star:..`, `body:..`), not both. `label` is a number or short text (at most 24 characters, drawn as text only), `state` the colour and shape (default `planned`), `selected` adds corner brackets. */
export interface SkyMarker { id: string; ra_deg?: number; dec_deg?: number; object?: string; label?: string; state?: 'planned' | 'running' | 'done' | 'skipped'; selected?: boolean }
/** `sky-marker`: a tap on a marker (instead of `sky-tap`); the host decides what it means, the component moves nothing */
export interface SkyMarkerTap { id: string; state: 'planned' | 'running' | 'done' | 'skipped'; selected: boolean; ra_deg: number; dec_deg: number; x: number; y: number }
/** `sky-frame`: the camera's frame was shown, hidden, placed or dragged; `ra_deg` and `dec_deg` are where it sits (J2000), null with no mount and no place; `source` is 'api' (a call or attribute) or 'drag' (the person) */
export interface SkyFrameChange { visible: boolean; ra_deg: number | null; dec_deg: number | null; source: 'api' | 'drag' }
export type SkyTimeInput = Date | number | string;
export interface SkyPlace { lat_deg: number; lon_deg: number }
/** the events the time API adds (a separate declaration, merged into the map above) */
export interface SkyViewEventMap { 'sky-time': CustomEvent<SkyTimeChange> }
export interface SkySurvey { id: number; order_min: number; order_max: number; tile_w: number; overlay?: boolean }
export interface SkySurvey { id: number; order_min: number; order_max: number; tile_w: number; overlay?: boolean }
export class SkyViewElement extends HTMLElement {
  static wasmUrl: URL; static fontUrl: URL; /** the pictures of the Moon and the planets */ static bodiesUrl: URL;
  /** resolves when the wasm is running (needed once before parseCoord and formatCoord) */
  static coordsReady(): Promise<void>;
  /** parse a typed coordinate: 'ra' (hours or degrees, 0 to 360), 'dec' (-90 to 90, the sign of a zero is kept) or 'deg' */
  static parseCoord(kind: 'ra' | 'ra_deg' | 'ra_hours' | 'dec' | 'deg', text: string): { ok: true; deg: number; negative_zero: boolean } | { ok: false; error: string; message: string };
  static formatCoord(kind: 'ra' | 'dec' | 'deg', deg: number, decimals?: number): string;
  /** the Sun, Moon and planets the component computes for a time (J2000; the Moon topocentric with a place); after `coordsReady()` */
  static bodiesAt(time: SkyTimeInput, place?: SkyPlace | null): SkyBody[];
  /** the apparent local sidereal time in degrees; after `coordsReady()` */
  static siderealDeg(time: SkyTimeInput, lonEastDeg: number): number;
  readonly ready: Promise<SkyViewElement>;
  /** Slow-device knobs, all optional attributes (docs/integration.md, "Slow devices"); without them every animation frame ticks and draws, as before:
   *  `max-fps` caps the draws a second while the view moves; `gesture-fps` caps them while a finger, the mouse button or the wheel is on the map (default: `max-fps`);
   *  `idle-fps` caps how often an idle map looks for a change (a change made by the host then shows within one beat); `pixel-ratio` caps the render resolution
   *  (the device pixel ratio, itself capped at 3, is never raised by it). A value that is not a number above 0 means no cap. They have no property: set the attribute. */
  /** The detail watchdog (attribute `detail`: `auto` (default), `off` or `low`): what the map is drawing at now. */
  detailState(): SkyDetailState;
  /** a built-in name, a theme object, or set the attribute theme="css" to read --sky-* custom properties */
  theme: string | SkyTheme;
  refreshCssTheme(): void;
  /** The Sun, Moon and planets drawn: assign a list for your own (it replaces the computed ones); assign null to let the component compute them from the time (and the place) once a time is set. */
  bodies: SkyBody[] | null;
  /** The time the sky is drawn for, or null when none is set. Assigning a Date, milliseconds or an ISO string is `setTime` (null is `clearTime`); use `setTime` from TypeScript. */
  time: Date | null;
  /** true while following the clock; assigning true is `now()`, false stops. Attribute `live`. */
  live: boolean;
  /** The observer for the sidereal time and the topocentric Moon: `{lat_deg, lon_deg}` (east +), or null. Attribute `place="lat,lon"`. */
  place: SkyPlace | null;
  setPlace(latDeg: number | null, lonDeg?: number): void;
  /** The time slider's maths (after `coordsReady()`): the offset in seconds (negative is the past) for a track position -1..1, and the position for an offset. The track reaches 3 days each side of the time the host takes as the anchor; fine in the middle, coarse at the ends. */
  static scrubOffset(pos: number): number;
  static scrubPosition(offsetSeconds: number): number;
  /** Where the camera's frame sits, `{ra_deg, dec_deg}`: its own place (set, or dragged) else the mount's, else null. Attribute `frame="ra,dec"` sets it. */
  readonly frameCentre: { ra_deg: number; dec_deg: number } | null;
  /** Whether the frame (the `fov-rect` rectangle, the `fov` layer) is drawn; assigning is `showFrame`. */
  frameVisible: boolean;
  /** Draw or hide the frame (no argument: toggle). With nothing to anchor it to, turning it on puts it in the middle of the view. Fires `sky-frame`. */
  showFrame(on?: boolean): void;
  /** Put the frame at a place on the sky (degrees, J2000) apart from the mount, and draw it. Throws a RangeError for a number that is not finite. Fires `sky-frame`. */
  setFrame(raDeg: number, decDeg: number): void;
  /** The frame follows the mount again. Fires `sky-frame`. */
  clearFrame(): void;
  /** Draw the sky for a time; stops live mode; fires `sky-time`. Throws a RangeError for a bad time. */
  setTime(time: SkyTimeInput): void;
  /** Move the time by seconds (from the time set, or the clock when none); stops live mode. */
  stepTime(seconds: number): void;
  /** Follow the clock (renewed every second) until the next setTime, stepTime or clearTime. */
  now(): void;
  /** Forget the time: back to the host's bodies and `setSite`. */
  clearTime(): void;
  setView(raDeg: number, decDeg: number, fovDeg: number): void;
  /** @deprecated Ignored (ADR 0020): the ground is always level (zenith up, horizon horizontal; a drag turns the azimuth and changes the altitude, held between -89.99 and 89.99 degrees), so this reads 'horizon' and assigning 'horizon' or 'sky' changes nothing. */
  viewMode: 'horizon' | 'sky';
  setViewAltAz(altDeg: number, azDeg: number, fovDeg: number): void;
  /** The host's satellites as OMM JSON (array or its text); replaces the previous ones; throws on a bad input; see `SkyOmm`. */
  setSatellites(list: SkyOmm[] | string): SkyFeedReport & { skipped_deep_space: number };
  /** The host's comets (array or its text); replaces the previous ones; throws on a bad input; see `SkyCometElements`. */
  setComets(list: SkyCometElements[] | string): SkyFeedReport & { skipped_hyperbolic: number };
  /** Draw the satellites below the horizon too (default false). */
  /** The names shown for the planets' moons (layer `planet_moons`), by key: phobos deimos io europa ganymede callisto mimas enceladus tethys dione rhea titan iapetus miranda ariel umbriel titania oberon triton. A moon without an entry is shown by its English name; null clears. */
  moonNames: Record<string, string> | null;
  showAllSatellites: boolean;
  /** The host's own objects (J2000), replacing the previous ones; throws on a bad one. */
  setUserObjects(list: SkyUserObject[]): void;
  /** Add a survey of HiPS-style tiles; `source(order, npix)` resolves to an ImageBitmap, Blob, bytes or null. Ids 1..255 (0 is the pack's). */
  addSurvey(def: SkySurvey, source: (order: number, npix: number) => Promise<ImageBitmap | Blob | Uint8Array | null>): void;
  removeSurvey(id: number): void;
  /** How a survey's pictures are shown (id 0: the pack's own). */
  setSurveyLook(id: number, look: SkySurveyLook): void;
  readonly tileStats: { ready: number; fading: number; memory_bytes: number; drawn: number; finest_drawn: number } | null;
  /** The observation list: host ids in order, an optional path between them, the index of the next target. */
  /** The host's target markers, replacing the previous ones (`[]` clears). Rings by state with a shape as the second cue; a tap fires `sky-marker`. Throws on a bad list and keeps the old. */
  setMarkers(list: SkyMarker[]): void;
  /** The markers last handed in, or null. */
  readonly markers: SkyMarker[] | null;
  setList(list: { ids: string[]; path?: boolean; next?: number | null }): void;
  /** Pick-a-point mode: a tap fires `sky-pick` and shows a preview crosshair. */
  setPickMode(on: boolean): void;
  setEpochJd(jd: number): void;
  selectHostId(hid: string): boolean;
  hostPosition(hid: string): [number, number] | null;
  precess(raDeg: number, decDeg: number, toDate?: boolean): [number, number];
  /** the data-source interface: how the pack's files are fetched (default: fetch next to the `pack-base` attribute) */
  dataSource: ((path: string, pack?: 'deep') => Promise<ArrayBuffer | Uint8Array>) | null;
  /** the layer state; assigning merges (partial update); the component never changes it itself */
  layers: SkyLayers;
  readonly layerDefs: SkyLayerDef[];
  /** the landscape controls (assigning merges; an invalid pano throws) */
  landscape: SkyLandscape;
  /** use a decoded equirectangular picture as the landscape; only the GPU texture is kept (RangeError over 8192 x 4096 or narrower than tall) */
  setLandscapeImage(img: ImageBitmap | HTMLCanvasElement | OffscreenCanvas, opts?: { vspanDeg?: number }): Promise<void>;
  /** back to the procedural landscape */
  clearLandscapeImage(): void;
  /** the pack index the host trusts (docs/pack-index.md), an object or its text: when set before `pack-base` loads, only a manifest the index lists is accepted (failure: `sky-pack-error`) */
  packIndex: object | string | null;
  /** the pack version already installed (`YYYY.M.N`); an older pack is refused unless `packAllowOlder` */
  packInstalledVersion: string;
  packAllowOlder: boolean;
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
/** The point `sky-pick` reports in pick mode (`setPickMode`): J2000 and of-date coordinates and the screen position. Not an object: see `SkyPick`. */
export interface SkyPickPoint { ra_deg: number; dec_deg: number; ra_date_deg: number; dec_date_deg: number; x: number; y: number }

/** One satellite as OMM JSON (CelesTrak or Space-Track `FORMAT=json`); other keys are ignored. Epoch is UTC. Near-Earth orbits only (period under 225 minutes). */
export interface SkyOmm { OBJECT_NAME?: string; NORAD_CAT_ID: number; EPOCH: string; MEAN_MOTION: number; ECCENTRICITY: number; INCLINATION: number; RA_OF_ASC_NODE: number; ARG_OF_PERICENTER: number; MEAN_ANOMALY: number; BSTAR: number }
/** One comet: heliocentric elements, angles of ecliptic and equinox J2000, perihelion_jd in TT; `k` defaults to 10. */
export interface SkyCometElements { designation: string; name?: string; epoch_jd: number; perihelion_jd: number; q_au: number; e: number; incl_deg: number; node_deg: number; peri_deg: number; h_mag: number; k?: number }
export interface SkyFeedReport { accepted: number }
```
