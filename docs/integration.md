# Integrating skyview into a host app (the checklist)

For the people building a host (SkyCtl's web app, or any page). It says what the host must provide and what the component emits, and it is kept current: every pull request that changes the component's surface updates this page (the "Status" column). The host owns everything that is stored; the component draws, reports and never persists, never fetches, never asks the user for anything.

## The host provides

| What | How | Status |
|---|---|---|
| The component | `<sky-view>` custom element (`crates/skyview-wasm/js/sky-view.js`, wasm next to it) | done |
| Sky data | a pack folder (`pack-base`) or the data-source interface ([pack format](pack-format.md)); the host decides where the files come from, the component only reads what it is given | done |
| The observer's place and time | `setSite(latDeg, lstDeg)`; the host keeps the clock and calls it when time moves | done |
| Language of the few letters | `cardinals="N,E,S,W"`, `list-label`: the component has no literal text | done |
| Theme | tokens (`theme` or CSS custom properties with `theme="css"`); night is red only | done |
| The mount | `mount="ra,dec"`, `fov-rect="w,h,rotation"`, `mount-draggable` | done |
| A landscape picture | a decoded bitmap through `setLandscapeImage`; never fetched by the component | done |
| Which layers show | `layers` (ids are a contract, additive only, [layers](layers.md)) | done |
| The view | `viewMode = 'horizon'` (the ground stays level) or `'sky'`; `setView`, `setViewAltAz` | done |
| Typed coordinates | `SkyViewElement.parseCoord('ra'\|'dec'\|'deg', text)` and `formatCoord`: the host's forms use the same parser ([coordinates](coordinates.md)) | done |
| User objects, an observation list, pick-a-point | host hands lists in; see below | planned (next pull requests) |

## The component emits

| Event | Payload | Status |
|---|---|---|
| `sky-tap`, `sky-longpress` | `SkyPick` (`id`, `is_body`, `ra_deg`, `dec_deg`, `x`, `y`, `dist_px`) | done |
| `sky-view` | `ra_deg`, `dec_deg`, `fov_deg`, `mode`, `az_deg`, `alt_deg` (at most once a frame) | done |
| `sky-mount` | `ra_deg`, `dec_deg` (the crosshair was dragged) | done |
| `sky-pack`, `sky-pack-error` | what was loaded / why not | done |
| `sky-image`, `sky-landscape` | a picture is ready / a landscape changed | done |
| object selected, user object moved or removed, a point picked | see "planned" | planned |

## State for tests and accessibility

`getState()` and `getView()` (`mode`, `az_deg`, `alt_deg`, `roll_deg`), `layerDefs`, `images`, `imageAt`: what was drawn, never pixels. A browser test of the host waits for these.

## Rules the host can rely on

- Nothing is written to `localStorage`, cookies or the network by the component. The demo may (and says so).
- Layer ids, event names and the `SkyPick` shape change only by addition ([ADR 0010](adr/0010-layer-ids-are-additive-only.md)).
- Data keeps its licence: the host shows the credits of the pack it loaded (`sky-pack` carries them); the non-commercial files are separate ([data sources](data-sources.md)).
- The wasm is size-budgeted in CI (175,000 bytes gzip; the raises are recorded in [ADR 0005](adr/0005-renderer-own-webgl2-behind-a-pure-core.md)).
