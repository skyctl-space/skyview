# 0002. The component lives in its own repository; SkyCtl integrates a pinned release artifact

- Status: Accepted
- Date: 2026-12-16

## Context

The sky map is wanted by [SkyCtl](https://github.com/skyctl-space/skyctl) but is independent of it: it knows no mount, camera or server. The owner wants it to be the main test vehicle for the sky component, with its own tests and demo, so that SkyCtl only needs integration tests.

## Decision

The component is the repository `skyctl-space/skyview`. A pushed tag `vX.Y.Z` builds `skyview-X.Y.Z.tgz` (wasm, JS glue, `sky-view.js`, `sky-view.d.ts`, the font, the licences, `SHA256SUMS`) plus its `.sha256` as GitHub release assets. SkyCtl pins a release (version, URL, size, sha256 in a manifest), verifies the download and copies the files into its web build. SkyCtl's CI then needs neither the Rust wasm target nor `wasm-bindgen-cli`. See [integration](../integration.md).

## Alternatives considered

- A crate or folder inside the SkyCtl repository: couples the release cycles and puts the wasm toolchain into SkyCtl's CI.
- An npm package: SkyCtl vendors its binary dependencies by manifest and sha256 already; one mechanism is enough.

## Consequences

The component has its own CI, goldens and demo ([ADR 0006](0006-testability-first.md)). A change needed by SkyCtl is a release here first. The public API ([api](../api.md)) is the contract and must be versioned with care; it is pre-0.1 and will change.
