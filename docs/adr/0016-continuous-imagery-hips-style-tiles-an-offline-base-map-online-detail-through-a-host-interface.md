# 0016. Continuous imagery: HiPS-style tiles, an offline base map, online detail through a host interface

- Status: Accepted
- Date: 2026-12-16

## Context

The cutouts of ADR 0011 are 250 small pictures: each one is a bounded rectangle, and the owner found the result "boxy" next to a continuous all-sky picture (Stellarium Web). A continuous picture is a set of tiles on the HEALPix grid, as HiPS surveys are: a coarse picture of the whole sky, finer tiles where the screen is zoomed in, each tile drawn over the coarser one under it. Two limits hold: the component never talks to the internet (ADR 0008), and the data keeps its own licence (ADR 0009).

## Decision

1. **Tiles, not pictures.** The core knows a *survey*: `{id, order_min, order_max, tile_w}` and, per frame, which tiles of it the screen needs (`hips::visible`, HEALPix NESTED, the order chosen from the pixel scale so a tile pixel is at most 1.25 screen pixels), which of them the host has loaded (`Scene::tiles_ready`, with the fade of each), and which it still wants (`hips::missing`: the coarsest missing tile of each chain first, then the nearest the middle, at most 48). It draws **geometry only**: every tile is a mesh of points of the continuous HEALPix map, projected exactly, so it is right in the sky and in the horizon view. A new layer `allsky` (appended: ADR 0010).
2. **No hole, no pop, no box.** A tile is drawn over its ready ancestors (coarse first), fades in over a quarter of a second, and a tile edge whose neighbour is not there (the boundary of a sparse region, or a neighbour still loading) fades out over one mesh cell. A fine region melts into the coarse picture instead of ending in a straight line; a golden of a boundary crossing pins it. A tile that never comes (404, slow, error) never blocks a frame: the host marks it absent (nothing finer is asked for under it) or retries it after 30 s.
3. **The host supplies the pictures.** `addSurvey(def, source)` with `source(order, npix) -> Promise<ImageBitmap | Blob | bytes | null>` (null: the tile does not exist). The element decodes (the platform's decoder), uploads one texture per tile (mipmapped), at most 6 in flight, a texture memory cap of 160 MB with the least recently drawn tile evicted first (the core stops counting it as ready). The component has **no fetch code** for tiles and stores nothing.
4. **The pack carries the offline sky.** Tile files (`SVTL`, pack-format section 9, role `tiles`, optional) are loaded after the first frame, the coarse file first; the first frame never waits for imagery. The pack's own survey is id 0.
5. **Sparse pyramid, regions as data.** The base is the whole sky down to order 5 of 64 x 64 pixel tiles (HEALPix nside 2048, 103 arc-seconds a pixel), and `tools/pack/detail-regions.json` lists where finer tiles exist, each region with a reason, a centre, a radius and an order. The same mechanism lets a later pack add regions; a `detail pack` is a pack with more tile files and the same renderer.
6. **Sources, by what may be bundled (the licence decision).**
   - **Base and star-cloud regions: ESA's Gaia all-sky colour image** (DR4, 16000 x 8000, "CC BY-SA 3.0 IGO or ESA Standard Licence", credit "ESA/Gaia/DPAC", ESA page read 2026-12-16, published 2 Dec 2026). The pack uses CC BY-SA 3.0 IGO: the credit and the licence text travel with the files, and the changes (reprojection from galactic to HEALPix equatorial tiles, resampling, lossy WebP) are stated in the licence file. Order 5 (103 arc-seconds a pixel) is as fine as the 81 arc-second image goes.
   - **Fine tiles around the framing targets: the DSS2 red cutouts** we already mirror (CC BY-NC-SA 4.0, ADR 0011), reprojected from their tangent planes into HEALPix tiles of order 6 to 7 (`tiles-sky-2.svt`) as **luminance only**: grey, black where there is no plate, **no Gaia pixel in the file** (a BY-SA 3.0 IGO adaptation cannot be relicensed as NC-SA 4.0, so the two are never mixed in a file). The file is marked as an *overlay* (the header's last word, bit 0) and the renderer composites at draw time: it adds the DSS light to the Gaia base, screened and tinted by the theme (night: red only; light theme: ink multiplied over the paper), the finest ready tile of a place only, never over a finer replacing survey that is sharp there (the CDS). The median of a plate is its black level and a soft shoulder keeps a bright core from becoming one white blot.
   - **Not bundled: the CDS DSS2 colour HiPS** (`P/DSS2/color`). Its `properties` (read 2026-12-16) say `hips_status = public master clonableOnce`, `hips_license = ODbL-1.0`, `hips_copyright = CNRS/Unistra` and `obs_copyright = Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS`. In the HiPS standard `clonableOnce` lets a copy be made from the master only and the copy must not be copied again (a mirror of such a survey declares itself `unclonable`); whether that covers resampled tiles inside another project's pack is not clear, and ODbL has share-alike. Until the CDS says yes (a draft of the question is in `docs/cds-question-draft.md`, not sent), **no CDS-derived tile is published** in the pack, a release or the repository. The tiles stay in the ignored local cache, for evaluation (`build-tiles --source cds`).
7. **Online detail from the CDS is the default of the demo, with an off switch (owner decision of 2026-12-16).** The demo fetches the CDS DSS2 colour tiles itself (the `source` function it gives to `addSurvey`), direct from `alasky.cds.unistra.fr`, politely: no referrer and no credentials, at most 6 requests in flight and one new request every 40 ms, only the tiles the screen shows, no tile twice (Cache API, at most 1500 tiles), a coarser tile under a finer one while it loads. The layers sheet says in one line that the CDS sees the requests and has the off switch; the choice is kept on this device only; automated test browsers start with it off. The offline pack always works without it and gives the first frame. For skyctl the same `source` runs in the box's page with the same limits and **never during a recording**; a per-box cache on the server side is a later step. The credit stays visible in Credits: "Image: DSS2 colour, STScI/CDS (CDS HiPS), ODbL-1.0" and "Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS". Browser fetching from the CDS is not redistribution; nothing CDS-derived is bundled or released.
8. **The raw cutouts layer is gone from the demo (owner decision of 2026-12-16).** The detail lives in the overlay tiles; the demo pack no longer ships `images-dss2-red.svi` and the demo has no Pictures controls ('framing targets only' and the opacity are gone), so no rectangle is ever drawn. The cutout files stay archived in the data-sources release (they are the packer's input for the overlay tiles). The library's generic *images* role and layer `imagery` are removed from the code in the pull request that follows this one.

## Alternatives considered

- **Bundle the CDS DSS2 colour tiles (the look the owner pointed at).** Best picture, but the `clonableOnce` status and ODbL share-alike make redistribution uncertain; asking is the owner's decision, so the pack uses what we may bundle and the CDS tiles are an online option.
- **A complete high-order pyramid in the pack.** Order 7 over the whole sky is 200 000 tiles (hundreds of MB) for a sky that is mostly empty; a sparse pyramid with data-driven regions gives detail where people look.
- **Keep the cutouts (first draft of this ADR).** Reversed by the owner on 2026-12-16 once the DSS detail was in tiles, see decision 8.
- **A fetching component.** Rejected (ADR 0008): the host fetches, the component only says which tile it wants.

## Consequences

- The wasm grows by the HEALPix, tile and renderer code (measured in the pull request); the pack grows by the tile files (sizes in `docs/data-sources.md`).
- A tile file mixes nothing: the Gaia-only files (`tiles-sky-0/1`) carry CC BY-SA 3.0 IGO, the DSS file (`tiles-sky-2`) carries CC BY-NC-SA 4.0 and contains no Gaia pixel; the two are added together at draw time, so no adaptation of one licence is licensed under the other.
- The detail regions are a data file; adding one needs the sources (Gaia: free, any order up to 5; DSS: only where a cutout exists).

**Licence mixing (owner decision of 2026-12-16).** Separate tile files, DSS-only content in `tiles-sky-2`, composition at draw time (decisions 5 and 8).

**Removal of the raw-cutout layer (2026-12-16).** The `imagery` layer, its pack file in the viewer, the cutout GL and CPU programs and the wasm and JS picture API are removed; the tiles replace them everywhere. Decision 8 stands as written. The packer's plate reader and the pack format's `SVIM` parser stay (the tile maker uses the plates' WCS; old packs still load).

## Addendum (2026-12-17, the owner's decision): a DSS2 colour pack made from the CDS master; the demo asks no other server

This **replaces** the "Not bundled" bullet of decision 6 and the whole of decision 7.

**Decision.** skyview builds a separate, non-commercial colour pack from the CDS master (`alasky.cds.unistra.fr/DSS/DSSColor`, never from a mirror or another project's copy), converting each tile to WebP as it arrives (`skyview-packer fetch-colour`). The demo draws these tiles from its own server and no longer fetches from the CDS: the CDS tile source and its switch are removed. Where the folder is absent the data pack's Gaia tiles are drawn. The component's `addSurvey` stays as it is, for hosts that want a source of their own. No tile is committed to the repository.

**Why.** Switching from the Gaia base to the CDS colours while zooming was a visible jump. One picture, offline, avoids it and asks nobody for anything while the page is used.

**The terms, as read on 2026-12-17** (a reading, not legal advice):
- The survey's `properties`: `hips_status = public master clonableOnce`, `hips_license = ODbL-1.0`, `hips_copyright = CNRS/Unistra`, `obs_copyright = Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS`.
- IVOA HiPS 1.0: "clonableOnce" implies that the copy is allowed, but only from the "master" site. So the copy is made from the master, and is itself marked `unclonable`.
- https://cds.unistra.fr/legals/ (last updated 7 January 2026): "All Users must comply with the User licence specific to each Dataset." Data sets are cited with their DOI (10.26093/cds/aladin/ht9n-7r) and the CDS service. Nothing there forbids a copy.
- STScI (https://archive.stsci.edu/dss/copyright.html): the DSS data "may be used freely for all scientific, educational, and non-profit purposes", CC BY-NC-SA 4.0, "forbids the for-profit use of this data"; colour images "retain the data rights of all the original plates".

**Conditions we hold to.** A separate folder with its own licence text, manifest and credit; non-commercial; share-alike (CC BY-NC-SA 4.0 for the images, ODbL-1.0 as the CDS states for its survey; where the two differ we keep both); marked not to be cloned; the code stays MIT.

**What is left open.** The two licences are not reconciled by either publisher, and `clonableOnce` was written with whole-survey mirrors in mind. The question to the CDS (`docs/cds-question-draft.md`) is still worth sending. If the CDS or STScI objects, the folder is removed (and the variable `PUBLISH_DSS_COLOUR` unset) and the demo falls back to Gaia.

**Contents.** HiPS orders 0 to 3 for the whole sky (512 pixel tiles, 51 arcsec a pixel), orders 4 and 5 (13 arcsec a pixel) only around the framing targets of `detail-regions.json`, WebP quality 85. The CDS survey's own tiles of each order are used, so nothing is resampled. Sizes in [data-sources.md](../data-sources.md). Publication (the demo and a release archive) needs the repository variable `PUBLISH_DSS_COLOUR = 1`.

