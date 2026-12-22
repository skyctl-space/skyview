# The skyview pack format, version 1

An open, documented, versioned format for the data the sky map draws: stars, deep-sky objects, star names and constellation figures. A pack is a folder (or a URL prefix) with a `manifest.json` and a few binary files. Anyone can write a pack or a reader from this document alone; the reference reader is `crates/skyview-core/src/packfmt/` and the reference writer is the same module (used by the packer, `crates/skyview-packer`, once it lands). Decision record: [ADR 0008](adr/0008-data-through-a-data-source-open-pack-format.md).

Goals: small (a base pack down to magnitude 9 should be a few MB), loadable in pieces (magnitude layers and HEALPix tiles), checkable (sha256 of every file), honest about licences (one file per licence), and safe to read (bad input is an error, never a crash and never a wild coordinate).

## 1. Layout

```
pack/
  manifest.json          table of contents, sources, licences, sha256 of every file
  stars-L0.svs           stars, layer 0 (the brightest), HEALPix tiles
  stars-L1.svs           stars, layer 1 ...
  stars-L2.svs ...       optional deeper layers
  names.svn              proper names of stars
  lines.svl              constellation figures, boundaries, names
  objects.svo            deep-sky objects (its own licence)
  images-dss2-red.svi    small pictures of objects with their WCS (its own licence; optional)
  licenses/              one text file per licence in the pack
```

File names are chosen by the manifest; the names above are the convention. Binary files are little-endian; the extension is only a convention (the magic bytes decide).

## 2. Conventions

