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
| User objects, an observation list, pick-a-point | `setUserObjects`, `setList`, `setPickMode`, host ids; see below | done |

## The component emits

| Event | Payload | Status |
|---|---|---|
| `sky-tap`, `sky-longpress` | `SkyPick` (`host_id`, `id`, `is_body`, `ra_deg`, `dec_deg`, `x`, `y`, `dist_px`) | done |
| `sky-view` | `ra_deg`, `dec_deg`, `fov_deg`, `mode`, `az_deg`, `alt_deg` (at most once a frame) | done |
| `sky-mount` | `ra_deg`, `dec_deg` (the crosshair was dragged) | done |
| `sky-pack`, `sky-pack-error` | what was loaded / why not | done |
| `sky-image`, `sky-landscape` | a picture is ready / a landscape changed | done |
| `sky-pick` | `ra_deg`, `dec_deg` (J2000), `ra_date_deg`, `dec_date_deg` (of the date), `x`, `y`: pick mode is on and the sky was tapped | done |
| a user object dragged to a new place | the host edits coordinates, or picks a point | not planned |

## State for tests and accessibility

`getState()` and `getView()` (`mode`, `az_deg`, `alt_deg`, `roll_deg`), `layerDefs`, `images`, `imageAt`: what was drawn, never pixels. A browser test of the host waits for these.

## Rules the host can rely on

- Nothing is written to `localStorage`, cookies or the network by the component. The demo may (and says so).
- Layer ids, event names and the `SkyPick` shape change only by addition ([ADR 0010](adr/0010-layer-ids-are-additive-only.md)).
- Data keeps its licence: the host shows the credits of the pack it loaded (`sky-pack` carries them); the non-commercial files are separate ([data sources](data-sources.md)).
- The wasm is size-budgeted in CI (300,000 bytes gzip, a tripwire for accidents; the raises are recorded in [ADR 0005](adr/0005-renderer-own-webgl2-behind-a-pure-core.md)).

## Objects, lists and picking a point

- Your own objects: `el.setUserObjects([{ id: 'user:<uuid>', name, ra_deg, dec_deg, kind?, size_arcmin?, mag?, note? }])` (J2000, replaces all, throws with the object named). They are searchable (`el.search`, kind `user`), selectable, tappable (`sky-tap` has `host_id`) and drawn on the layer `user_objects`.
- The list: `el.setList({ ids: ['user:..', 'dso:M 31', 'star:32349', 'body:Moon'], path: true, next: 0 })` draws numbered rings in order, the path and the next target (layer `observation_list`). The component keeps nothing: call it again when the list changes.
- Pick a point for a Go to or a new object: `el.setPickMode(true)`; listen to `sky-pick` (`ra_deg`/`dec_deg` J2000 and `ra_date_deg`/`dec_date_deg` of the date); `el.setPickMode(false)` clears the crosshair.
- Both layers are on by default; turn them off with `layers`. The night theme draws them in red only.
- Not stored anywhere: if the person's objects must survive a reload, the host keeps them (SkyCtl keeps them in its own storage).

## All-sky pictures (tiles)

- The pack's own tile files (role `tiles`) are loaded after the first frame; attribute `no-images` leaves them out. The event `sky-tiles` fires when they have all been read.
- `element.addSurvey({id: 1..255, order_min, order_max, tile_w}, source)` adds a survey whose tiles the **host** fetches: `source(order, npix)` returns a promise of an `ImageBitmap`, a `Blob`, bytes or `null` (the tile does not exist; throw for a network error). `removeSurvey(id)` takes it away. The component has no fetch code for tiles, keeps no tile in storage, asks at most 6 at a time and never the same one twice at once.
- A host that fetches from a server (the demo does, by default and with an off switch, from the CDS in Strasbourg) owns the politeness (limits, cache, credit) and tells its visitor who sees the requests.
- `element.tileStats` gives `{ready, fading, memory_bytes, drawn}`. The layer id is `allsky`.
