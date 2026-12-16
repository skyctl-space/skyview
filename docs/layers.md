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
| `cardinals` | lines | off | N, E, S, W on the horizon (the letters come from the `cardinals` attribute); needs the site | `cardinal` |
| `fov` | overlays | on | the field-of-view rectangle around the mount | `fov` |
| `fov_compass` | overlays | off | north and east arrows at the rectangle | `fov` |
| `mount_crosshair` | overlays | on | the mount crosshair | `crosshair` |
| `selection` | overlays | on | the ring around the selected object | `selection` |

Notes:

- A **label** layer needs its parent: `star_labels` needs `stars`, `deep_sky_labels` needs `deep_sky_objects`, `fov_compass` needs `fov`, `selection` draws on the selected object's own layer.
- A layer marked **Later** is in the catalogue and can be switched, but draws nothing yet (it needs data or a feature that is not in the pack or the component). `layerDefs[].later` says so, and a host should grey the switch with that reason.
- Switching a layer never changes what another layer's objects answer to a tap: hit targets belong to the layers `stars`, `planets` and `deep_sky_objects` only (a test checks it).
- Old ids from before the catalogue (`constellations`, `boundaries`, `objects`, `bodies`, `grid`, `crosshair`, `labels`) are still accepted on input and map to the new ids (`labels` switches `star_labels`, `deep_sky_labels` and `constellation_names`).

## Tests

`crates/skyview-core/tests/layers.rs` (every layer draws when on and leaves nothing when off, the id list, unknown ids, a property test that toggling a layer never changes the hit of the others), `crates/skyview-render/tests/layers.rs` (a CPU-raster golden hash per layer on and off, in `tests/golden/layers.txt`) and `tests/e2e/layers.spec.ts` (the demo's panel and the state export, on a phone and an iPhone viewport).
