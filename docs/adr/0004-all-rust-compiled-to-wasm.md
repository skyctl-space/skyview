# 0004. All Rust, compiled to WebAssembly; no TypeScript fallback

- Status: Accepted
- Date: 2026-12-16

## Context

The pure logic (projection, culling, label placement, hit testing, gestures) must be the same in the browser, in native tests and in the golden-image path. A TypeScript port was built during the spike and unit-tested; it ported line for line from the Rust core.

## Decision

The core and the renderers are Rust. The browser gets them as WebAssembly through `wasm-bindgen`, behind a small custom element. There is no TypeScript implementation of the logic and no fallback. The TypeScript port of the spike was dropped (it is evidence that the core ports easily, not a deliverable).

## Alternatives considered

- TypeScript only: simplest build, but a second implementation to keep in sync with Rust-side tools (the packer, a future server reader) and no shared goldens.
- Both, with fallback: double the tests and the divergence risk.

## Consequences

The toolchain (Rust, the wasm target, a pinned `wasm-bindgen-cli`) is needed to build the component, not to use a release. The wasm uses no threads and no `SharedArrayBuffer`, so it works over plain HTTP. A browser without WebAssembly or WebGL2 is not supported.
