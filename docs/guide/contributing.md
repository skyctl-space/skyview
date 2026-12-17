# Contributing

## The clean-room rule

Nothing from Stellarium or Stellarium Web Engine (code, data files, constellation figures, name tables, shaders) may enter this repository, and nobody who copied from it may write the same part. Data from other sources needs its licence and origin recorded first. See [ADR 0003](../adr/0003-mit-licence-public-repository-clean-room.md).

## ADRs

A decision that cuts across the code gets an ADR: copy [`adr/template.md`](../adr/template.md) to the next number, fill in Status/Date, Context, Decision, Alternatives considered and Consequences, add it to the index in `docs/adr/README.md`. Never rewrite an accepted ADR: supersede it and link both ways. `node scripts/check-docs.mjs` checks the headings.

## Pull requests

One step per pull request; CI must be green (fmt, clippy, tests, goldens, wasm size budget, Playwright on Chromium and WebKit). A changed golden needs a stated reason. Say what you could not test.

## Releases and pinning

A pushed tag `vX.Y.Z` runs `release.yml` and attaches `skyview-X.Y.Z.tgz`, `skyview-pack-X.Y.Z.tgz`, `skyview-artifact.json` and `SHA256SUMS` to the GitHub release (see [releasing.md](../releasing.md)); SkyCtl pins that artifact by version, URL, size and sha256 ([integration](../integration.md), [ADR 0002](../adr/0002-own-repository-and-pinned-release-artifact.md)). The package must contain the licence files.

## Licences

skyview never pulls a wrongly licensed dependency; CI (`.github/workflows/licences.yml`, on every pull request, on main and weekly) checks:

- **Rust**: `cargo deny check` with `deny.toml`. Allowed: MIT, Apache-2.0 (also with LLVM-exception), BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, and Zlib (needed by `foldhash`, reached through `hashbrown` from `fontdue`, in the CPU-raster test build only). Everything else (GPL, AGPL, LGPL, SSPL, unknown, unlicensed) is denied; advisories and yanked crates fail; crates.io only, no git dependencies; wildcard version requirements are denied.
- **npm**: `npm run licences:prod` (production dependencies: MIT, ISC, BSD-2/3-Clause, Apache-2.0, 0BSD, CC0-1.0), `npm run licences:dev` (all dependencies; dev-only tooling may in addition use BlueOak-1.0.0 and CC-BY-3.0, which come in through the licence checker's own SPDX helper packages and ship nowhere) and `npm audit` (high or worse fails).
- **Bundled files and data**: `node scripts/check-licences.mjs`: every file under an `assets/` or `data/` folder is named in `THIRD_PARTY_LICENSES.md`; every source in a `sources.json` has a licence name, an SPDX id on the data allow-list and a licence URL; share-alike data (CC BY-SA, ODbL) must be marked `"separate_file": true` and carry its own licence file, so the stars and lines keep their own terms; non-commercial data (CC BY-NC) needs `"non_commercial": true`, its own file and its own licence text, and is built only with `--allow-non-commercial`; a built pack (`--pack <dir>`) is checked file by file; the release tarball and the package folder contain the licence texts. The demo's Credits panel must name every source (a Playwright test reads `sources.json`).
- **No registry in the guard**: `cargo-deny` is installed from its GitHub release at a pinned version with a sha256 check (0.22.2, bumped by hand with a new hash), not through a Docker image: a licence guard that fails on a registry outage or throttling (Docker Hub answered 401 and 429) gets ignored. No workflow uses a container image, `container:` or `services:`.
- **GitHub Actions** are pinned by full commit SHA with the version in a comment; Dependabot (weekly, grouped) updates cargo, npm and the actions.
