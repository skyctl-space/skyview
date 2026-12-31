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
| The camera's frame (the map's Frame button) | `showFrame()`, `setFrame(ra, dec)`, `clearFrame()`, `frame-draggable`, event `sky-frame` | done |
| A night's plan on the sky (numbered, coloured targets) | `setMarkers(list)`, `markers`, event `sky-marker` | done |
| The time slider and Now | `time`, `setTime()`, `now()`, event `sky-time`, `SkyViewElement.scrubOffset` / `scrubPosition` for the slider's track | done |
| A landscape picture | a decoded bitmap through `setLandscapeImage`; never fetched by the component | done |
| Which layers show | `layers` (ids are a contract, additive only, [layers](layers.md)) | done |
| The view | always level (the ground stays level; `viewMode` is deprecated and ignored); `setView`, `setViewAltAz` | done |
| Typed coordinates | `SkyViewElement.parseCoord('ra'\|'dec'\|'deg', text)` and `formatCoord`: the host's forms use the same parser ([coordinates](coordinates.md)) | done |
| User objects, an observation list, pick-a-point | `setUserObjects`, `setList`, `setPickMode`, host ids; see below | done |
| Satellites and comets | `setSatellites` (OMM JSON), `setComets` (elements JSON), `showAllSatellites`; the host fetches and refreshes the elements; see [Feeding satellites and comets](#feeding-satellites-and-comets) | done |

## The component emits

| Event | Payload | Status |
|---|---|---|
| `sky-tap`, `sky-longpress` | `SkyPick` (`host_id`, `id`, `is_body`, `ra_deg`, `dec_deg`, `x`, `y`, `dist_px`) | done |
| `sky-view` | `ra_deg`, `dec_deg`, `fov_deg`, `mode`, `az_deg`, `alt_deg` (at most once a frame) | done |
| `sky-mount` | `ra_deg`, `dec_deg` (the crosshair was dragged) | done |
| `sky-pack`, `sky-pack-error` | what was loaded / why not | done |
| `sky-deep`, `sky-deep-error` | the optional deep star pack (attribute `pack-deep`, [deep stars](deep-stars.md)) was read / why not | done |
| `sky-survey-state` | `{survey, state: 'unavailable' \| 'ok', message?}`: a host survey's source failed (offline, an error) or works again; once per change, quiet (see below) | done |
| `sky-landscape` | a landscape changed | done |
| `sky-pick` | `ra_deg`, `dec_deg` (J2000), `ra_date_deg`, `dec_date_deg` (of the date), `x`, `y`: pick mode is on and the sky was tapped | done |
| a user object dragged to a new place | the host edits coordinates, or picks a point | not planned |

## Slow devices

Four optional attributes ask the component to do less work per second. None is set by default, and without them every animation frame ticks and draws exactly as before (the goldens do not change). A value that is not a number above 0 is ignored (no cap); they can be set, changed and removed at any time.

| Attribute | Effect |
|---|---|
| `max-fps="15"` | at most 15 draws a second while the view moves (a draw that is skipped is simply the next beat's: the view itself is always exact) |
| `gesture-fps="10"` | the same cap while a finger, the mouse button or the wheel is on the map; without it `max-fps` applies. A lower rate while dragging or pinching |
| `idle-fps="4"` | once a beat drew nothing, look for a change only this often: a change the host makes while idle shows within one beat (0.25 s here); a finger, the mouse or the wheel on the map is never delayed by it |
| `pixel-ratio="1"` | cap the render resolution at this device pixel ratio (the device's own ratio, capped at 3 as before, is never raised) |

### Lowering the detail by itself

By default the component watches its own frames. When 40 beats in a row that drew each took more than 45 ms (an animation frame after one that drew; a `max-fps` cap that skips beats is not read as slowness), it lowers the render resolution one step at a time (the device's ratio, then 2, then 1.5, then 1: a step that would not lower it is skipped) and, from the first step on, leaves the finest pack tiles (order 7 and up) unrequested. It never changes what is drawn (objects, labels, layers). After 5 seconds without a slow beat, and not while a finger is on the map, it steps back up one level; if it falls again within 10 seconds the wait doubles (up to 80 seconds). Each change fires `sky-detail` with `{level, pixel_ratio, lowered, effects_off, mode, reason}` (`reason` is `slow`, `recovered` or `attribute`); `detailState()` says the same at any time. A host shows its own hint from the event.

| Attribute | Effect |
|---|---|
| `detail="off"` | never adapts (the same as before this was added) |
| `detail="low"` | starts at the lowest detail (ratio 1, no finest tiles) and stays there |
| `detail="auto"` or none | the watchdog above |

The thresholds (45 ms, 40 beats, 5 s) come from the design of issue #87; the test (`tests/e2e/detail.spec.ts`) makes every draw slow on purpose. They have NOT yet been measured on a throttled Chromium (CPU 6x) or on Safari over plain HTTP: that pass is open on the issue, and a number that proves wrong changes one constant (`SLOW_FRAME_MS`, `SLOW_FRAMES`, `UP_AFTER_MS` in `sky-view.js`).

Measured in Playwright's WebKit (iPhone 13 profile, a 60 degree pan, a 4 s run): without a knob the median animation frame is 17 ms with p95 34 ms; `pixel-ratio="1"` p95 20 ms (the canvas 390 x 584 instead of 1170 x 1752); `max-fps="15"` p95 20 ms. Chromium in software GL (the slowest case): median 400 ms without, 150 ms with `pixel-ratio="2"`, 50 ms with `pixel-ratio="1"`. A real Safari with its JIT off is a separate manual check ([#67](https://github.com/skyctl-space/skyview/issues/67)).

## State for tests and accessibility

`getState()` and `getView()` (`mode`, `az_deg`, `alt_deg`, `roll_deg`), `layerDefs`: what was drawn, never pixels. A browser test of the host waits for these.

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

## Feeding satellites and comets

The component never fetches orbital elements (it makes no request at all, and the demo bundles none: the data licences are unclear for redistribution and the data is old in days). The host gets them, checks its own size limits, and hands them over; the component validates them again.

```js
const sky = document.querySelector('sky-view');
sky.setPlace(48.1, 11.6); sky.now();                  // satellites need a place and a time, comets a time
const r = sky.setSatellites(omm);                     // an array of OMM objects (or its text); returns {accepted, skipped_deep_space}
sky.setComets(comets);                                // {accepted, skipped_hyperbolic}
sky.layers = { satellites: true, comets: true };      // both are off by default
sky.showAllSatellites = false;                        // only those above the horizon
```

- **Satellites: OMM JSON.** `https://celestrak.org/NORAD/elements/gp.php?GROUP=stations&FORMAT=json` (the space stations), `?CATNR=20580&FORMAT=json` (Hubble), `GROUP=visual` and others give exactly the array `setSatellites` takes; Space-Track's `gp` class with `format/json` does too. The host uses the JSON form because it carries 6-digit catalogue numbers (the TLE text format cannot) and the epoch in a field that needs no century guess.
- **Be polite and say so.** CelesTrak asks (usage policy, read 2026-12-17) that an application download an element set only when it will use it and not more often than the data changes (every 2 hours for the GP data), ask for compressed responses, and keep a copy. The host owns that: fetch at most once a day or two, store the last good set and its date, and show the age. The component helps with the age: `info(id).epoch`, `age_days` and `stale` (more than 14 days from the time shown).
- **Comets.** The Minor Planet Center publishes heliocentric elements for comets (the format is described at minorplanetcenter.net/iau/info/CometOrbitFormat.html, fixed-width text, angles of J2000, perihelion time in TT); the host converts a line to `{designation, name, epoch_jd, perihelion_jd, q_au, e, incl_deg, node_deg, peri_deg, h_mag, k}` (the perihelion day to a Julian date, the epoch likewise, `k` from the slope parameter). The terms of the MPC's data for automated download and redistribution have **not** been checked by this project; read them before you fetch.
- **What comes back.** A report object, or a thrown error that names the object and the rule (`satellite 3: NORAD_CAT_ID must be 1 to 999999999`) with the previous elements kept. A set of 2,000 satellites is the cap; a host should feed the groups it needs (the stations, the visual group), not the whole catalogue.
- **Not stored, not fetched, not tracked.** The component keeps the last accepted set in memory only, and positions follow `setTime`. Following a satellite with a mount, other satellite types and deep-space orbits are not part of this.

## All-sky pictures (tiles)

- The pack's own tile files (role `tiles`) are loaded after the first frame; attribute `no-images` leaves them out. The event `sky-tiles` fires when they have all been read.
- `element.addSurvey({id: 1..255, order_min, order_max, tile_w}, source)` adds a survey whose tiles the **host** fetches: `source(order, npix)` returns a promise of an `ImageBitmap`, a `Blob`, bytes or `null` (the tile does not exist; throw for a network error). `removeSurvey(id)` takes it away. The component has no fetch code for tiles, keeps no tile in storage, asks at most 6 at a time and never the same one twice at once.
- A host that fetches from a server (the demo does not: its colour tiles come from its own server) owns the politeness (limits, cache, credit) and tells its visitor who sees the requests.
- `element.tileStats` gives `{ready, fading, memory_bytes, drawn, finest_drawn}`. The layer id is `allsky`.

## Feeding tiles from the host

The component never fetches a picture. A host that has a HiPS (or any HEALPix tile store: the SkyCtl server's own cache, a CDN, the browser's Cache API) gives the component a function and the component asks it for exactly the tiles it needs.

```js
const sky = document.querySelector('sky-view');
// def: { id: 1..255, order_min, order_max, tile_w, overlay? } ; id 0 and 2 are the pack's own surveys
sky.addSurvey({ id: 5, order_min: 5, order_max: 9, tile_w: 512 }, async (order, npix) => {
  const r = await fetch(`/hips/DSSColor/Norder${order}/Dir${Math.floor(npix / 10000) * 10000}/Npix${npix}.jpg`);
  if (r.status === 404) return null;            // the tile does not exist (a sparse survey): nothing finer is asked for under it
  if (!r.ok) throw new Error(`HTTP ${r.status}`); // the host cannot answer now: see "unavailable" below
  return r.blob();                              // or an ImageBitmap, or a Uint8Array of the encoded picture
});
sky.addEventListener('sky-survey-state', (e) => { /* { survey: 5, state: 'unavailable' | 'ok', message? } */ });
sky.removeSurvey(5);
```

- **The call.** `source(order, npix)` is asked with the HEALPix NESTED pixel `npix` of `order` (a tile is a square picture; the component does the projection and the mipmaps). It returns a promise of an `ImageBitmap`, a `Blob`, bytes (JPEG, PNG or WebP) or `null`. It is called at most 6 at a time, coarse tiles first, nearest the middle first, and never twice for a tile that is loaded or in flight. The orders the component asks for follow the zoom between `order_min` and `order_max`; a tile of the next orders is asked for only when the coarser one is there.
- **Three answers.** A picture: the tile is drawn (fading in over its parent). `null`: the tile does not exist, remembered for the session. A thrown error or a rejected promise: the host cannot answer now (offline, a server error, a rate limit); that tile is not asked for again for 30 seconds and the picture simply stays as it was (the coarser tiles, the pack's offline base under them): nothing is cleared, nothing blocks a frame.
- **Quiet state.** The first failure of a survey fires `sky-survey-state` with `state: 'unavailable'` and the error's message; it does not fire again for the next failed tiles, and fires `{state: 'ok'}` when a tile arrives again. It is not an error event and writes nothing to the console, so the host can turn it into one discreet notice (the demo does not show one: it has the offline base) and clear it on `ok`.
- **Orders.** `tile_w` is the width in pixels of one tile picture (512 for the CDS surveys, 64 for the pack's own); `order_min` is where the survey starts (a survey that starts finer than the field wants keeps what it has loaded for two orders and asks for its first order one order early, so the picture does not fall back to the soft base the moment the field passes it).
- **Politeness, caching, credit and the privacy of the request are the host's** (a SkyCtl server tile route should send `Cache-Control` and answer from disk). `element.tileStats` gives `{ready, fading, memory_bytes, drawn, finest_drawn}` for the host's own display or tests.

## The demo's own objects and list (a host example)

The demo (the Lists tab) is a worked example of the three calls above; the component stores nothing, the demo keeps the data in `localStorage` (`skyview-demo-lists`) and says so.

- **Add an object:** an "Add object" button opens a form with a name, RA, Dec (typed with `parseCoord`; a bare RA number is hours or degrees as the person chooses, never guessed: `ra_hours` or `ra_deg`), or **Pick on the map** (`setPickMode`) or **Use the map centre**. Ids are `user:<uuid v4>`, made by the host.
- **The list:** add the selected object, move up or down, make a target next, remove, clear, draw the path (`setList`).
- **Export and import (JSON only; CSV belongs to the SkyCtl server):** `{"format": "skyview-list", "version": 1, "objects": [{id, name, ra_deg, dec_deg, kind?, note?}], "list": {"ids": [...], "path": true, "labels": {"dso:NGC 6205": "M 13"}}}`. On import the file's object ids are only keys into the file: every object gets a new `user:<uuid>`, the list is rewritten through that map, and a list id that is not one of the file's objects must look like `dso:`, `star:` or `body:` plus plain characters or it is dropped. Names and notes lose control characters, line separators and lone surrogates and are cut at 120 and 500 characters; a position outside 0 to 360 and -90 to +90 is skipped (and counted in the message); a file over 1 MiB, over 5,000 objects or 5,000 list entries, not JSON, not this format or another version is refused with a plain message. Everything is shown with `textContent`.

## The demo's defaults and its place (a host example)

The component's own layer defaults are a contract and do not change. The demo opens with a fuller sky on top of them: the ground (`landscape`), the local meridian and the RA/Dec grid, and its **Reset to defaults** button restores exactly that. The saved choice of layers (`localStorage`) still wins on a later visit.

**Use my location** (Site tab) asks the browser for a position once, on the press: nothing is asked at load. The answer is rounded to 0.01 degree (about a kilometre), written into the latitude and longitude fields and used for this visit only; it is kept in `localStorage` only if the person ticks "Remember this place in this browser", and unticking forgets it. A refusal, a time-out (10 s), an unavailable position, an insecure page or a browser without geolocation each give a plain message and leave the typed place alone, with the manual way named. The position is never sent anywhere by the demo.
