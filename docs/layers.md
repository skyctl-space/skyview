# Layers

Every part of the picture is a **layer**: one boolean with a stable id, a default and a group. The host switches layers at runtime on the same element, with no re-creation:

```js
sky.layers = { constellation_boundaries: true, stars: false }; // merges: other layers keep their state
sky.layers;                                                     // the whole state, every id, plus mag_limit
sky.layerDefs;                                                  // [{ id, default, group, later, doc }]
```

The attribute `layers='{"meridian":true}'` sets the layers from the defaults (an absent id is its default). **Unknown ids are ignored** (a host written for a newer component works with an older one), as are values that are not booleans. The component never changes a layer itself, so there is no `layers-changed` event: whoever sets them knows. The component stores nothing; a host that remembers the choice (the demo does, in `localStorage`) keeps it itself. The state export (`getState()`) shows what is drawn; a host's own state export should include `sky.layers`.

`mag_limit` is the one level in the state: a number is the faintest star drawn, `null` is automatic (it follows the zoom).

The ids are a contract: [ADR 0010](adr/0010-layer-ids-are-additive-only.md).

## The layers

| id | group | default | what it draws | theme colour |
|---|---|---|---|---|
| `imagery` | sky | on | pictures of objects (the pack's DSS cutouts) at their true position, size and orientation, under everything else; each fades in when it is 32 to 96 screen pixels across, so the whole-sky view stays clear; controls: [imagery](#imagery) | `image_tint` |
| `stars` | sky | on | the stars | `star_*` |
| `star_labels` | sky | on | proper names of stars | `label` |
| `constellation_lines` | sky | on | constellation figures | `constellation_line` |
| `constellation_names` | sky | on | constellation names (when the view is 12 degrees wide or more) | `label` |
| `constellation_boundaries` | sky | off | the IAU boundaries | `boundary` |
| `deep_sky_objects` | sky | on | ellipses at the catalogued size and position angle | `object` |
| `deep_sky_labels` | sky | on | names of Messier, bright or large objects | `label` |
| `planets` | sky | on | the Sun, Moon and planets the host gives, with their names | `body` |
| `satellites` | sky | off | **Later** | n/a |
| `comets` | sky | off | **Later** | n/a |
| `milky_way` | sky | off | the Milky Way background. **Later**, with imagery | n/a |
| `meridian` | lines | off | the local meridian; needs the site (`setSite`) | `meridian` |
| `equator` | lines | off | the celestial equator | `equator` |
| `ecliptic` | lines | off | the ecliptic | `ecliptic` |
| `grid_equatorial` | lines | off | the RA and Dec grid | `grid` |
| `grid_altaz` | lines | off | altitude (30, 60) and azimuth (every 30) lines; needs the site | `altaz_grid` |
| `horizon` | lines | on | the horizon line; needs the site | `horizon` |
| `horizon_fill` | lines | off | the ground below the horizon, filled; needs the site | `ground` |
| `landscape` | lines | off | the ground and skyline around the horizon: procedural by default (a gentle skyline and the ground colour, no picture), or an equirectangular panorama the host loads; controls: [landscape](#landscape) | `ground`, `landscape_tint` |
| `cardinals` | lines | off | N, E, S, W on the horizon (the letters come from the `cardinals` attribute); needs the site | `cardinal` |
| `fov` | overlays | on | the field-of-view rectangle around the mount | `fov` |
| `fov_compass` | overlays | off | north and east arrows at the rectangle | `fov` |
| `mount_crosshair` | overlays | on | the mount crosshair | `crosshair` |
| `selection` | overlays | on | the ring around the selected object | `selection` |
| `user_objects` | overlays | on | the host's own objects (by name and J2000 coordinates) as diamonds, searchable and selectable; see [User objects and the observation list](#user-objects-and-the-observation-list) | `user_object` |
| `observation_list` | overlays | on | the host's observation list: numbered rings in order, an optional path and the next target highlighted | `list_marker`, `list_next`, `list_path` |
| `allsky` | sky | on | the continuous all-sky picture from HiPS tiles (the pack's offline map, finer tiles when the host supplies them), under everything; see [All-sky imagery](#all-sky-imagery) | n/a |

Notes:

- A **label** layer needs its parent: `star_labels` needs `stars`, `deep_sky_labels` needs `deep_sky_objects`, `fov_compass` needs `fov`, `selection` draws on the selected object's own layer.
- A layer marked **Later** is in the catalogue and can be switched, but draws nothing yet (it needs data or a feature that is not in the pack or the component). `layerDefs[].later` says so, and a host should grey the switch with that reason.
- Switching a layer never changes what another layer's objects answer to a tap: hit targets belong to the layers `stars`, `planets` and `deep_sky_objects` only (a test checks it). The one exception is `landscape`: a tap below its horizon is on the ground and selects nothing (see [landscape](#landscape)).
- Old ids from before the catalogue (`constellations`, `boundaries`, `objects`, `bodies`, `grid`, `crosshair`, `labels`) are still accepted on input and map to the new ids (`labels` switches `star_labels`, `deep_sky_labels` and `constellation_names`).

## Landscape

The `landscape` layer draws the ground and the skyline around the horizon; it needs the site (latitude and sidereal time), like the horizon line. It is over the stars, the lines and the pictures, and under the labels, the planets' discs and the object ellipses (those are overlays).

- **Procedural (the default, no picture, no licence).** The ground below a gentle skyline (0 to about 2.4 degrees, the same on every machine), in the theme's `ground` colour, lighter at the skyline and darker toward the nadir.
- **Panorama.** The host decodes an equirectangular picture (`createImageBitmap`) and tells the component its size and vertical span: `element.setLandscapeImage(bitmap, { vspanDeg })`. Pixel column `x` of a `w`-wide picture shows azimuth `north_offset + 360 * (x / w - 1/2)` (from true north through east; the picture looks outward, as a photo does), row `y` of `h` shows picture altitude `vspan * (1/2 - y / h)`. `vspan_deg` is 180 for a full sphere (2:1) and less for a band.
- **Controls** (`element.landscape`, partial merge, numbers clamped, unknown keys ignored): `north_offset_deg` (the compass azimuth of the picture's centre column), `level_deg` (the picture's horizon is raised by this much, -30 to 30), `tilt_deg` and `tilt_az_deg` (the horizon is higher by `tilt * cos(az - tilt_az)`: for a camera that was not level), `opacity` (0 to 1), `brightness` (a multiplier, 0 to 2), `pano` (`null` for procedural, or `{w, h, vspan_deg}`; at most 8192 x 4096, wider than tall; an invalid one is an error and changes nothing).
- **Night theme.** The landscape's luminance is multiplied by the theme's `landscape_tint`, pure red at night, so green and blue are exactly 0 (a test checks every vertex, and the CPU raster's every pixel).
- **The tap rule.** A tap below the landscape's horizon (the picture's row of altitude 0 after the level and tilt; the whole procedural ground) is the user tapping the ground: it selects nothing, even if a star or object is drawn behind it. Above the horizon line a tap reaches the sky, even where a tree is painted (the component never reads the picture's pixels).
- **State export.** `getState().landscape` has `textured`, `triangles`, `ground_triangles`, `opacity`, `brightness`; absent when nothing is drawn.
- **Privacy.** The component never fetches or stores a landscape: the host gives it a decoded bitmap. A user's own photo stays on the device, see [landscapes](landscapes.md).
## Imagery

The `imagery` layer draws the pack's cutouts (DSS2 red, a separate non-commercial file, see [pack format](pack-format.md) and [data sources](data-sources.md)) **at their true place, size and orientation**: each picture is a mesh of 8 x 8 cells whose corners are placed by the picture's WCS (a tangent plane at the picture's centre) and then projected exactly through the view, so the mapping is right at any field of view, and the picture sits under the stars, lines and labels and over the background.

- **Fade-in rule.** A picture is drawn when it is about 32 screen pixels across and is fully opaque at 96 (smoothstep between), so a whole-sky view shows no pictures and zooming in on an object brings its picture in smoothly. Larger fields are drawn first; where two overlap the smaller field is on top.
- **Controls** (`element.imagery`, partial merge, numbers clamped, unknown keys ignored): `opacity` 0 to 1 (default 0.9), `brightness` -1 to 1 (0), `contrast` 0 to 4 (1, around mid-grey), `framing_only` (draw only the selected object's picture and the one under the mount; for a framing view).
- **No box.** A picture is shaded so it does not read as a pasted square: its own sky background is subtracted (the 20th percentile of its values, measured by the host: `blackLevel` in the element, `imagery::black_level` in the core), an asinh stretch (k = 4) lifts the faint part, the edges fade out with a cosine ramp over the outer 15% of the width, and the result is **added** to the sky with the screen blend, so black adds nothing and only the glow shows. `brightness` and `contrast` act on the stretched value and never lift the background. In the light theme (`image_ink`) the picture darkens the paper instead, as ink. The same arithmetic runs in the GL shader and the CPU raster (`imagery::shade`, `imagery::edge`).
- **Night theme.** The picture is grey; each pixel is multiplied into the theme's `image_tint`, which is pure red in the night theme, so the night picture has green and blue exactly 0 (a test checks every pixel).
- **Hit test.** `element.imageAt(x, y)` returns the picture under a point and the pixel in it. Pictures never take a tap away from stars and objects (they are a backdrop: hit targets belong to `stars`, `planets` and `deep_sky_objects` only).
- **Decoding** is the host's: the component asks the pack reader for the encoded bytes, decodes them in the browser (`createImageBitmap`, no codec in the wasm), and uploads a texture. The pure core only does the geometry (placement, culling, the fade, hit tests). The CPU raster used for the goldens draws from pixels made in code.
- **State export.** `getState().images` lists the pictures the last frame drew (`index`, `name`, `alpha`, screen position); absent when none.
- Attribute `no-images` on the element leaves the picture file out of the download.

## All-sky imagery

The `allsky` layer draws a continuous picture of the sky from HiPS-style tiles ([ADR 0016](adr/0016-continuous-imagery-hips-style-tiles-an-offline-base-map-online-detail-through-a-host-interface.md)), under everything else (stars, lines, labels, cutouts).

- **Tiles.** A survey is a set of HEALPix NESTED pixels of a coarse order, each with a small picture. Each frame the core chooses the order from the pixel scale (a tile pixel is at most 1.25 screen pixels, clamped to the survey), lists the tiles on the screen (a sample grid, nearest the middle first) and draws the ones the host has loaded. A tile is a mesh of 8 to 32 cells a side of points of the continuous HEALPix map, projected exactly, so it is right in the sky and in the horizon view and has no seam with its neighbours.
- **No hole, no pop.** A tile is drawn over its ready ancestors (coarse first); a new tile fades in over a quarter of a second; a tile edge whose neighbour is not there (the boundary of a sparse region, or a tile still loading) fades out over one mesh cell. Nothing waits for a tile: a failed or slow tile leaves the frame as it was (the host marks a tile that does not exist with `absent`, nothing finer is asked for under it, and retries a failed one after 30 s).
- **Which tiles to load.** `tiles_wanted` (the host reads it after each frame): the coarsest missing tile of each chain first, then the nearest the middle, at most 24 asked per frame (48 in the core); the element keeps at most 6 requests in flight and asks for no tile twice.
- **The offline sky.** The pack's tile files (pack-format section 8a) make survey 0: Gaia colour map for the whole sky and the Milky Way regions, the DSS2 detail around the framing targets is survey 2, an *overlay*: luminance tiles with no Gaia pixel, added as light to the base when drawn (the finest ready tile of a place only, never over a finer replacing survey that is sharp there). They are loaded after the first frame.
- **Overlay surveys.** `overlay: true` in a survey says its pictures are light to add (screened on dark themes, tinted red at night, ink multiplied on the light theme), not pictures that replace the sky.
- **Themes.** The default theme shows the pictures' own colours (blended over the background); the night theme takes the luminance multiplied into the red tint (green and blue exactly 0, tested); the light theme draws the luminance as ink on the paper.
- **Texture memory.** The element keeps at most 160 MB of tile textures; the tiles not drawn in the last frame go first, longest unused first, and are asked for again when they are wanted. `element.tileStats` shows `ready`, `fading`, `memory_bytes`, `drawn`.
- **A host's own survey** (online detail): `element.addSurvey({id, order_min, order_max, tile_w}, source)`; `source(order, npix)` returns an `ImageBitmap`, a `Blob`, bytes, or `null` for a tile that does not exist, and throws on a network error. A survey with `order_min` finer than the screen needs says nothing until the view is sharp enough. The component never fetches.

## The view: horizon or sky-fixed

`element.viewMode = 'horizon'` makes the view the one from the ground ([ADR 0013](adr/0013-horizon-view-the-ground-stays-level.md)): the zenith is up, the horizon is level, a horizontal drag turns the azimuth and a vertical drag changes the altitude, which is held between -10 and 89.99 degrees (no roll, no upside-down; at the zenith the azimuth keeps turning). `'sky'` (the default) is the chart, north up. It needs `setSite`; the same place stays in view when the mode changes. `setViewAltAz(alt, az, fov)` looks at a place of the local sky. `getView()` and the `sky-view` event carry `mode`, `az_deg`, `alt_deg` and `roll_deg` (how far the zenith is turned from up at the centre: always 0 in a horizon view). The demo switches to the horizon view when the Landscape layer is on and offers "Sky-fixed (north up)" to go back; it remembers the choice, the component does not.

## User objects and the observation list

The host hands in its own objects and the list it is working through (ADR 0014); the component stores nothing.

```js
el.setUserObjects([{ id: 'user:3f2a', name: 'Backyard cluster', ra_deg: 83.8, dec_deg: -5.4, kind: 'cluster', size_arcmin: 30, mag: 6, note: '' }]); // J2000
el.setList({ ids: ['user:3f2a', 'dso:M 42', 'star:32349', 'body:Moon'], path: true, next: 1 });
el.setPickMode(true);                       // a tap now fires `sky-pick` and shows a preview crosshair
el.addEventListener('sky-pick', (e) => e.detail); // {ra_deg, dec_deg, ra_date_deg, dec_date_deg, x, y}
```

Host ids are `user:<id>`, `dso:<primary name>`, `star:<number>`, `body:<name>`; `sky-tap` carries `host_id`. An id the pack does not know now is skipped and leaves a gap in the numbers. `selectHostId`, `hostPosition` and `precess` (IAU 1976, of the date) help the host.

## Tests

`crates/skyview-core/tests/layers.rs` (every layer draws when on and leaves nothing when off, the id list, unknown ids, a property test that toggling a layer never changes the hit of the others), `crates/skyview-render/tests/layers.rs` (a CPU-raster golden hash per layer on and off, in `tests/golden/layers.txt`) and `crates/skyview-core/tests/imagery.rs` (the mesh against the exact projection, the fade, the controls, hit test) and `crates/skyview-render/tests/imagery.rs` (goldens, night tint, controls), `tests/e2e/layers.spec.ts` (the demo's panel and the state export, on a phone and an iPhone viewport).
