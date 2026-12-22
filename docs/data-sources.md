# Data sources

Every catalogue the pack builder (`crates/skyview-packer`, inputs in [`tools/pack/sources.json`](../tools/pack/sources.json)) uses or refused, the licence **as read at the source on 2026-12-16**, and the decision. A licence reading is not legal advice. A source without an explicit licence id on the allow-list stops the build (fail closed), and `scripts/check-licences.mjs` checks the same in CI.

## Included

| Source | Used for | Licence (as stated) | File in the pack | Notes |
|---|---|---|---|---|
| OpenNGC v20260501 (M. Verga) | 13,371 deep-sky objects (NGC, IC, Messier, addendum; `Dup` and `NonEx` rows dropped) | CC BY-SA 4.0 (README of the release, `.reuse/dep5`, `LICENSES/CC-BY-SA-4.0.txt`) | `objects.svo`, **its own file**, with `licenses/CC-BY-SA-4.0-OpenNGC.txt` | The converted file is an adaptation: CC BY-SA 4.0, attribution and the statement of changes in the manifest. Nothing else is merged into it. |
| Lynds' Catalogue of Dark Nebulae (B. T. Lynds 1962, ApJS 7, 1), CDS VII/7A, fetched from the CfA VizieR mirror 2026-12-18 | 1,787 dark nebulae (the table has 1,791 records, 4 without an LDN number): name "LDN n", position (B1950 moved to J2000), size as the diameter of the circle of the catalogued area, opacity class 1 to 6, Barnard cross-references as names; no magnitude | **Not confirmed.** The ReadMe states no licence and no copyright; the owner decided on 2026-12-18 to bundle it, holding that it is an old, published catalogue listed in books. Not confirmed in writing by anyone. | `objects-nebulae.svo` (its own file) with `licenses/NOTICE-DATA-ldn-rcw.txt`, `spdx: LicenseRef-Terms-Unconfirmed` | Credit: Lynds B.T. 1962, ApJS 7, 1; table from the CDS VizieR catalogue VII/7A. A courtesy question to CDS is in [cds-question-draft.md](cds-question-draft.md) (not blocking). The area is the cloud's, so the outline is a circle; no shape and no angle exist. The 4 records without an LDN number are left out. |
| Rodgers, Campbell and Whiteoak H-alpha emission regions (RCW; 1960, MNRAS 121, 103), CDS VII/216, fetched from the CfA VizieR mirror 2026-12-18 | 181 emission regions of the southern Milky Way: "RCW n", position (B1950 moved to J2000), major and minor axis in arc-minutes, NGC, IC and Gum cross-references as names; no magnitude, no angle | **Not confirmed**, as above (the ReadMe's only terms are a credit note: the electronic version was prepared by R. Bruton from the Royal Astronomical Society's paper) | the same file and licence text | Credit: Rodgers A.W., Campbell C.T., Whiteoak J.B. 1960, MNRAS 121, 103; table from the CDS VizieR catalogue VII/216. The brightness class (vb, b, m, f) and the other survey codes (HS, BBW, E) are not carried. |
| d3-celestial (O. Frohn), commit 7e720a3 | 88 constellation figures, boundaries, English names and label positions | BSD-3-Clause (repository LICENSE) | `lines.svl` + `licenses/BSD-3-Clause-d3-celestial.txt` | **Flagged:** the data readme credits the IAU constellation page (figures) and VizieR VI/49, Davenhall and Leggett 1989 (boundaries) and states no terms for them; the figure vertices are star positions that come from Hipparcos-era catalogues. Only the coordinates are used. Owner decision pending. |
| IAU Catalog of Star Names (WGSN) | 449 named stars (position, V magnitude, Hipparcos number) and their proper names | "released under Creative Commons Attribution", stated in the file header (no version named; 4.0 assumed) | `stars-named.svs`, `names.svn` + `licenses/CC-BY-IAU-WGSN.txt` | **Flagged:** the file does not say which catalogue its positions and magnitudes come from. |
| Hipparcos (ESA 1997, CDS I/239) | stars brighter than V = 9, positions moved from J1991.25 to J2000 | CC BY-NC 3.0 IGO, credit "ESA" (cosmos.esa.int/web/hipparcos/catalogues; CDS ReadMe: `License: CC-BY-NC-3.0 IGO`), read 2026-12-16 | `stars-L0.svs`, `stars-L1.svs` and `licenses/LICENSE-DATA-stars-ESA.txt`, marked `non_commercial` | Its own files, never merged into the others. Downloaded from the CfA VizieR mirror (a byte copy of CDS; the CDS pages were down on 2026-12-16). |
| Tycho-2 (Hog et al. 2000, CDS I/259) | stars brighter than V = 9 that have no Hipparcos number; V and B-V made from BT and VT | CC BY-NC 3.0 IGO per the CDS ReadMe, read 2026-12-16 | the same star files | The ESA Tycho-2 page states no licence; a 2015 e-mail grant by the lead author is more permissive. The stricter reading is followed. |
| DSS2 red (STScI/MAST, plates Caltech/Palomar and AAO/UK SERC), cutouts from the STScI service | 248 cutouts of 256 x 256 px: Messier, Caldwell and the 30 brightest planetary nebulae | CC BY-NC-SA 4.0, read 2026-12-16 at archive.stsci.edu/publishing/data-use: "may be used freely for all scientific, educational, and non-profit purposes … covered under the Creative Commons Attribution-NonCommercial-ShareAlike license (CC BY-NC-SA 4.0); note that this license … forbids the for-profit use of this data." | `images-dss2-red.svi` and `licenses/LICENSE-DATA-images-DSS2.txt`, marked `non_commercial`, optional | Its own file (an adaptation, so CC BY-NC-SA as a whole). Credit: "Credit: Digitized Sky Survey (DSS2 red), STScI/NASA. Plates: POSS-II (c) California Institute of Technology and UK Schmidt (c) Anglo-Australian Observatory Board / UK SERC/PPARC, distributed by agreement. CC BY-NC-SA 4.0. Cutouts resampled and re-encoded by skyview." STScI's separate acknowledgements text could not be retrieved (its page leads to the Data use page): **flagged**. |
| Synthetic star field (generated, tests only) | placeholder stars from a fixed seed (`--synthetic-stars N`) | CC0 (no third-party content) | marked `"synthetic": true`, with a `notice` in the manifest | **Not a real sky.** For tests and goldens only. |