- **Angles** are 32-bit fixed point. `ra_q = round(ra_deg / 360 * 2^32) mod 2^32` (so `ra = ra_q * 360 / 2^32`, always in `[0, 360)`); `dec_q = round((dec_deg + 90) / 180 * (2^32 - 1))` (`dec = dec_q / (2^32-1) * 180 - 90`, always in `[-90, 90]`). The step is 0.3 milli-arcseconds in RA. Every 32-bit value decodes to a valid coordinate, so a corrupt file cannot produce a wild one.
- **Epoch and frame:** J2000 (ICRS), positions at epoch 2000.0 without proper motion applied. A pack states this in `manifest.json` (`frame`, `epoch`). Proper motion is not stored in version 1 (the largest, Barnard's Star, moves about 10 arcseconds a year).
- **Magnitudes** are `i16` milli-magnitudes (`mag = v / 1000`); `-32768` means unknown. Magnitude is Johnson V (Hipparcos `Hpmag` or Tycho `VT` converted is the packer's job, recorded in `sources.json`).
- **Colour** is B-V in centi-magnitudes (`i16`, `-32768` unknown).
- **Header of every binary file:** 4 magic bytes, `u16 format_version` (1), `u16 flags` (0). A reader refuses a file with a version it does not know. The manifest has its own `format_version` too.
- **Text** is UTF-8. A reader drops control characters and caps lengths.
- **Sorting:** every writer is deterministic: stars by (tile, magnitude, id), objects by (magnitude, primary id), constellations by abbreviation, names by (star id, kind, text). The same input gives the same bytes.

## 3. `manifest.json`

```json
{
  "format": "skyview-pack",
  "format_version": 1,
  "pack_version": "2026.12.1",
  "generated": "2026-12-16",
  "name": "skyview base pack",
  "star_id_scheme": "HIP",
  "notice": "text a host should show with the pack (empty when there is none)",
  "frame": "ICRS", "epoch": 2000.0,
  "sources": [
    { "id": "hipparcos", "name": "...", "url": "...", "spdx": "...", "license": "...", "license_url": "...", "attribution": "...", "retrieved": "2026-12-16" }
  ],
  "files": [
    { "path": "stars-L0.svs", "role": "stars", "sha256": "<64 hex>", "bytes": 123456,
      "sources": ["hipparcos"], "spdx": "...", "layer": 0, "mag_lo": -2.0, "mag_hi": 6.5, "order": 1, "count": 9096, "optional": false }
  ]
}
```

- `generated` is a date taken from the packer's source manifest, **not from the clock**, so two builds give the same bytes.
- `files[].role`: `stars`, `names`, `objects`, `lines`, `images` (a reader ignores other roles) and `license` (a text file to show).
- `files[].sources` names entries of `sources`; `files[].spdx` is the licence of the file as a whole (the most restrictive of its sources).
- `optional: true` marks layers a client may skip (deeper stars). `synthetic: true` marks generated, not observed, data: a host must say so on screen, and the manifest `notice` carries the sentence. A source with `non_commercial: true` (for example CC BY-NC) is shown as such in a host's credits.
- `sha256` and `bytes` are of the file as stored. A reader checks both before parsing and refuses a mismatch (a damaged file is a message, not a crash).
- A reader must refuse a manifest whose `format` is not `skyview-pack`, whose `format_version` is newer than it knows, whose paths are unsafe (leading `/`, `..`, `\`, `:`, empty segments), with duplicate paths, with a file naming an unknown source, or larger than 1 MiB. Unknown keys are ignored (that is how minor additions stay compatible).

## 4. Stars (`SVST`)

Stars of one layer: a magnitude band `[mag_lo, mag_hi)`, sliced into **HEALPix NESTED** tiles (equal-area; `12 * 4^order` tiles; `order` 0..9). Using layers and tiles lets a client load the brightest layer first, and only the tiles it looks at (an HTTP range request, see the directory).

```
header, 32 bytes   "SVST" u16 version u16 flags | u8 order u8 layer u16 0 | i16 mag_lo i16 mag_hi | u32 star_count u32 tile_count | 8 bytes 0
directory          tile_count x 12 bytes: u32 first_star | u16 cap_ra u16 cap_dec u16 cap_radius u16 0
records            star_count x 16 bytes: u32 ra_q | u32 dec_q | i16 mag_milli | i16 bv_centi | u32 id
```

- `tile_count` must equal `12 * 4^order`. Tile `i` holds records `first_star[i] .. first_star[i+1]`, the last tile up to `star_count`; `first_star` never decreases. The byte range of a tile is `32 + 12*tile_count + first*16 .. 32 + 12*tile_count + next*16`; the directory (`32 + 12*tile_count` bytes) is what a client fetches first.
- The **cap** is a circle that contains every star of the tile: centre `ra = cap_ra / 65536 * 360`, `dec = cap_dec / 65535 * 180 - 90`, radius `cap_radius / 100` degrees (rounded up, with a margin for quantisation). A reader picks the tiles to load by testing caps against the view, with no HEALPix maths. An empty tile has `first_star == next`.
- Within a tile stars are sorted by magnitude, brightest first.
- `id` is the catalogue number named by the manifest's `star_id_scheme` (`HIP`: the Hipparcos number). Names and figures refer to it.
- **Suggested layers:** L0 magnitude below 6.5 (order 1), L1 6.5 to 9.0 (order 2), then optional L2 9 to 10 (order 3), L3 10 to 11 (order 4), L4 11 to 12 (order 5). The base pack is L0 + L1: stars to magnitude 9. The deeper layers (L2 to L4, 9 to 12) are shipped as a separate add-on pack, see [deep stars](deep-stars.md). A deeper layer is the same format with a finer order (a tile of a deep layer then stays at a size worth a request).
- **Size:** 16 bytes a star before any web-server compression. Counts and sizes of the real base pack are in [data sources](data-sources.md) (generated by the packer).

## 5. Names (`SVNM`)

```
header, 16 bytes   "SVNM" u16 version u16 flags | u32 count | u32 0
entries            u32 star_id | u8 kind | u8 len | len bytes UTF-8
```

`kind`: 0 proper name ("Vega"), 1 Bayer, 2 Flamsteed; other kinds are read and ignored by a display that does not know them. A star with a proper name wins over other kinds. Names are a separate file because they carry their own source and licence (the IAU working group's list).

## 6. Constellation figures and boundaries (`SVLN`)

```
header, 16 bytes   "SVLN" u16 version u16 flags | u32 constellation_count | u32 0
per constellation  [u8;3] abbreviation (space padded) | u8 name_len | name | u32 label_ra_q | u32 label_dec_q
                   | u16 n_lines  { u16 n_points, n_points x (u32 ra_q, u32 dec_q) }
                   | u16 n_bounds { u16 n_points, n_points x (u32 ra_q, u32 dec_q) }
```

Lines are polylines of the stick figure; bounds are closed polygons (the last point joins the first). Vertices are **sky positions, not star ids**, so figures do not depend on a star catalogue, and a boundary is data with its own provenance (a different source from the figures if need be: use two files with role `lines` and different names, or one file per source). Great-circle edges between boundary vertices follow constant RA or Dec in the IAU definition; a reader draws them by subdividing.

## 7. Deep-sky objects (`SVOB`)

```
header, 16 bytes   "SVOB" u16 version u16 flags | u32 count | u32 strings_len
records            count x 28 bytes: u32 ra_q | u32 dec_q | i16 mag_milli | u16 major (0.1') | u16 minor (0.1') | u16 pa
                   | u8 type | u8 constellation | u32 str_off | u16 str_len | u16 opacity | u16 0
strings            UTF-8; a record's string is its identifiers and names joined by TAB (primary id first)
```

- `opacity` (the first of the two spare 16-bit fields, 0 before it was used) is the opacity class of a dark nebula, 1 (lightest) to 6 (darkest) as in Lynds' catalogue; 0 or anything above 6 reads as unknown. A reader that ignores it reads the file as before; the length of a record did not change.
- `major` and `minor` are axis lengths in tenths of an arc-minute (0 unknown, up to 6553.5'); `pa` is the position angle of the major axis in degrees, north through east, `0xFFFF` unknown.
- `type`: 0 other, 1 galaxy, 2 galaxy group (pair, triplet, group), 3 globular cluster, 4 open cluster, 5 cluster with nebulosity, 6 planetary nebula, 7 emission nebula or HII region, 8 reflection nebula, 9 dark nebula, 10 nebula, 11 supernova remnant, 12 star, double star, asterism or association, 13 nova. A reader maps an unknown code to 0.
- `constellation` indexes the 88 IAU abbreviations in alphabetical order (`objects::CONSTELLATIONS`); 255 unknown.
- Search matches any string of the record ("NGC 224", "M 31", "Andromeda Galaxy"). Identifier spelling: catalogue, a space, the number ("NGC 224", "M 13", "IC 1396").
- A pack may carry **several files with the role `objects`** (a reader adds them up): the base pack has `objects.svo` (OpenNGC, CC BY-SA 4.0) and `objects-nebulae.svo` (Lynds' dark nebulae, kind 9, and the RCW emission regions, kind 7: no magnitude, a size, no position angle), which has its own source ids, licence entry and licence text, so the share-alike file names only its own source. A cross-reference name is a name, not an identity: LDN and RCW objects carry the Barnard, Gum, NGC and IC numbers the catalogues give, but never take a name another object already has ("B 33" stays the Horsehead Nebula).
- Objects are not tiled: tens of thousands of records are a few hundred kilobytes. Tiling them is a possible version 2.

## 8. Images (`SVIM`)

**No longer used by the viewer** (the raw-cutout layer was removed; the DSS detail is in the tile files). The packer does not write this file by default and the viewer does not draw it; the reader still parses it so an old pack loads.

Small cutouts of the sky, one per object, each with the world coordinate system (WCS) that places it at its true position, size and orientation. For framing: the field rectangle sits over the picture at its real scale. The pictures have their own source and licence, so they are a file of their own (`images-dss2-red.svi`, role `images`, `optional: true`).

```
header, 16 bytes   "SVIM" u16 version u16 flags | u32 count | u32 strings_len
records            count x 36 bytes:
                   u32 ra_q | u32 dec_q            sky position of the image centre (section 2)
                   u32 scale_uas                   scale at the centre, micro-arc-seconds per pixel
                   i32 rot_e4                      rotation, 1e-4 degrees
                   u16 width | u16 height          pixels
                   u32 data_off | u32 data_len     the encoded image, an offset into the data area
                   u32 str_off | u16 str_len       names, TAB separated, primary first (like objects)
                   u8 format (1 = WebP) | u8 band (0 red, 1 blue, 2 infrared, 3 other)
strings            UTF-8
data               the encoded images, one after the other
```

**The WCS.** The reference point is the **centre of the image** (`width / 2`, `height / 2` in pixel-edge coordinates: x to the right, y downwards, the top-left corner is `(0, 0)`). The projection is gnomonic (TAN), east to the left when the rotation is 0 (the sky as seen from inside, like every chart). With `dx = x - width/2` (right), `dy = height/2 - y` (up), `s` the scale in degrees and `r` the rotation, the tangent-plane offsets in degrees (`xi` east, `eta` north) are

```
xi  = -s (cos r * dx + sin r * dy)
eta =  s (cos r * dy - sin r * dx)
```

then the usual inverse gnomonic projection gives RA and Dec. A positive rotation turns north counter-clockwise from the top of the picture. This is the FITS `CD` matrix `R(r) * diag(-s, s)`: a cutout's header converts to it exactly (a mirrored image, east to the right, is not carried). `skyview_core::packfmt::images::Wcs` has the maths (`pixel_to_sky`, `sky_to_pixel`), with a round-trip property test.

**Limits a reader enforces** (a file that breaks one is an error, never drawn): at most 50,000 images; width and height 1 to 4096 and at most 8.4 million pixels; scale 0.05 to 600 arc-seconds per pixel; rotation within -180 to 180 degrees; no side longer than 10 degrees on the sky; one data blob at most 8 MiB; every number finite; a name for each image; and the encoded image must be a WebP (lossy, lossless or extended) whose header says the stated width and height. The reader never decodes the picture (the host does, with the platform's decoder); it only checks the header.

**The DSS2 red set** (`skyview-packer`): the Messier and Caldwell objects (OpenNGC identifiers `M n` and `C n`, 248 objects with the planetary nebulae) and the 30 brightest planetary nebulae that are neither (by V magnitude, ties by name). Each is a cutout of the STScI DSS2 red survey, **centred on the object, the side twice its major axis, at least 6 and at most 60 arc-minutes** (the service's limit; 6 when OpenNGC has no size). The cutout is cropped square around the reference pixel, reduced to **256 x 256** by exact area averaging, stretched (black at the 1st percentile, white at the 99.8th, then the soft curve `y = (1 + k) x / (1 + k x)`, `k = 12`), saved as grey, lossy **WebP at quality 75** (libwebp, fixed by `Cargo.lock`), and its WCS is the cutout's own TAN header (centre, scale from the `CD` matrix times the reduction, rotation, usually about 1 degree for POSS-II plates). The stretch uses only `+ - * /`, so two runs give the same bytes on any machine. The quality trade-off is in [data sources](data-sources.md).

## 8a. Tiles (`SVTL`)

The offline all-sky picture (ADR 0016): pixels of the HEALPix NESTED grid, each with a small picture (a *tile*), in files of their own (`tiles-sky-0.svt`, `-1`, `-2`; role `tiles`, `optional: true`, loaded after the first frame, the coarse file first). Several files make one survey (the files of kind overlay make a second one, survey 2: luminance tiles, black where nothing is, that the viewer ADDS as light to the base when it draws, the DSS detail with no Gaia pixel in it): the reader looks a tile up in each, and a tile that no file has is simply absent (a sparse pyramid; the component draws the nearest coarser tile and fades the finer one in over it).

```
header, 20 bytes   "SVTL" u16 version u16 flags | u8 order_min u8 order_max u16 tile_w | u32 count | u32 kind (bit 0: overlay)
records            count x 16 bytes:
                   u8 order | u8 format (1 = WebP) | u16 reserved (0) | u32 npix | u32 data_off | u32 data_len
data               the encoded tiles, one after another
```

A tile is `tile_w x tile_w` pixels (a power of two, 4 to 1024), RGB, lossy WebP. The picture's **rows run along the HEALPix `x` axis and its columns along `y`**: the pixel at row `r`, column `c` is the point `(u, v) = ((r + 0.5) / w, (c + 0.5) / w)` of the tile, where `u` runs along `ix` and `v` along `iy` of the NESTED index (so the texture coordinate of `(u, v)` is `(s, t) = (v, u)`). This is the orientation of the CDS HiPS tiles, checked against the Orion tile (`healpix.rs` test). Every record is checked: order inside the header's range, `npix` below `12 * 4^order`, the data range inside the file, no duplicate; a bad file is refused as a whole.

## 9. Licences: how a pack stays honest

Each source has its own terms; the manifest records them per source and per file, and the packer's `sources.json` records them at the source with the date they were read (see [data sources](data-sources.md)).

**Share-alike data (OpenNGC is CC BY-SA 4.0).** The CC BY-SA 4.0 licence requires that an *adaptation* of the data (a conversion, a merge into a new database) is licensed under the same terms, with attribution and a note of changes; a mere *collection* of separate works is not an adaptation of each. Whether a combined binary would be one adaptation is a question we avoid on purpose. **Recommendation, and what this format does:**

1. The objects layer is **its own file** (`objects.svo`) with its own licence text in `licenses/`, listed in the manifest with `spdx: "CC-BY-SA-4.0"`. That file (a conversion of the data, hence an adaptation) is CC BY-SA 4.0, with attribution and the statement of changes.
2. Stars, names and figures are **separate files** under their own terms. They are not merged into the objects file, so the share-alike obligation does not reach them.
3. The code (reader, packer, component) stays MIT and never embeds the data: it reads it at run time.
4. A host that ships the pack shows the attribution of every source it uses (the manifest has the credit lines), and ships the licence texts next to the files.
5. A user who wants a pack without share-alike data simply leaves out the objects file: the format works without it.
6. Lynds' and the RCW catalogues are a file of their own too (`objects-nebulae.svo`, `spdx: "LicenseRef-Terms-Unconfirmed"`): their terms were not confirmed by anyone (below, and [data sources](data-sources.md)); the owner decided on 2026-12-18 to bundle them with credit.

**Non-commercial data** (the ESA stars, CC BY-NC 3.0 IGO; the DSS2 pictures, CC BY-NC-SA 4.0) are separate files, marked `non_commercial` in the manifest, with their own licence text and credit line, and the packer builds them only with `--allow-non-commercial`. The DSS pictures are also share-alike: the file is an adaptation and stays CC BY-NC-SA 4.0 as a whole. Neither is merged with another source.

This is the maintainers' reading, not legal advice.

## 10. Compatibility

- `format_version` 1 is this document. A reader accepts exactly the versions it knows and says so otherwise.
- New optional manifest keys and new file roles can appear in 1.x; readers ignore what they do not know. A change of a binary layout is a new file version (and a new magic if the structure changes).
- `pack_version` is the data's own version; a newer pack replaces files whose sha256 changed.

## 11. The reader and the host interface

The core never fetches. The host does, and feeds the bytes (`skyview_core::packfmt::PackReader`):

0. (an add-on pack, for example the deep stars: `feed_manifest_add(bytes)` after the base manifest returns the add-on's files and keeps everything loaded; its paths must not repeat the base's)
1. `feed_manifest(bytes)` returns the list of files to fetch (base files first, optional layers after);
2. `feed_file(path, bytes)` for each: size and sha256 are checked first, then the file is parsed and merged;
3. `sky()` gives the loaded stars, names, objects and constellations (`SkyData` also implements the core's `Pack`);
4. `missing()` lists what is not loaded; `PackReader::load_with(fetch, include_optional)` does all of it for a synchronous source (tests, tools).

For a partial load: fetch `stars::prefix_len(order)` bytes of a layer, `stars::parse_prefix` them, choose tiles with `stars::tiles_in_cap`, fetch each `stars::tile_range` and parse it with `stars::parse_tile`.

**Safety rules for a reader** (the reference reader and its tests follow them): never index without a bounds check; compare every count with the bytes that remain before allocating; refuse unknown versions; verify sha256 before parsing when a manifest is present; drop non-finite or out-of-range values (the fixed-point encoding makes them impossible for coordinates); cap string lengths; skip a record that has no usable name or magnitude rather than invent one. `crates/skyview-core/tests/packfmt.rs` runs property tests with arbitrary and mutated bytes.

## 12. Reproducible builds

The packer writes only what is in its inputs: no timestamps, sorted rows, fixed number formatting. `generated` comes from the sources manifest. Two runs on the same downloads give the same sha256 for every file.
