# 0006. Testability first

- Status: Accepted
- Date: 2026-12-16

## Context

A sky map is easy to get subtly wrong (mirrored east, a label on the wrong star, a pinch that drifts) and hard to test through pixels. The owner's first criterion for the component was that it can be tested well.

## Decision

1. **A pure core** (`skyview-core`): no GL, no browser, no clock of its own; time and text measurement are arguments. Its tests run natively in about a second.
2. **A CPU raster for golden images**: tiny-skia without SIMD, fontdue with one embedded font, glyph positions rounded to integers, our own PNG writer (so no zlib version matters). The same raster compiled to wasm32 gives the same bytes in node and in the browser, and CI checks the Linux goldens (`git diff --exit-code` on `tests/golden/`). The WebGL2 picture is deliberately not a golden (GPUs differ).
3. **Gestures are a state machine** with an injected clock: tap, long press, drag and pinch are tested without a browser.
4. **Hooks and a state export instead of pixels**: `DrawList::to_json()` is a golden, `getState()` returns it in the browser, labels are an accessible list. Browser tests (Playwright, Chromium and WebKit, phone viewports) assert on that and on events, never on a time (they wait for conditions).

## Alternatives considered

- Screenshot comparison of the GPU output: differs per driver and machine.
- Only browser tests: slow, flaky, and no byte-exact reference.

## Consequences

Every renderer feature needs a `DrawList` field first. A golden changes only by an explicit `UPDATE_GOLDEN=1` and a reviewed diff. Real iPhone GPU behaviour cannot be tested in CI. See [testing](../testing.md) and the [testing guide](../guide/testing-guide.md).
