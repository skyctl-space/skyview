# Contributing

## The clean-room rule

Nothing from Stellarium or Stellarium Web Engine (code, data files, constellation figures, name tables, shaders) may enter this repository, and nobody who copied from it may write the same part. Data from other sources needs its licence and origin recorded first. See [ADR 0003](../adr/0003-mit-licence-public-repository-clean-room.md).

## ADRs

A decision that cuts across the code gets an ADR: copy [`adr/template.md`](../adr/template.md) to the next number, fill in Status/Date, Context, Decision, Alternatives considered and Consequences, add it to the index in `docs/adr/README.md`. Never rewrite an accepted ADR: supersede it and link both ways. `node scripts/check-docs.mjs` checks the headings.

## Pull requests

One step per pull request; CI must be green (fmt, clippy, tests, goldens, wasm size budget, Playwright on Chromium and WebKit). A changed golden needs a stated reason. Say what you could not test.

## Releases and pinning

A pushed tag `vX.Y.Z` runs `release.yml` and attaches `skyview-X.Y.Z.tgz` and its `.sha256` to the GitHub release; SkyCtl pins that artifact by version, URL, size and sha256 ([integration](../integration.md), [ADR 0002](../adr/0002-own-repository-and-pinned-release-artifact.md)). The package must contain the licence files.
