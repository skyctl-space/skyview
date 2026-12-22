# 0005. Renderer A1: our own WebGL2 through web-sys, behind a pure core

- Status: Accepted
- Date: 2026-12-16

## Context

A spike compared drawing stacks for the sky map, with testability as the first criterion. All numbers below are from the spike, on a loaded Mac with headless browsers; **no iPhone has run them yet** (the demo page has a benchmark for the owner's phone).

## Decision

The core builds a `DrawList` (what to draw, with no astronomy in it). Two backends draw it: our own WebGL2 renderer through `web-sys` (stars and discs on the GPU; labels, bodies, selection and crosshair on a 2D canvas overlay), and a CPU raster (tiny-skia plus one embedded font) used for golden images.

Evidence from the spike:

| | A1: own WebGL2 | wgpu (WebGL2 backend) |
|---|---|---|
| release wasm, raw / gzip | 219 KB / 96 KB | 2.09 MB / 817 KB (8.5 times larger) |
| JS glue gzip | 5.4 KB | 11 KB |
| first frame, headless WebKit | 137 ms | 236 ms |
| frame rate, headless WebKit (typical, stress) | about 60 fps, 60 fps | 60 fps, 60 fps |
| wasm CPU per frame in WebKit, mean (typical, stress) | 0.25 ms, 0.52 ms | 2.4 ms, 4.4 ms (one run each) |

The renderer is about 120 lines. A size budget in CI keeps the wasm at most 150,000 bytes gzip (raised to 160,000, then with imagery to 170,000 (ADR 0011), then with the typed-coordinates core to 175,000 (about 3 KB for the parser and formatters; accepted by the owner 2026-12-16), then with user objects, the observation list and pick-a-point (ADR 0014) to 182,000: measured 177,900, the owner accepted it 2026-12-16), then, by the owner's decision of 2026-12-16 (the wasm is small next to the images), to 300,000 as a tripwire for accidents, not a target: measured 181,647 with the soft cutouts, 205,392 with the all-sky tiles (ADR 0016: HEALPix maths, tile selection, tile drawing in both backends). Each pull request still reports the real number, and what matters for a phone is the total transfer (wasm, pack, tiles) and the time to the first frame. The glue stays at most 12,000.

## Alternatives considered

- **wgpu**: works, but its WebGL2 backend brings nothing we need, costs size and has API churn. Kept as a later option only for WebGPU compute or 3D. WebGPU on iOS Safari: not checked.
- **GPUI**: dropped by the owner (one canvas and one window on the web, no web accessibility, threads need nightly and HTTPS, no pinch found in its web event code). Not measured.
- **egui**: a UI toolkit, not a map renderer. Not built.
- **TypeScript**: dropped ([ADR 0004](0004-all-rust-compiled-to-wasm.md)).

## Consequences

We own the GL code: context loss recovery (a page backgrounded on mobile Safari) is not done yet; point-sprite size limits differ per GPU, so large objects are drawn on the overlay; the 2D overlay is a second composited layer. The WebGL picture is not a golden ([ADR 0006](0006-testability-first.md)).

**Size pass (issue #23).** The release wasm measured 286,415 bytes gzip (glue 11,209) on main after #74; with `opt-level = "z"` (was `"s"`), `wasm-opt -Oz --converge` and the producers and target-features sections stripped it is 259,053 (-27,400, -9.6%), the glue unchanged. Measured, not assumed: the CPU time of building the draw list (the Rust side of a frame, 150 calls at 90, 40 and 5 degrees in WebKit) was 1.45 to 1.64 ms with `s` and 1.22 to 1.47 ms with `z`, and the frame time in the perf spec did not move; the CPU raster's pixel hashes in wasm are identical to before. Not worth it (measured): `opt-level` per dependency (under LTO it moves 400 bytes), the other wasm-opt flags (`--inlining-optimizing`, `--low-memory-unused`, `--zero-filled-memory`: 1,100 bytes more). `panic = "abort"`, LTO and one codegen unit were already on. Left alone: removing serde_json (the bigger saving, but a rewrite of every JSON boundary).
