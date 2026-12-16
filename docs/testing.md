# Test strategy

1. Pure core (`cargo test -p skyview-core`): projection round trip, drag/pinch anchor exactness, hit test, label overlap at several font sizes, FOV rectangle at any rotation and declination, bodies, layers, themes, pack round trip, the gesture state machine (tap, long press by an injected clock, drag, pinch). No browser, no GPU, about 0.2 s.
2. State export: `DrawList::to_json()` is a golden (`crates/skyview-core/tests/golden/*.json`) and the same JSON is available in the browser (`getState()`): tests assert on what is drawn, not on pixels.
3. Golden images (`cargo test -p skyview-render`): the CPU raster (tiny-skia without SIMD, fontdue with the one pinned font, integer glyph positions) draws every built-in theme and three views, byte-compared with committed PNGs. The PNG writer is our own (stored deflate), so no zlib version matters. `UPDATE_GOLDEN=1` rewrites; CI fails on a diff of `tests/golden/`.
4. Cross-toolchain: the same raster compiled to wasm32 gives the same bytes in node and in the browser (`scripts/wasm-hash.cjs`, `tests/e2e/themes.spec.ts`).
5. Browser (Playwright, `tests/e2e`): touch tap, exact drag, two-finger pinch (DevTools-protocol touch points), wheel, the accessible list, runtime theme change, CSS custom-property themes, night pixel test, React wrapper, determinism of the WebGL output between two loads, console errors. Phone-size Chromium and WebKit.
6. Not testable in CI: real iPhone GPU behaviour. `examples/index.html` has an fps counter, a scripted benchmark and a Copy results button for the owner's phone.

The WebGL2 picture is NOT a golden (GPU rasterisation differs by driver): it is covered by the state export (what was sent to the GPU) and by the pixel-level invariants (background colour, night has no G/B).
