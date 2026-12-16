# Testing guide

The strategy and its reasons: [testing](../testing.md), [ADR 0006](../adr/0006-testability-first.md).

## Run each layer

| Layer | Command | Notes |
|---|---|---|
| Core, gestures, goldens | `cargo test --workspace --exclude skyview-wasm` | native, about a second plus compile |
| Lints | `cargo fmt --all --check`, `cargo clippy --workspace --exclude skyview-wasm --all-targets -- -D warnings` | `skyview-wasm` builds for wasm32 only |
| wasm build and size budget | `TEST=1 scripts/build-wasm.sh && scripts/assemble.sh` | CI checks the gzip budget |
| Raster equal in wasm | `node scripts/wasm-hash.cjs` | the wasm32 raster equals the native one |
| Browser | `npx playwright install chromium webkit` then `npx playwright test` | phone viewports; a few WebKit specs skip (no touch protocol) |
| Docs | `node scripts/check-docs.mjs` | links and ADR headings |

## Update goldens and review the diff

```sh
UPDATE_GOLDEN=1 cargo test -p skyview-core -p skyview-render
git diff --stat -- '**/tests/golden/'    # then look at every changed picture
```

A golden changes only on purpose: CI fails on any diff of `tests/golden/`. State the reason for each changed picture in the pull request.

## Add a gesture test

Gestures are a state machine with an injected clock (`crates/skyview-core/src/gesture.rs`). In `crates/skyview-core/tests/core.rs`, make a `View` and `Gestures`, feed `pointer_down(&view, id, x, y, t)`, `pointer_move(&mut view, ...)`, `pointer_up(&view, id, t)` and `tick(t)` with times you choose, and assert on the returned `GEvent`s and on the view. Never sleep: the clock is a number.

## Browser tests

Assert on `getState()`, events and the accessible list, not pixels; wait for a condition, never for a time. The WebGL picture is not a golden.
