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
  fov?: Rgb; crosshair?: Rgb; selection?: Rgb; body?: Rgb;
  font_family?: string; font_px?: number; density?: number;
}
export interface SkyLayers { stars?: boolean; constellations?: boolean; labels?: boolean; grid?: boolean; horizon?: boolean; fov?: boolean; crosshair?: boolean; bodies?: boolean }
export interface SkyBody { id: number; name: string; kind: 'moon' | 'planet' | 'sun'; ra_deg: number; dec_deg: number; size_deg: number; phase?: number }
/** tap and long press: `id` is a star id, or 1_000_000 + body id, or null for empty sky (ra/dec are then the sky point under the finger) */
export interface SkyPick { id: number | null; is_body: boolean; ra_deg: number; dec_deg: number; x: number; y: number; dist_px: number }
export interface SkyViewChange { ra_deg: number; dec_deg: number; fov_deg: number }
export interface SkyViewEventMap { 'sky-tap': CustomEvent<SkyPick>; 'sky-longpress': CustomEvent<SkyPick>; 'sky-view': CustomEvent<SkyViewChange> }
export class SkyViewElement extends HTMLElement {
  static wasmUrl: URL; static fontUrl: URL;
  readonly ready: Promise<SkyViewElement>;
  /** a built-in name, a theme object, or set the attribute theme="css" to read --sky-* custom properties */
  theme: string | SkyTheme;
  refreshCssTheme(): void;
  bodies: SkyBody[];
  setView(raDeg: number, decDeg: number, fovDeg: number): void;
  readonly fovDeg: number;
  getState(): { w: number; h: number; theme: string; stars: number[][]; lines: number[][]; labels: { id: number; text: string; x: number; y: number; w: number; h: number }[]; bodies: unknown[]; fov: number[][]; crosshair: number[] | null; selection: number[] | null };
  addEventListener<K extends keyof SkyViewEventMap>(type: K, listener: (this: SkyViewElement, ev: SkyViewEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
declare global { interface HTMLElementTagNameMap { 'sky-view': SkyViewElement } }
```
