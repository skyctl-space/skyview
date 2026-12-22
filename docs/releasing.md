# Releasing skyview

A release is a pushed tag `vX.Y.Z` on a commit of `main` (a tag with a `-`, such as `v0.1.0-beta.2`, is published as a GitHub pre-release). The tag is pushed by the owner (tags `v*` are protected by a ruleset); nothing in this repository pushes one.

## What a release contains

Three files and a checksum list, attached to the GitHub release and nowhere else:

| File | What it is | Licence |
|---|---|---|
| `skyview-X.Y.Z.tgz` | the code: `skyview_wasm_bg.wasm`, `skyview_wasm.js`, `sky-view.js`, `sky-view.d.ts`, the font, the licence texts, `SHA256SUMS` | MIT (the font: Bitstream Vera / DejaVu) |
| `skyview-pack-X.Y.Z.tgz` | the data pack ([format](pack-format.md)): `manifest.json`, the star, name, line, object and tile files, `licenses/` | per file (`spdx` in the manifest); the star data is ESA CC BY-NC 3.0 IGO, non-commercial |
| `skyview-pack-deep-X.Y.Z.tgz` | the optional deep star pack ([deep stars](deep-stars.md)): stars of magnitude 9 to 12 near the ecliptic and the framing targets, its own `manifest.json` | the star data is ESA CC BY-NC 3.0 IGO, non-commercial |
| `skyview-artifact.json` | the one list a host pins (below) | MIT |
| `SHA256SUMS` | sha256 of the two archives and of `skyview-artifact.json` | |

The code and the pack are separate archives so that the MIT code never travels with data under other terms.

### `skyview-artifact.json`

```json
{
  "format": "skyview-artifact", "format_version": 1, "name": "skyview", "version": "0.1.0", "commit": "<sha of the tagged commit>",
  "licence_note": "...",
  "archives": [ {"path": "skyview-0.1.0.tgz", "contains": "code/"}, {"path": "skyview-pack-0.1.0.tgz", "contains": "pack/"} ],
  "pack": { "pack_version": "2026.12.1", "format_version": 1 },
  "files": [ {"path": "code/skyview_wasm_bg.wasm", "sha256": "...", "bytes": 0, "spdx": "MIT"},
             {"path": "pack/stars-L0.svs", "sha256": "...", "bytes": 0, "spdx": "CC-BY-NC-3.0-IGO"} ]
}
```

Every file of both archives is listed with its sha256, size and licence (SPDX id). A host that pins a release pins the sha256 of `skyview-artifact.json` (and of the two archives): the manifest then fixes every byte. SkyCtl's fetch script downloads the three files, compares the sha256 values with its pin, checks the attestation (below), unpacks, and compares every file with the manifest. The pack's own `manifest.json` is the same list for the pack alone ([pack format](pack-format.md)); `scripts/release-manifest.mjs` re-checks it against the files when it builds the artifact manifest.

## How a release is built

`.github/workflows/release.yml` has two jobs.

1. **build** (read-only token, no credentials kept in the checkout) runs all the third-party code: it refuses a tag that is not `vX.Y.Z` or whose commit is not an ancestor of `origin/main`; runs `cargo fmt`, `clippy`, `cargo test` and the goldens; builds the wasm; checks the licence texts; fetches the pack sources (from the mirror release, each file checked against its pin), builds the pack twice and compares the bytes; writes the archives and `skyview-artifact.json`; uploads them as a workflow artifact.
2. **publish** (the only job with `contents: write`, in the environment `release`, whose required reviewer is the owner) runs none of that code: it downloads the artifact, checks it against `SHA256SUMS`, makes a build-provenance attestation (`actions/attest-build-provenance`) and creates the release.

The browser tests (Playwright) are not run again in the release: CI runs them on every change to `main`, and the commit must be on `main`. Check that CI was green on the commit before pushing the tag.

Verify a download: `sha256sum --check SHA256SUMS` and `gh attestation verify skyview-X.Y.Z.tgz --repo skyctl-space/skyview`.

## Cutting v0.1.0 (the first release: owner only)

One-time set-up, in the repository settings:

- Settings, Environments: create `release`, add the owner as a required reviewer (without it `publish` still runs but nothing waits for a click).
- Tag ruleset for `v*` stays as it is (only the owner creates them).

Then, from a clean checkout of `main` at the commit CI has passed on:

```sh
git switch main && git pull
git log -1 --format=%H            # the commit; check CI is green on it
git tag -s v0.1.0 -m "skyview 0.1.0"   # or -a if you do not sign
git push origin v0.1.0
```

Open the run in the Actions tab, wait for `build`, then approve `publish`. Afterwards: `gh release view v0.1.0`, download the three files and run the verification above, and record the sha256 of `skyview-artifact.json` where the host pins it (SkyCtl: its vendor manifest). A tag that fails (not on `main`, a test fails) creates nothing: fix, and cut the next patch number; never move or reuse a tag.

With the repository variable `PUBLISH_DSS_COLOUR` set to `1`, the release also carries `skyview-colour-X.Y.Z.tgz` (the DSS2 colour tiles, a separate non-commercial pack, ADR 0016 addendum) and the demo serves them. Without the variable neither does.

The demo's `pack/` is pinned by hosts (SkyCtl downloads it by sha256), so `scripts/package-demo.sh` refuses to build when its manifest differs from `tools/pack/published-pack.sha256`. With the colour tiles the page reads a second pack at `pack/<version>-nodetail/`.
