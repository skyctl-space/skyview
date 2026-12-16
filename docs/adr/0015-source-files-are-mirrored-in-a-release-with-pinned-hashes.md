# 0015. Source files are mirrored in a release with pinned hashes

- Status: Accepted
- Date: 2026-12-16

## Context

The pack is built from files that sit on other people's servers: the ESA catalogues (about 220 MB, from a CDS mirror that answers 504 under load), OpenNGC, the constellation files, and 247 DSS2 red cutouts (742 MB) that the STScI service makes on request, one at a time and politely. The first CI run after a change took 43 minutes (20 for the downloads, 22 for the cutouts), a run on a clean machine depends on four servers being up, and a source that changes or disappears would break every build and every contributor. The data is third-party and its licence travels with it, so it may only be copied in the open and with its licence text and credit.

## Decision

1. The source files are mirrored, **exactly as fetched**, as the assets of a public release of this repository named `data-sources-YYYY-MM` (the same pattern as skyctl's vendor SDK release: a release, a manifest, a fetch step). The release holds the downloads of `tools/pack/sources.json`, the 247 cutouts (one asset each, the gzipped FITS the service answered), the licence texts, a `SHA256SUMS` and a `README-data-sources.md` that lists every file with its source URL, the licence quoted, the reading date and the non-commercial notice (ESA CC BY-NC 3.0 IGO, DSS CC BY-NC-SA 4.0).
2. The pins stay in the repository: the sha256 of each download in `sources.json` and of each cutout's decompressed FITS in `dss2-red-cutouts.json`. The release is not trusted, only checked.
3. `skyview-packer fetch` and `fetch-images` ask the **release first**. A file the release does not have (no release yet, a new file) is fetched from the upstream URL, and the packer says so. A file the release has whose hash does not match the pin is an **error**: it is deleted, never used, never replaced silently by the upstream copy. `--upstream-only` asks only the original source (refreshing); `--record` (a new source) does the same; `--mirror URL` or `SKYVIEW_MIRROR` points at another place (a folder served locally, for tests).
4. `scripts/update-data-sources.sh` refreshes: it fetches from the upstream, verifies against the pins, stages the files with the README and `SHA256SUMS`, and **prints** the `gh release create` / `gh release upload` command. It never touches a release: publishing third-party data is the owner's act.
5. `scripts/check-licences.mjs` fails when a mirrored file has no licence entry (a source without licence fields, a download without a pinned sha256, a duplicate or path-bearing file name, a non-commercial source without its licence text).
6. CI needs no secret: the release is public. The Actions caches stay as a second layer.

## Alternatives considered

- Git LFS or committing the files: 1 GB of third-party data in the history for ever; forbidden by the repository's own rule that data keeps its own file and licence.
- One tarball of all cutouts: smaller to list, but a tar reader in the packer and a 742 MB file to re-upload when one cutout changes. One asset per cutout also lets the packer keep its per-file check.
- Only the Actions cache: it expires, it is per branch, and a contributor's machine gets nothing from it.

## Consequences

A cold build fetches about 1 GB from GitHub instead of from four servers. Measured against the real release on 2026-12-16 from a home connection: the 29 downloads (214 MB) in 65 s and the 247 cutouts (742 MB, each gunzipped and hashed) in 8 min 44 s, all from the mirror and none from the upstream; against a local copy the same work takes 2 s and 13 s, so the rest is the network. In CI (cold caches, the real release, 2026-12-16): the downloads took 12 s and the 247 cutouts 1 min 51 s in the first run, and the cutouts 8 s in a later cold run; the whole `pack` job (build the packer, fetch, build twice, check, golden) 1 min 18 s, against **43 min 24 s** before (20 min 21 s downloads, 21 min 37 s cutouts). A source change is a pull request that changes the pin, then a refresh and an upload by the owner; until the release has the new file, the packer falls back to the upstream and says so. The release is a public copy of ESA, STScI, OpenNGC and d3-celestial data: the README and the licence texts are part of it, and a takedown request is answered by deleting the asset and the pin together.
