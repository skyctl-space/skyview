# Test strategy

1. Pure core (`cargo test -p skyview-core`): projection round trip, drag/pinch anchor exactness, hit test, label overlap at several font sizes, FOV rectangle at any rotation and declination, bodies, layers, themes, pack round trip, the gesture state machine (tap, long press by an injected clock, drag, pinch). No browser, no GPU, about 0.2 s.
2. State export: `DrawList::to_json()` is a golden (`crates/skyview-core/tests/golden/*.json`) and the same JSON is available in the browser (`getState()`): tests assert on what is drawn, not on pixels.
3. Golden images (`cargo test -p skyview-render`): the CPU raster (tiny-skia without SIMD, fontdue with the one pinned font, integer glyph positions) draws every built-in theme and three views, byte-compared with committed PNGs. The PNG writer is our own (stored deflate), so no zlib version matters. `UPDATE_GOLDEN=1` rewrites; CI fails on a diff of `tests/golden/`.
4. Cross-toolchain: the same raster compiled to wasm32 gives the same bytes in node and in the browser (`scripts/wasm-hash.cjs`, `tests/e2e/themes.spec.ts`).
5. Browser (Playwright, `tests/e2e`): touch tap, exact drag, two-finger pinch (DevTools-protocol touch points), wheel, the accessible list, runtime theme change, CSS custom-property themes, night pixel test, React wrapper, determinism of the WebGL output between two loads, console errors. Phone-size Chromium and WebKit.
6. Not testable in CI: real iPhone GPU behaviour. `examples/index.html` has an fps counter, a scripted benchmark and a Copy results button for the owner's phone.

The WebGL2 picture is NOT a golden (GPU rasterisation differs by driver): it is covered by the state export (what was sent to the GPU) and by the pixel-level invariants (background colour, night has no G/B).

## Frame time and first load (recorded numbers, not gates)

`tests/e2e/perf.spec.ts` measures them on the packaged demo (`demo-dist`) with fixed inputs: a 120-frame pan at a 60 degree field, then a 120-frame zoom from 20 to 0.3 degrees on M31 and back. It prints the numbers and records them as report annotations; the only assertions are the deterministic ones (the order of the pack files, no frame over 5 s). Run it alone: `npx playwright test tests/e2e/perf.spec.ts`.

Measured 2026-12-16 on a laptop that was also running other work (so read them as a budget to watch, not a promise):

| Run | pan, 60 deg | zoom in to M31 | zoom out from M31 |
| --- | --- | --- | --- |
| WebKit (iPhone 13 profile, the laptop's GPU), median / p95 | 17 / 18 ms | 17 / 18 ms | 17 / 18 ms |
| Chromium (Pixel 7 profile, **software** GL: SwiftShader on the CPU), median / p95 | 100 / 117 ms | 67 / 100 ms | 83 / 100 ms |

WebKit holds one 60 Hz frame (17 ms) throughout. Chromium here has no GPU, so its numbers say how much work a frame is, not how a phone behaves; a phone's GPU is the owner's pass below. The scripted benchmark in `examples/index.html` gives the same kind of number on a real phone.

**Cost of one frame on the CPU** (measured 2026-12-17, real Safari 27 on a Mac, 1900 x 1053 at device pixel ratio 2, horizon view, the render call alone, median; "with the GPU" adds a `readPixels` wait):

| Scene | before | after | with the GPU, before and after |
| --- | --- | --- | --- |
| pan at a 90 degree field | 23 ms | 7 ms | 27 to 11 ms |
| pan at 20 degrees | 20 ms | 7 ms | 23 to 10 ms |
| zoom 90 to 3 degrees | 20 ms | 5 ms | 24 to 7 ms |

What it was: the all-sky tiles were laid out from scratch with trigonometry per point in every frame, and `f64::hypot` in WebAssembly is a software fused multiply-add. Keep the frame path free of per-point trigonometry (the view is one rotation; tile mesh points are cached as unit vectors) and of `hypot` / `mul_add`, and look up WebGL uniform locations once.

First load, same page (identical on both engines): **15.0 MB uncompressed over 18 files, about 10.2 MB gzipped** (a host that compresses; `python3 -m http.server` does not). Of that the pack is 14.1 MB (the star files 2.1 MB, the object file 0.6 MB, the sky tiles 11.7 MB: base 0.15 MB, order 6 and 7 tiles 7.3 MB, the order 8 framing-target detail 4.2 MB), the wasm 0.49 MB, the JS 0.1 MB, the font 0.34 MB. The picture needs only the manifest, the stars, the objects and `tiles-sky-0.svt` (0.15 MB, the whole-sky coarse base) to draw; the tile files after it are optional.

Loading order (asserted): `manifest.json`, the star files, the object, name and line files, then `tiles-sky-0.svt` (coarse), `tiles-sky-1.svt`, `tiles-sky-2.svt` (finer), each only after the first frame; a host's own finer tiles follow the same coarse-first rule (`hips::missing`).

## Phone checklist (the owner's pass on a real phone)

Tick each on an iPhone (Safari and from the Home Screen) and, if there is one, an Android phone. Write what you saw in the issue; "tested on simulators only" is a normal statement for everything else.

- [ ] **Home Screen**: Add to Home Screen, open it: the page fills the screen, no address bar, nothing hides under the notch or the home bar, rotating keeps the picture centred.
- [ ] **Widths**: at the narrowest phone you have (320 or 360 px) and at 390 px: header, search box, Layers button and the six bottom tabs are all reachable, each target is easy to hit (44 px), no sideways scroll.
- [ ] **M31 zoom in and out**: search M31, zoom in with a pinch until the galaxy fills the screen, then zoom out again to the whole constellation. The sharp picture stays sharp on the way out (no fall back to a blur), and nothing flashes.
- [ ] **Panning at a wide field** (60 degrees or more): drag across the Milky Way. No black or missing patches, no jagged edges, the picture keeps up with the finger (note any stutter and the phone model).
- [ ] **The online switch**: in Display, switch the online pictures on, zoom on M31, then off. On: finer tiles arrive; off: the offline picture stays, nothing breaks.
- [ ] **CDS unreachable**: with online on, put the phone in airplane mode (or block the host), keep zooming: the discreet notice appears once, the offline picture stays, and switching the network back on clears it after the next good tile.
- [ ] **Night theme**: the red theme is red only (no white flashes) while doing all of the above.
- [ ] **Battery and heat**: after five minutes of panning, the phone is not hot and the frame rate has not fallen.
