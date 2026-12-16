# Data sources

Every catalogue the pack builder (`crates/skyview-packer`, inputs in [`tools/pack/sources.json`](../tools/pack/sources.json)) uses or refused, the licence **as read at the source on 2026-12-16**, and the decision. A licence reading is not legal advice. A source without an explicit licence id on the allow-list stops the build (fail closed), and `scripts/check-licences.mjs` checks the same in CI.

## Included

| Source | Used for | Licence (as stated) | File in the pack | Notes |
|---|---|---|---|---|
| OpenNGC v20260501 (M. Verga) | 13,371 deep-sky objects (NGC, IC, Messier, addendum; `Dup` and `NonEx` rows dropped) | CC BY-SA 4.0 (README of the release, `.reuse/dep5`, `LICENSES/CC-BY-SA-4.0.txt`) | `objects.svo`, **its own file**, with `licenses/CC-BY-SA-4.0-OpenNGC.txt` | The converted file is an adaptation: CC BY-SA 4.0, attribution and the statement of changes in the manifest. Nothing else is merged into it. |
| d3-celestial (O. Frohn), commit 7e720a3 | 88 constellation figures, boundaries, English names and label positions | BSD-3-Clause (repository LICENSE) | `lines.svl` + `licenses/BSD-3-Clause-d3-celestial.txt` | **Flagged:** the data readme credits the IAU constellation page (figures) and VizieR VI/49, Davenhall and Leggett 1989 (boundaries) and states no terms for them; the figure vertices are star positions that come from Hipparcos-era catalogues. Only the coordinates are used. Owner decision pending. |
| IAU Catalog of Star Names (WGSN) | 449 named stars (position, V magnitude, Hipparcos number) and their proper names | "released under Creative Commons Attribution", stated in the file header (no version named; 4.0 assumed) | `stars-named.svs`, `names.svn` + `licenses/CC-BY-IAU-WGSN.txt` | **Flagged:** the file does not say which catalogue its positions and magnitudes come from. |
| Synthetic star field (generated) | 130,000 placeholder stars to magnitude 9, from a fixed seed | CC0 (no third-party content) | `stars-L0.svs`, `stars-L1.svs`, marked `"synthetic": true`, with a `notice` in the manifest | **Not a real sky.** The demo says so on screen. It is replaced by a real catalogue without code changes (see below). |

## Excluded

| Source | Licence as read | Decision |
|---|---|---|
| Hipparcos and Tycho Catalogues (ESA) | "distributed under the CC BY-NC 3.0 IGO licence" (cosmos.esa.int/web/hipparcos/catalogues) | excluded: non-commercial |
| Gaia DR3 (ESA) | "Gaia data are distributed under the CC BY-NC 3.0 IGO license" (cosmos.esa.int/web/gaia-users/license). The planning notes said CC BY-SA 3.0 IGO: that does not match the page. Being verified against primary sources. | excluded |
| HYG database | CC BY-SA, but it merges Hipparcos (non-commercial terms) | excluded |
| d3-celestial `stars.*.json` | derived from XHIP (a Hipparcos compilation) | excluded |
| Tycho-2 | the ESA Tycho-2 page states no licence; a NASA data.gov record lists "US government works" for a copy, which does not bind the producers; CDS says commercial use depends on the origin | excluded, **owner question** |
| Yale Bright Star Catalogue 5 | the ADC ReadMe states no copyright or licence; 9,096 stars to magnitude 6.5 only | excluded, **owner question** |
| Stellarium / Stellarium Web Engine | clean-room rule, [ADR 0003](adr/0003-mit-licence-public-repository-clean-room.md) | excluded |
| VizieR/CDS as a distributor | its licence page says the data are free for scientific use and that commercial use depends on each catalogue's origin; it grants no licence of its own | only used to read a ReadMe, never as a licence |

## Using a real star catalogue

Add an entry to `tools/pack/sources.json` (`kind: "stars"`, an SPDX id on the allow-list, licence name, URL and attribution) and run

```sh
skyview-packer build --cache <cache> --out <pack> --star-catalogue stars.csv --star-source <id>
```

with `stars.csv` as `id,ra_deg,dec_deg,mag,bv` (J2000, `bv` may be empty). The synthetic field and its notice disappear; layers deeper than magnitude 9 become optional files.

## Reproducing the pack

```sh
cargo build --release -p skyview-packer
skyview-packer fetch --cache .cache/skyview-pack     # downloads, checks every sha256 in sources.json
skyview-packer build --cache .cache/skyview-pack --out pack
```

Two runs give the same sha256 for every file (a test and a CI job check it). `sources.json` carries the URL and sha256 of each download; a changed download stops the build.
