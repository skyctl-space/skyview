# Layers

Every part of the picture is a **layer**: one boolean with a stable id, a default and a group. The host switches layers at runtime on the same element, with no re-creation:

```js
sky.layers = { constellation_boundaries: true, stars: false }; // merges: other layers keep their state
sky.layers;                                                     // the whole state, every id, plus mag_limit
sky.layerDefs;                                                  // [{ id, default, group, later, doc }]
```

The attribute `layers='{"meridian":true}'` sets the layers from the defaults (an absent id is its default). **Unknown ids are ignored** (a host written for a newer component works with an older one), as are values that are not booleans. The component never changes a layer itself, so there is no `layers-changed` event: whoever sets them knows. The component stores nothing; a host that remembers the choice (the demo does, in `localStorage`) keeps it itself. The state export (`getState()`) shows what is drawn; a host's own state export should include `sky.layers`.

`mag_limit` and `star_offset` are the two levels in the state. `mag_limit`: a number is the faintest star drawn, `null` is automatic (it follows the field of view). The automatic limit is a smooth, never-falling function of the field (`auto_mag_limit`): about 4.3 at 170 degrees, 4.9 at 90, 5.7 at 45, 6.6 at 20, 7.8 at 10, 9 at 5 and 12 (the pack's depth) from 1 degree, which on the base pack is some 300 stars at the widest field and 100 to 250 on the screen from 90 degrees down to 5 (the catalogue thins out as the field narrows). Named stars are labelled only when 1.2 magnitudes brighter than the automatic limit. `star_offset` (default 0) shifts the automatic limit by that many magnitudes, so a host can offer Fewer (-1), Standard (0) and More (+1); it is clamped to plus or minus 3 and has no effect while `mag_limit` is a number.

`planet_moons`, `cardinals`, `meridian` and `ecliptic` are on by default (owner's decision, 2026-12-18). `cardinals` and `meridian` draw nothing until the host gives a site (`setSite`, or `setPlace` with a time), and `planet_moons` nothing without a time or at a field where the moons are inside the planet's disc; none of them draws an empty label.

The ids are a contract: [ADR 0010](adr/0010-layer-ids-are-additive-only.md).

## The layers

| id | group | default | what it draws | theme colour |
|---|---|---|---|---|
| `stars` | sky | on | the stars | `star_*` |
| `star_labels` | sky | on | proper names of stars | `label` |
| `constellation_lines` | sky | on | constellation figures | `constellation_line` |
| `constellation_names` | sky | on | constellation names (when the view is 12 degrees wide or more) | `label` |
| `constellation_boundaries` | sky | off | the IAU boundaries | `boundary` |
| `deep_sky_objects` | sky | on | ellipses at the catalogued size and position angle | `object` |
| `deep_sky_labels` | sky | on | names of Messier, bright or large objects | `label` |
| `planets` | sky | on | the Sun, Moon and planets, with their names: the host's own list, or the ones the component computes when a time is set ([api](api.md#time-sidereal-time-and-the-bodies-adr-0018-accuracy-and-sources)) | `body` |
| `satellites` | sky | off | the host's satellites ([OMM elements](api.md#satellites-and-comets-the-host-feeds-the-elements), SGP4) as small squares, only those above the horizon unless `showAllSatellites`; the ISS, Tiangong and Hubble are named; needs a time and a place ([satellites and comets](#satellites-and-comets)) | `satellite` |
| `comets` | sky | off | the host's comets (orbital elements) as a small ring with a short tail pointing away from the Sun; needs a time | `comet` |
| `planet_moons` | sky | on | the major moons of Mars (Phobos, Deimos), Jupiter (Io, Europa, Ganymede, Callisto), Saturn (Mimas, Enceladus, Tethys, Dione, Rhea, Titan, Iapetus), Uranus (Miranda, Ariel, Umbriel, Titania, Oberon) and Neptune (Triton) at their true places around the planet as drawn, as dots by magnitude class, a ring while the planet's shadow covers a moon; needs a time and the `planets` layer; drawn only where a moon stands clear of the planet's disc (zoomed in), named when it is well clear; see [Planets' moons](#planets-moons) | `body` |
| `milky_way` | sky | on | **Deprecated**: the same switch as `allsky` (the Milky Way is part of the all-sky picture). The id stays for hosts that use it ([ADR 0010](adr/0010-layer-ids-are-additive-only.md)); setting either sets both, and `layerDefs` marks it `deprecated` so a panel does not offer it twice | `allsky` |
| `meridian` | lines | on | the local meridian; needs the site (`setSite`) | `meridian` |
| `equator` | lines | off | the celestial equator | `equator` |
| `ecliptic` | lines | on | the ecliptic | `ecliptic` |
| `grid_equatorial` | lines | off | the RA and Dec grid | `grid` |
| `grid_altaz` | lines | off | altitude (30, 60) and azimuth (every 30) lines; needs the site | `altaz_grid` |
| `horizon` | lines | on | the horizon line; needs the site | `horizon` |
| `horizon_fill` | lines | off | the ground below the horizon, filled; needs the site | `ground` |
| `landscape` | lines | off | the ground and skyline around the horizon: procedural by default (a gentle skyline and the ground colour, no picture), or an equirectangular panorama the host loads; controls: [landscape](#landscape) | `ground`, `landscape_tint` |
| `cardinals` | lines | on | N, E, S, W on the horizon (the letters come from the `cardinals` attribute); needs the site | `cardinal` |
| `fov` | overlays | on | the field-of-view rectangle around the mount | `fov` |
| `fov_compass` | overlays | off | north and east arrows at the rectangle | `fov` |
| `mount_crosshair` | overlays | on | the mount crosshair | `crosshair` |
| `selection` | overlays | on | the ring around the selected object | `selection` |
| `user_objects` | overlays | on | the host's own objects (by name and J2000 coordinates) as diamonds, searchable and selectable; see [User objects and the observation list](#user-objects-and-the-observation-list) | `user_object` |
| `observation_list` | overlays | on | the host's observation list: numbered rings in order, an optional path and the next target highlighted | `list_marker`, `list_next`, `list_path` |
| `allsky` | sky | on | the continuous all-sky picture from HiPS tiles (the pack's offline map, finer tiles when the host supplies them), under everything; see [All-sky imagery](#all-sky-imagery) | n/a |

Notes:

- **Framing without the overlays.** The selection ring and everything the mount draws are four ordinary layers: `selection` (the ring around the selected object), `mount_crosshair` (the mount crosshair), `fov` (the field-of-view rectangle) and `fov_compass` (its N and E letters). The mount has no text label of its own. `element.layers = { selection: false, mount_crosshair: false, fov: false, fov_compass: false }` hides them all in one assignment (the selection itself stays, only its ring goes) and `{ selection: true, mount_crosshair: true, fov: true, fov_compass: true }` brings them back; nothing else changes.
- A **label** layer needs its parent: `star_labels` needs `stars`, `deep_sky_labels` needs `deep_sky_objects`, `fov_compass` needs `fov`, `selection` draws on the selected object's own layer.
- A layer marked **Later** (none is, now) is in the catalogue and can be switched, but draws nothing yet (it needs data or a feature that is not in the pack or the component). `layerDefs[].later` says so, and a host should grey the switch with that reason.
- Switching a layer never changes what another layer's objects answer to a tap: hit targets belong to the layers `stars`, `planets`, `deep_sky_objects`, `user_objects`, `satellites` and `comets` only (a test checks it; `satellites` and `comets` were added with their data, and like `user_objects` their markers answer before a star or object under them, because the host asked to see them). The exceptions are the markers a layer owns that answer before a star or object under them: `planets` (the Sun, the Moon and the planets: a body within the tap radius wins over a star or object, so switching `planets` on can turn a star hit into a body hit), `user_objects`, `satellites` and `comets`; and `landscape`: a tap below its horizon is on the ground and selects nothing (see [landscape](#landscape)).
- Old ids from before the catalogue (`constellations`, `boundaries`, `objects`, `bodies`, `grid`, `crosshair`, `labels`) are still accepted on input and map to the new ids (`labels` switches `star_labels`, `deep_sky_labels` and `constellation_names`).

## Satellites and comets

Both layers are off by default and draw only what the host fed ([api](api.md#satellites-and-comets-the-host-feeds-the-elements)) at the component's time. They are ordinary layers: the ids `satellites` and `comets` are the ones of the catalogue since the first release, only their `later` flag is gone.

- **Satellites** are small squares (theme colour `satellite`). By default only a satellite above the horizon of the place is drawn (`showAllSatellites = true` draws them all). The ISS, the Chinese Space Station and Hubble carry their name; any other satellite is named when it is selected. The object card (`info`) shows the element epoch, its age and a **stale** mark when the time shown is more than 14 days from the epoch, the altitude and azimuth, the range, whether it is in sunlight and whether it is a **visible pass** (above the horizon, in sunlight, the Sun more than 6 degrees below the horizon at the place). The visible pass is cheap and exact enough for a flag (a cylindrical Earth shadow, no refraction, no brightness): it is not a prediction of how bright the satellite is.
- **Comets** are a small ring (theme colour `comet`) with a short tail marker that points away from the Sun along the sky, always the same length on screen (it says the direction, not how long the real tail is). Comets of estimated magnitude 12 or brighter are named; the others when selected. `info` gives the magnitude estimate, the distances and the same epoch, age and stale fields.
- **Colours** are in every theme: the default `#7fd8ff` and `#9dffb4`, high contrast cyan and green, light `#0b6a8f` and `#1b7a3a`, and the night theme strictly red (G = B = 0: 220,0,0 and 255,0,0; a test checks the tokens and every pixel of the rendered night image with both layers drawn).
- **Taps and selection.** A satellite or comet marker is a hit target (a tap radius at least as large as the marker), selected like any object (`select` ring, `selectHostId('sat:25544')`), and answers `sky-tap` with `host_id` `sat:<NORAD>` or `comet:<designation>`. The marker answers while its layer is on and never changes what another layer answers.
- **State export.** `getState().satellites` and `.comets` (absent when none is drawn) are lists of `[id, x, y]`; the marks have `kind` `satellite` or `comet`.

## Planets' moons

The layer `planet_moons` (on by default since 2026-12-18; parent `planets`) draws the major natural satellites of Mars (Phobos, Deimos), Jupiter (Io, Europa, Ganymede, Callisto), Saturn (Mimas, Enceladus, Tethys, Dione, Rhea, Titan, Iapetus), Uranus (Miranda, Ariel, Umbriel, Titania, Oberon) and Neptune (Triton) at their true places around the planet ([ADR 0021](adr/0021-the-planets-moons-are-fitted-to-the-jpl-satellite-ephemerides-and-drawn-by-a-layer.md), numbers and sources: [ephemeris](ephemeris.md#planets-moons)). It needs a time (`setTime`, `now`) and the planet in the body list (the component's own or the host's: the moons follow the planet as drawn).

- **A moon is a dot** (theme colour `body`, with a halo in the sky colour so one in front of a disc shows), of three sizes by its mean opposition magnitude (4.6 to 6.5: 3.4 px, to 11: 2.6 px, fainter: 1.9 px, times the density). **A moon in the planet's shadow is a ring**, not a filled dot.
- **Hiding.** A moon behind the globe is not drawn; one in front of it is. A planet is drawn at least 7 px wide (the picture of ADR 0018's bodies): a moon that falls inside that stand-in disc is not drawn, so at a wide field the layer is silent and the moons appear as the view zooms in (Jupiter's: from about a degree on a phone; the small systems of Mars and Neptune only at the narrowest fields).
- **Labels** (the name, English unless the host sets `moonNames`) appear only for a moon that stands clear of the planet's disc by more than 18 px (times the density), where there is room (the usual label placement), and for the selected moon.
- **Taps.** A moon is a hit target of this layer: the nearer of the planet and the moon wins, selection ring included; `sky-tap` carries `host_id` `moon:<key>` (`moon:io`, `moon:titan`...), `info(id)` has `kind: 'moon'`, the `planet`, the offset from it in arcseconds, `mag`, `eclipsed` and `behind_planet_side`. Searchable by name while the layer is on and a time is set.
- **State export.** `getState().planet_moons` is `[id, x, y, r, eclipsed]` per dot (absent when none is drawn).
- **Not drawn:** the shadow a moon casts on the globe, Saturn's rings in front of or behind a moon, a moon's own picture, orbit lines.

## Landscape

The `landscape` layer draws the ground and the skyline around the horizon; it needs the site (latitude and sidereal time), like the horizon line. It is over the stars, the lines and the pictures, and under the labels, the planets' discs and the object ellipses (those are overlays).

- **Procedural (the default, no picture, no licence).** The ground below a gentle skyline (0 to about 2.4 degrees, the same on every machine), in the theme's `ground` colour, lighter at the skyline and darker toward the nadir.
- **Panorama.** The host decodes an equirectangular picture (`createImageBitmap`) and tells the component its size and vertical span: `element.setLandscapeImage(bitmap, { vspanDeg })`. Pixel column `x` of a `w`-wide picture shows azimuth `north_offset + 360 * (x / w - 1/2)` (from true north through east; the picture looks outward, as a photo does), row `y` of `h` shows picture altitude `vspan * (1/2 - y / h)`. `vspan_deg` is 180 for a full sphere (2:1) and less for a band.
- **Controls** (`element.landscape`, partial merge, numbers clamped, unknown keys ignored): `north_offset_deg` (the compass azimuth of the picture's centre column), `level_deg` (the picture's horizon is raised by this much, -30 to 30), `tilt_deg` and `tilt_az_deg` (the horizon is higher by `tilt * cos(az - tilt_az)`: for a camera that was not level), `opacity` (0 to 1), `brightness` (a multiplier, 0 to 2), `pano` (`null` for procedural, or `{w, h, vspan_deg}`; at most 8192 x 4096, wider than tall; an invalid one is an error and changes nothing).
- **Night theme.** The landscape's luminance is multiplied by the theme's `landscape_tint`, pure red at night, so green and blue are exactly 0 (a test checks every vertex, and the CPU raster's every pixel).
- **The tap rule.** A tap below the landscape's horizon (the picture's row of altitude 0 after the level and tilt; the whole procedural ground) is the user tapping the ground: it selects nothing, even if a star or object is drawn behind it. Above the horizon line a tap reaches the sky, even where a tree is painted (the component never reads the picture's pixels).
- **State export.** `getState().landscape` has `textured`, `triangles`, `ground_triangles`, `opacity`, `brightness`; absent when nothing is drawn.
- **Privacy.** The component never fetches or stores a landscape: the host gives it a decoded bitmap. A user's own photo stays on the device, see [landscapes](landscapes.md).
## All-sky imagery

The `allsky` layer draws a continuous picture of the sky from HiPS-style tiles ([ADR 0016](adr/0016-continuous-imagery-hips-style-tiles-an-offline-base-map-online-detail-through-a-host-interface.md)), under everything else (stars, lines, labels).

- **Tiles.** A survey is a set of HEALPix NESTED pixels of a coarse order, each with a small picture. Each frame the core chooses the order from the pixel scale (a tile pixel is at most 1.25 screen pixels, clamped to the survey), lists the tiles on the screen (a sample grid, nearest the middle first) and draws the ones the host has loaded. A tile is a mesh of 8 to 32 cells a side of points of the continuous HEALPix map, projected exactly, so it is right in the sky and in the horizon view and has no seam with its neighbours.
- **No hole, no pop.** A tile is drawn over its ready ancestors (coarse first); a new tile fades in over a quarter of a second; a tile edge whose neighbour is not there (the boundary of a sparse region, or a tile still loading) fades out over one mesh cell. Nothing waits for a tile: a failed or slow tile leaves the frame as it was (the host marks a tile that does not exist with `absent`, nothing finer is asked for under it, and retries a failed one after 30 s).
- **Which tiles to load.** `tiles_wanted` (the host reads it after each frame): the coarsest missing tile of each chain first, then the nearest the middle, at most 24 asked per frame (48 in the core); the element keeps at most 6 requests in flight and asks for no tile twice.
- **The offline sky.** The pack's tile files (pack-format section 8a) make survey 0: Gaia colour map for the whole sky and the Milky Way regions, the DSS2 detail around the framing targets is survey 2, an *overlay*: luminance tiles with no Gaia pixel, added as light to the base when drawn (the finest ready tile of a place only, never over a finer replacing survey that is sharp there). They are loaded after the first frame.
- **A survey's look.** `setSurveyLook` blends a survey over what is under it, darkens or lifts it (gamma, gain), and can fade it with the field of view (`far` at `from` degrees, the near values at `to`). At opacity 0 its tiles are neither drawn nor asked for. The demo shows Gaia at a wide field and eases into the DSS2 colour between 40 and 15 degrees.
- **Fading the imagery by field.** `layers = { imagery_fade: { from_deg: 90, to_deg: 40 } }` multiplies every survey's opacity (the Gaia base, the DSS detail, a host's own surveys) by 1 at 40 degrees wide and narrower, 0 at 90 and wider, eased between (smoothstep); `null` (the default) is no fade, so nothing changes unless the host asks. It composes with each survey's own look, and at 0 the tiles are neither drawn nor asked for. With `{ from_deg: 90, to_deg: 40 }` a person sees: at 90 degrees no imagery (stars and lines on the plain sky, as with `allsky` off), at 60 degrees the imagery at about 65% opacity, at 40 degrees the imagery in full. `to_deg` must be above 0 and below `from_deg`, which is at most 360; anything else means no fade. Set only the star limit and this to keep a wide field uncluttered and show the imagery where it helps.
- **Overlay surveys.** `overlay: true` in a survey says its pictures are light to add (screened on dark themes, tinted red at night, ink multiplied on the light theme), not pictures that replace the sky.
- **Softer Gaia grain.** The base (survey 0, Gaia colour, no finer than 81 arcsec a pixel) is sampled from a coarser mip level once a texel covers more than two screen pixels (up to 1.5 levels, a plain blur): the blocks of the source are not shown as detail, and nothing is invented; the DSS detail that is added over it carries the real detail where there is any. A host's own surveys and the DSS tiles are never softened. This is in the GL backend only (the CPU raster used by the goldens draws the same tiles bilinear).
- **Themes.** The default theme shows the pictures' own colours (blended over the background); the night theme takes the luminance multiplied into the red tint (green and blue exactly 0, tested); the light theme draws the luminance as ink on the paper.
- **Coverage first, detail kept.** The whole screen is covered by one order coarse enough to need at most 128 tiles; the 48 nearest the middle are refined order by order (tiers), so a wide field never shows a blob of detail on a bare sky. A ready tile up to two orders finer than the field wants stays drawn, scaled down, while it is on the screen (the finest ready tile of each place wins; a coarser one only fills what the finer ones do not cover): zooming out a step or two never swaps a sharp picture for its soft parent. A survey that starts up to two orders finer than the field wants keeps what it has loaded and asks for nothing.
- **Texture memory.** The element keeps at most 160 MB of tile textures; tiles of orders 0 to 2 (the base) never go; the others go only when not drawn in the last 60 frames, longest unused first and the finest first among equals, and are asked for again when they are wanted. `element.tileStats` shows `ready`, `fading`, `memory_bytes`, `drawn`, `finest_drawn`.
- **A host's own survey** (online detail): `element.addSurvey({id, order_min, order_max, tile_w}, source)`; `source(order, npix)` returns an `ImageBitmap`, a `Blob`, bytes, or `null` for a tile that does not exist, and throws on a network error. A survey with `order_min` finer than the screen needs says nothing until the view is sharp enough. The component never fetches.

## The view: the ground is always level

The view is always the one from the ground ([ADR 0020](adr/0020-the-ground-is-always-level-and-bodies-are-searchable.md), which replaced the choice of ADR 0013): the zenith is up, the horizon is level, a horizontal drag turns the azimuth and a vertical drag changes the altitude, which is held between -89.99 and 89.99 degrees (the camera may look below the horizon; no roll, no upside-down; at the zenith and the nadir the azimuth keeps turning). **Time moves the sky, not the ground**: `setTime`, `stepTime`, live mode and `setPlace` rotate the stars, bodies and objects over the fixed horizon and alt-az grid, and the centre keeps its altitude and azimuth. It needs no `setSite` to be level (the element starts at a default site). `setViewAltAz(alt, az, fov)` looks at a place of the local sky. `getView()` and the `sky-view` event carry `mode` (always `'horizon'`), `az_deg`, `alt_deg` and `roll_deg` (always 0). `viewMode` is deprecated and ignored. The demo has no view switch.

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

`crates/skyview-core/tests/layers.rs` (every layer draws when on and leaves nothing when off, the id list, unknown ids, a property test that toggling a layer never changes the hit of the others), `crates/skyview-render/tests/layers.rs` (a CPU-raster golden hash per layer on and off, in `tests/golden/layers.txt`) `tests/e2e/layers.spec.ts` (the demo's panel and the state export, on a phone and an iPhone viewport).
