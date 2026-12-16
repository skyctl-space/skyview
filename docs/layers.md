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
| `imagery` | sky | off | survey and cutout images. **Later**: needs an imagery source | n/a |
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

## The view: horizon or sky-fixed

`element.viewMode = 'horizon'` makes the view the one from the ground ([ADR 0013](adr/0013-horizon-view-the-ground-stays-level.md)): the zenith is up, the horizon is level, a horizontal drag turns the azimuth and a vertical drag changes the altitude, which is held between -10 and 89.99 degrees (no roll, no upside-down; at the zenith the azimuth keeps turning). `'sky'` (the default) is the chart, north up. It needs `setSite`; the same place stays in view when the mode changes. `setViewAltAz(alt, az, fov)` looks at a place of the local sky. `getView()` and the `sky-view` event carry `mode`, `az_deg`, `alt_deg` and `roll_deg` (how far the zenith is turned from up at the centre: always 0 in a horizon view). The demo switches to the horizon view when the Landscape layer is on and offers "Sky-fixed (north up)" to go back; it remembers the choice, the component does not.

## Tests

`crates/skyview-core/tests/layers.rs` (every layer draws when on and leaves nothing when off, the id list, unknown ids, a property test that toggling a layer never changes the hit of the others), `crates/skyview-render/tests/layers.rs` (a CPU-raster golden hash per layer on and off, in `tests/golden/layers.txt`) and `tests/e2e/layers.spec.ts` (the demo's panel and the state export, on a phone and an iPhone viewport).