### Demo landscapes (not in the pack)

Two panoramas in `demo/landscapes/` for the demo's Landscape control; the component and the pack do not contain them. Listed with hashes and the originals' md5 in [`tools/landscapes/sources.json`](../tools/landscapes/sources.json).

| Source | Used for | Licence (as stated) | Notes |
|---|---|---|---|
| Poly Haven, HDRI "Dikhololo Night" (Greg Zaal), polyhaven.com/a/dikhololo_night | a savanna at night, 4096 x 1024 WebP, 90 degrees of altitude | CC0 | licence page read 2026-12-16 |
| Poly Haven, HDRI "Moonless Golf" (Greg Zaal), polyhaven.com/a/moonless_golf | a golf course at night, 4096 x 1024 WebP | CC0 | same |

Quoted from polyhaven.com/license (read 2026-12-16): "Our assets are all licensed as CC0, which is effectively Public Domain even in jurisdictions that do not support the Public Domain." and "You can redistribute them, share them around, include them when sharing your own work, or even in a product you sell." and "You do not need to give credit or attribution when using them (although it is appreciated)." The originals came from the documented API (`api.polyhaven.com`, an identifying User-Agent, one file at a time); the site's terms forbid scraping. The credit is given although CC0 does not require it, and the files say they are modified (`tools/landscapes/build.py`: a band of 90 degrees around the horizon, scaled, the sky faded out above 4 degrees of altitude, lossy WebP with alpha at quality 80). Sizes: 483,034 and 89,930 bytes, 573 KB together. Not chosen: ESO and NASA/JPL panoramas (not needed for the demo), Unsplash and Pexels (their terms do not allow redistribution in a pack).

### Orbital elements (not in the pack, not bundled)

The satellite and comet layers draw what the **host** feeds ([integration](integration.md#feeding-satellites-and-comets)); skyview ships and fetches no element data, and the demo bundles none (it has a file chooser for the person's own files). Reasons, as read on 2026-12-17:

| Source | Licence or terms (as stated) | Decision |
|---|---|---|
| CelesTrak GP data (OMM, TLE), celestrak.org | the usage policy (celestrak.org/usage-policy.php, updated 2026 Nov 16) asks applications to download only the data they need, once per update (every 2 hours for the GP data), to prefer compressed responses; **it states no licence for redistributing a copy** | not bundled: no redistribution grant was found, and an element set is stale in days; a host fetches by its own policy |
| Space-Track (18th/19th Space Defense Squadron) | an account and user agreement are required | not used |
| Minor Planet Center comet elements (`CometEls.txt`) | the MPC's terms for automated download and redistribution were **not checked**; an automated request from this project was refused earlier (HTTP 403) | not bundled; a host reads the terms first |
| The SGP4 verification set (AIAA 2006-6753, D. Vallado, CelesTrak) | published with the paper to let others check their implementations | **22 rows of numbers** (no source code) are in `crates/skyview-core/tests/data/sgp4-verification.txt` with the paper cited at the top of the file |

## Excluded

| Source | Licence as read | Decision |
|---|---|---|
| Gaia DR3 (ESA) | "Gaia data are distributed under the CC BY-NC 3.0 IGO license" (cosmos.esa.int/web/gaia-users/license), credit "ESA/Gaia/DPAC". The planning notes said CC BY-SA 3.0 IGO: that does not match the page. | later, as optional deeper layers under the same terms |
| HYG database | CC BY-SA, but it merges Hipparcos and Tycho-2 data; the ESA files are used directly | excluded |
| d3-celestial `stars.*.json` | derived from XHIP (a Hipparcos compilation) | excluded |
| Pan-STARRS1 | no licence statement found (an acknowledgement text only), read 2026-12-16 | not bundled; an online source at most |
| Yale Bright Star Catalogue 5 | the ADC ReadMe states no copyright or licence; 9,096 stars to magnitude 6.5 only | excluded, **owner question** |
| Stellarium / Stellarium Web Engine | clean-room rule, [ADR 0003](adr/0003-mit-licence-public-repository-clean-room.md) | excluded |
| VizieR/CDS as a distributor | its licence page says the data are free for scientific use and that commercial use depends on each catalogue's origin; it grants no licence of its own | only used to read a ReadMe, never as a licence |

## The star files and their licence

`skyview-packer build` makes the star files from the ESA catalogues and refuses to run without `--allow-non-commercial`: the flag is the explicit acknowledgement that those files are CC BY-NC 3.0 IGO. The sizes and counts are in the pack's `manifest.json`. This is not legal advice; the sources and what was read are above and in `tools/pack/sources.json`.

## The sky pictures (DSS2 red)

`skyview-packer fetch-images` asks STScI's cutout service (`https://archive.stsci.edu/cgi-bin/dss_search`, survey `poss2ukstu_red`, FITS, gzip) for each object of the plan, **one request at a time, with a 1.5 second pause, a User-Agent that names only the tool (`skyview-packer (github.com/skyctl-space/skyview)`)** and no personal detail, and keeps the answer under the cache folder (ignored by git). The service states a 60 arc-minute maximum and no rate limit; the pause is ours. `tools/pack/dss2-red-cutouts.json` lists every request and the sha256 of the decompressed FITS: a changed answer stops the build, like the other downloads. An object the service cannot answer is recorded as `missing` and left out (the build says so). `skyview-packer build --allow-non-commercial` adds `images-dss2-red.svi` (without it: `--no-images`).

**Which objects, and the field.** Every object whose OpenNGC identifiers include `M n` (Messier) or `C n` (Caldwell), plus the 30 planetary nebulae (OpenNGC type `PN`, with a V or B magnitude, not already in those lists) with the lowest magnitude. The field of the cutout is twice the major axis, clamped to 6 to 60 arc-minutes (6 if the size is unknown). The set is small enough to bundle and covers what people frame; fainter objects are for a later, optional pack.

**WebP quality.** `--webp-quality Q` (default 75). The measured trade-off on the real set is in the table below 

Measured on the real set (247 cutouts of 256 x 256, read 2026-12-16; the image file alone, the star, object and line files are 2.8 MB more):

| `--webp-quality` | images file (bytes) | per picture | note |
|---|---|---|---|
| 30 | 3,265,771 | 12.9 KB | |
| 50 | 4,096,471 | 16.2 KB | |
| 60 | 4,476,853 | 17.7 KB | |
| 75 | 5,090,503 | 20.1 KB | **default** |
| 85 | 6,552,819 | 25.9 KB | |
| 90 | 7,598,621 | 30.0 KB | |

Quality 75 keeps the faint stars and the galaxy arms visible at the 256 pixel size and is 5.1 MB; 50 saves 1 MB but smears faint stars, 85 and 90 add 1.5 to 2.5 MB for no visible gain at this size. The pictures range from 1.2 to 31 KB (a sparse field compresses to almost nothing, a dense globular cluster is the largest). Two builds give the same sha256 (checked). The list has 248 targets: 247 pictures, and **M 1 (NGC 1952, the Crab Nebula) has none**: the STScI service answers "the image file was not created" for it at every size tried (12, 16, 20 and 30 arc-minutes, 2026-12-16); the list records it as missing and the build says so.

## The all-sky picture (Gaia colour map, with DSS2 detail added when drawing)

The continuous background (ADR 0016) is made by `skyview-packer build-tiles` (and by `build --tiles`, which CI and the demo use).

- **Base and the Milky Way regions: ESA's Gaia all-sky colour image**, DR4, Cartesian, 16000 x 8000 pixels, 193 MB (`gaia-dr4-rgb-cartesian-16000x8000.png`, sha256 pinned in `tools/pack/sources.json` and in the packer; `skyview-packer fetch-gaia` asks the mirror release first, then `media.esa.int`, one file, user agent `skyview-packer (...)`). Licence (ESA page, published 2 Dec 2026, read 2026-12-16): "CC BY-SA 3.0 IGO or ESA Standard Licence", credit "ESA/Gaia/DPAC"; ESA's terms for images (https://www.esa.int/terms-and-conditions/terms-and-conditions-for-images-and-videos, section iv): "Some images or videos available on the ESA Website are licensed under Creative Commons (CC BY-SA 3.0 IGO) licence." and "Such images or videos shall be used in accordance with the terms and conditions of such licence" (https://creativecommons.org/licenses/by-sa/3.0/igo/). The pack uses CC BY-SA 3.0 IGO; the licence text and the statement of changes are in `licenses/LICENSE-DATA-sky-gaia.txt`. The map is in galactic coordinates (the galactic centre in the middle, longitude growing to the left); the packer rotates it to the equatorial ICRS frame with the IAU matrix, checked in `tests/gaia.rs` against Sgr A*, both poles, the Magellanic Clouds and the Orion Nebula.
- **Detail around the framing targets: the DSS2 red cutouts** of the section above, reprojected from their tangent planes into tiles of orders 6, 7 and 8 (51, 26 and 13 arcsec a pixel) as **luminance only, with no Gaia pixel in them** (CC BY-NC-SA 4.0, own file `tiles-sky-2.svt`, marked as an overlay). The viewer adds that light to the Gaia base when it draws, so the Gaia files stay CC BY-SA 3.0 IGO alone. The raw cutouts are no longer drawn or shipped in the pack; they stay in the mirror as the packer's input. Order 8 was added 2026-12-16: `tiles-sky-2.svt` grew from 0.99 MB to 4.17 MB and the whole pack from 11.0 to 14.1 MB (two builds give the same sha256, checked); the file is an optional, lazily loaded tile file (after the first frame, base first).
- **Where the detail is** is data: `tools/pack/detail-regions.json` (a reason, a centre, a radius and an order per region, and one region of kind `targets`). **The Milky Way core is not a region**: it is as sharp as its source already (the Gaia image is 81 arcsec a pixel, the base is order 5 at 103), and a finer picture would need another licensed source (the CDS colour HiPS is not bundled; DSS2 cutouts exist only for the framing targets). A new source is a decision for the owner.
- **The colour pack (a separate folder).** See the next section. It is not part of the data pack: `build --tiles` still makes the Gaia tiles and the DSS2 red detail, which are what is drawn where the colour folder is absent.

## The DSS2 colour pack (separate, non-commercial)

`skyview-packer fetch-colour --out <dir>` copies tiles of the CDS DSS2 colour HiPS (`P/DSS2/color`, doi:10.26093/cds/aladin/ht9n-7r) **from the CDS master** (`https://alasky.cds.unistra.fr/DSS/DSSColor`), one request at a time and at most 4 a second, with the User-Agent `skyview-packer (github.com/skyctl-space/skyview)` and no personal detail. Each JPEG is checked against `tools/pack/dss2-color-hips.json`, re-encoded as WebP (quality 85) and thrown away; a tile that is there is not asked for again. Licence: STScI images CC BY-NC-SA 4.0, the CDS HiPS states ODbL-1.0; non-commercial; `hips_status = public partial unclonable` in our copy; the text is `LICENSE-DATA-sky-DSS2-colour.txt` in the folder. Credit: "Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS". Decision and quoted terms: ADR 0016, addendum.

**Builds do not ask the CDS.** The folder is kept as one archive on this repository's own pre-release (`dss2-colour-tiles-2026-12`), pinned by size and sha256 in `tools/pack/colour-tiles.json`; the demo and release builds fetch it with `scripts/fetch-colour-tiles.sh`. Only when the tile list changes: `scripts/update-colour-tiles.sh <new tag>` (the one step that runs `fetch-colour`), then publish the archive with the command it prints.

Folder: `manifest.json`, `properties`, the licence text, `Norder{k}/Dir{d}/Npix{n}.webp`. A host serves it as static files and gives the component a survey whose `source` reads them (`demo/src/main.ts`, `addColour`). The CDS notes that 11 blue plates, mainly in the galactic plane, are missing (red only there).

Sizes (measured 2026-12-17; 3,563 tiles, 83.1 MB of WebP at quality 85):

| HiPS order | arcsec a pixel | coverage | tiles | MB at q85 |
|---|---|---|---|---|
| 0 to 2 | 412 to 103 | whole sky | 252 | 2.0 |
| 3 | 51 | whole sky | 768 | 6.7 |
| 4 | 26 | framing targets | 1,047 | 20.2 |
| 5 | 13 | framing targets | 1,496 | 54.2 |

Order 3 over the whole sky at quality 60 / 75 / 85 is 2.7 / 3.6 / 6.7 MB (the CDS JPEGs: 33.4 MB). Order 4 over the whole sky, estimated from a random sample of 100 of its 3,072 tiles, would be 19 / 25 / 45 MB (JPEG 177 MB); it is not included. A visitor downloads only the tiles the screen shows.


## The deep star pack (a separate archive)

The same two ESA catalogues, read down to V = 12 for the ecliptic band and the discs around the framing targets, are the optional `skyview-pack-deep` archive (`skyview-packer build-deep`): sizes, sky and the opt-in are in [deep stars](deep-stars.md). No new source, no new download.

## Using another star catalogue

Add an entry to `tools/pack/sources.json` (`kind: "stars"`, an SPDX id on the allow-list, licence name, URL and attribution) and run

```sh
skyview-packer build --cache <cache> --out <pack> --star-catalogue stars.csv --star-source <id>
```

with `stars.csv` as `id,ra_deg,dec_deg,mag,bv` (J2000, `bv` may be empty). Layers deeper than magnitude 9 become optional files.

## Where the source files come from

Every file above is mirrored, exactly as fetched, in the public release `data-sources-2026-12` of this repository ([ADR 0015](adr/0015-source-files-are-mirrored-in-a-release-with-pinned-hashes.md)): the downloads (Hipparcos, Tycho-2, the IAU star names, the d3-celestial files, OpenNGC), the 247 DSS2 red cutouts (one asset each), the licence texts, `SHA256SUMS` and `README-data-sources.md` (each file, its source URL, the licence quoted, the reading date, the non-commercial notice). The release is not trusted, only checked: `tools/pack/sources.json` and `dss2-red-cutouts.json` pin every sha256.

- `skyview-packer fetch` and `fetch-images` ask the release first. A file the release does not have is fetched from the original source and the packer says so. A release file with the wrong hash is an error (the file is deleted, never used).
- `--upstream-only` asks only the original sources (for refreshing); `--mirror URL` or `SKYVIEW_MIRROR` uses another place (a local folder served over http, for tests).
- To refresh or add a file: change the pin in a pull request (`fetch --record`), run `scripts/update-data-sources.sh`, which fetches from the sources, verifies, stages the files and **prints** the `gh release create` or `gh release upload` command; the owner runs it. The script never changes a release.
- The data keeps its licence: ESA CC BY-NC 3.0 IGO and DSS CC BY-NC-SA 4.0 are non-commercial. Not legal advice.

## Reproducing the pack

```sh
cargo build --release -p skyview-packer
skyview-packer fetch --cache .cache/skyview-pack     # downloads, checks every sha256 in sources.json
skyview-packer fetch-images --cache .cache/skyview-pack   # the DSS2 red cutouts (slow: one request at a time)
skyview-packer build --cache .cache/skyview-pack --out pack --allow-non-commercial
```

Two runs give the same sha256 for every file (a test and a CI job check it). `sources.json` carries the URL and sha256 of each download; a changed download stops the build.
