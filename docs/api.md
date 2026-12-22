# skyview API

Layers, bottom to top: `skyview-core` (pure Rust) -> `skyview-render` (CPU raster, WebGL2) -> `skyview-wasm` (wasm-bindgen host API) -> `sky-view.js` (custom element) -> a framework wrapper (see `examples/react/SkyView.tsx`).

## The element `<sky-view>`

Attributes (declarative state): `time` (ISO string), `live` (boolean), `place="lat,lon"` (east longitude positive; see Time below), `theme` (built-in name, JSON object, or `css`), `ra`, `dec`, `fov` (degrees; fov is the width of the element), `layers` (JSON, [layers reference](layers.md)), `cardinals` (`N,E,S,W` in the host's language), `mount-draggable`, `frame` (`ra,dec`) and `frame-draggable` (the camera's frame, see below), `pack-base`, `pack-deep` (URL of the optional deep star pack, read the first time the field is under 3 degrees, [deep stars](deep-stars.md)), `fov-rect="w,h,rotation"` (degrees), `mount="ra,dec"` (absent: no crosshair, no rectangle), `selected` (object id), `pack` (URL of an SVP1 pack), `density`, `list-label` (the accessible list's name: the component contains no literal text).

Properties and methods: `time`, `live`, `place`, `setTime`, `stepTime`, `now`, `clearTime`, `setPlace`, `theme`, `refreshCssTheme()`, `bodies` (Moon, planets, Sun), `setSatellites`, `setComets`, `moonNames`, `showAllSatellites` (see [Satellites and comets](#satellites-and-comets-the-host-feeds-the-elements)), `setView(ra, dec, fov)`, `setViewAltAz(alt, az, fov)`, `viewMode` (deprecated, ignored: the ground is always level, see [layers](layers.md)), `fovDeg`, `getState()` (what is drawn, parsed JSON), `ready` (promise). Static helpers `SkyViewElement.coordsReady()`, `parseCoord(kind, text)` and `formatCoord(kind, deg, decimals)`: typed coordinates, see [coordinates](coordinates.md).
Events (DOM CustomEvents): `sky-tap`, `sky-longpress` (`detail: SkyPick`), `sky-view` (`detail: SkyViewChange`, at most once per frame), `sky-time` (`detail: SkyTimeChange`, see Time).

### Time, sidereal time and the bodies ([ADR 0018](adr/0018-time-and-bodies-the-host-sets-a-time-the-component-computes-the-sun-moon-and-planets.md), [accuracy and sources](ephemeris.md))

The element keeps a time only when the host sets one; without it nothing below is computed and a host that gives `setSite` and `bodies` sees no change.

- `setTime(t)` (a `Date`, milliseconds since 1970 or an ISO string; a bad value throws a `RangeError`), `time` (a `Date` or `null`; assigning is `setTime`, `null` is `clearTime`), `stepTime(seconds)` (from the time set, or from the clock when none; negative goes back), `now()` (follow the clock, renewed every second), `live` (true while following; assigning is `now()` or stop), `clearTime()`. `setTime`, `stepTime` and `clearTime` stop live mode.
- `setPlace(latDeg, lonEastDeg)` / `place` (`{lat_deg, lon_deg}` or `null`) / attribute `place="lat,lon"`: the observer. With a place and a time the element sets the apparent local sidereal time itself, so the horizon view, the altitude grid and the landscape follow the time; it also makes the Moon topocentric. `setSite(lat, lst)` still works and replaces the place.
- Event `sky-time`, `detail: {time_ms, iso, jd, live, lst_deg}` (`lst_deg` is `null` without a place; everything is `null` after `clearTime`), fired by each of the calls above, by each live tick and once when the element becomes ready with a time set.
- **The time slider** (the host draws it; the component supplies the calls and the maths). `time` / `setTime` read and set the map's time, `sky-time` reports every change, `now()` is the Now chip. For a slider, `SkyViewElement.scrubOffset(pos)` gives the offset in seconds for a track position from -1 to 1 (negative is the past) and `scrubPosition(seconds)` the position for an offset (after `coordsReady()`; the maths is `crates/skyview-core/src/scrub.rs`). The track reaches 3 days each side of an anchor time that the host keeps (the time the control opened at, or the last time set from outside); the middle is fine (the result snaps to 1 minute within an hour, 10 minutes within a day, 1 hour beyond) and the ends are coarse. The demo's Time strip is the pattern: the slider sets `setTime(anchor + offset)`, Now calls `now()`, a `sky-time` that the strip did not cause restarts the slider from that time, and the keys (arrows 1 minute, Shift 1 hour, PgUp and PgDn 1 day, N now, Esc close) act only while the strip has the focus and are listed on it.
- The of-date epoch (`setEpochJd`) follows the time while a time is set.
- Bodies: with a time set and no `bodies` assigned, the element draws the Sun, the Moon and Mercury to Neptune (ids 1 to 9, host ids `body:Sun`, `body:Moon`, `body:Venus`, ...), J2000, with `size_deg`, `phase` (illuminated fraction) and `limb_deg` (position angle of the bright limb). **The phase is drawn** from `phase` and `limb_deg`: the lit part is a half disc on the bright-limb side closed by the terminator (an ellipse), turned by the limb's direction through the view's own projection, so it stays right when the view is rotated or in a horizon view; the rest of the disc is a dim version of the theme's body colour (red only at night). A body without `limb_deg` (a host's own) is drawn as a whole disc: there is nothing to orient a phase by. **The host can override:** assigning a list to `bodies` (even `[]`) replaces them; assigning `null` gives them back. The getter returns what is drawn.
- **Pictures of the Moon and the planets** (`bodies.webp`, 44 KB, next to `sky-view.js`; `SkyViewElement.bodiesUrl` moves it; without it the bodies are plain discs). The Moon (any body of kind `moon`) and Mercury to Neptune (known by their English `name`, or by `image: 'mercury' | 'venus' | 'mars' | 'jupiter' | 'saturn' | 'uranus' | 'neptune'` for a host whose names are translated) are drawn as discs turned to their own north (the Moon: the pole of the ecliptic, within 1.6 degrees of its axis; the planets: the IAU rotation axes), their phase shaded as above. Saturn's rings are drawn, open as much as they really are at the body's place. The size is the body's true apparent `size_deg`, never under a 7 px radius (times the theme density) so a planet stays visible; a tap radius follows it. At night (a theme with `image_mono`) the pictures are their grey times the theme's tint, so red stays red. Credits and licences: [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md); the atlas is made by `tools/bodies/make-atlas.mjs` from the maps in `tools/bodies/sources.json`. The Moon's picture is not turned for libration (up to 8 degrees), the planets' not for their season.
- Static helpers (after `await SkyViewElement.coordsReady()`): `bodiesAt(time, place?)` and `siderealDeg(time, lonEastDeg)`, the same numbers for a host that draws its own.

- **Search finds the bodies** ([ADR 0020](adr/0020-the-ground-is-always-level-and-bodies-are-searchable.md)): `search('Moon')`, `'Jupiter'`, `'Sun'` (also `'Sol'`, `'Luna'`) return `{kind: 'body', id: 1000000 + body id, label, matched, ra_deg, dec_deg}` for whichever bodies are in force (computed, or the host's own `bodies`, which win), at the component's time; `info(id)` answers with `kind: 'body'`, `body_kind` (`'sun'`, `'moon'`, `'planet'`), `host_id` (`body:<name>`), `major_arcmin` (the apparent size), `phase` and the J2000 position. With no time and no host bodies there are none to find.

### The camera's frame (the field rectangle)

The rectangle is `fov-rect="w,h,rotation"` (degrees) drawn by the `fov` layer. It sits on the mount unless it was placed apart from it.

- `showFrame(on?)` draws or hides it (no argument toggles; the property `frameVisible` reads and assigns it). Turning it on with no mount and no place puts it in the middle of the view. This is what the host's Frame button calls.
- `setFrame(raDeg, decDeg)` (J2000, a `RangeError` for a number that is not finite) places it apart from the mount and draws it; the attribute `frame="ra,dec"` does the same; `clearFrame()` makes it follow the mount again. `frameCentre` is `{ra_deg, dec_deg}` or `null`.
- Attribute `frame-draggable`: a drag that starts inside the rectangle moves it by what the finger moved (the crosshair, when `mount-draggable`, takes the drag first; a frame that covers most of the map does not take drags, so the map can still be panned). The crosshair stays on the mount.
- Event `sky-frame`, `detail: {visible, ra_deg, dec_deg, source}` (`ra_deg` and `dec_deg` are `null` with no mount and no place; `source` is `'api'` for a call or attribute and `'drag'` for the person), fired by `showFrame`, `setFrame`, `clearFrame` and by every step of a drag.

### The view is always level (a deliberate pre-1.0 change, [ADR 0020](adr/0020-the-ground-is-always-level-and-bodies-are-searchable.md))

The element used to start as a chart (north up) and offered `viewMode = 'horizon'`. It is now always a horizon view: the zenith is up and the horizon horizontal whatever the pan and tilt (also looking below the horizon, down to -89.99 degrees), and **time moves the sky, not the ground**. A host that relied on the chart as the default sees the change; one that assigned `viewMode = 'horizon'` sees none. `viewMode` stays (ADR 0010): it reads `'horizon'`, assigning `'horizon'` or `'sky'` is accepted and ignored, anything else throws. `getView().mode` is always `'horizon'`.

### Planets' moons

The layer `planet_moons` ([layers](layers.md#planets-moons)) is on by default (like `cardinals`, `meridian` and `ecliptic`) and needs a time. `moonNames` (default `null`) is an object by key, `{ io: 'Io', titan: 'Titan' }`, that replaces the English names shown on the dots and in `info`; the keys are `phobos deimos io europa ganymede callisto mimas enceladus tethys dione rhea titan iapetus miranda ariel umbriel titania oberon triton`, an unknown key is ignored and a name is cut at 40 characters. Host ids are `moon:<key>` (`selectHostId`, `hostPosition`, `setList` take them) while the moon is placed; numeric ids are 5,200,000 and up (the position in the catalogue). `info(id)`: `kind: 'moon'`, `planet` (`jupiter`...), `mag` (the mean opposition magnitude), the offset from the planet `east_arcsec`, `north_arcsec`, `separation_arcsec`, `behind_planet_side` and `eclipsed`, and `ra_deg`, `dec_deg` (the planet as drawn plus the offset). `getState().planet_moons`: `[id, x, y, r, eclipsed]` per dot.

### Satellites and comets (the host feeds the elements)

The component places the host's satellites and comets at its own time (`setTime`, `now`); it never fetches an element set, stores nothing, and draws nothing until the host has fed some and switched the layer on (`satellites` and `comets` are off by default: [layers](layers.md#satellites-and-comets)). Elements and positions: [ephemeris](ephemeris.md#satellites-and-comets); how a host gets and refreshes them: [integration](integration.md#feeding-satellites-and-comets).

- `setSatellites(list)`: one format, **OMM as JSON** (CelesTrak and Space-Track `FORMAT=json`), an array of objects or its text. Keys read: `OBJECT_NAME` (optional, at most 80 characters), `NORAD_CAT_ID` (1 to 999,999,999, unique), `EPOCH` (`2026-12-15T12:34:56.789`, UTC, an optional `Z`; any other zone is refused), `MEAN_MOTION` (revolutions a day, over 0 to 30), `ECCENTRICITY` (0 to under 1), `INCLINATION` (0 to 180), `RA_OF_ASC_NODE`, `ARG_OF_PERICENTER`, `MEAN_ANOMALY` (degrees, -360 to 720), `BSTAR` (at most 1 in size); every key but `OBJECT_NAME` is required and every number finite. Other keys are ignored. Returns `{accepted, skipped_deep_space}`: an orbit with a period of 225 minutes or more (geostationary, GPS, Molniya) needs the deep-space model, which is **not included**, so it is skipped and counted, not an error. A structural fault, a number out of range or a duplicate NORAD number throws with the satellite's index and nothing is kept (the previous set stays).
- `setComets(list)`: an array of `{designation, name?, epoch_jd, perihelion_jd, q_au, e, incl_deg, node_deg, peri_deg, h_mag, k?}` or its text. Angles are of the ecliptic and equinox of J2000 and `perihelion_jd` is in TT, as the Minor Planet Center publishes them; `epoch_jd` is the epoch of the elements (it is what the stale mark counts from); `k` defaults to 10. `designation` is the id (1 to 40 characters, unique), `q_au` 0.0001 to 1000, `e` 0 to 10, `h_mag` -10 to 40, `k` 0 to 50. Returns `{accepted, skipped_hyperbolic}`: an ellipse and a parabola (e within 1e-8 of 1) are computed, a **hyperbola (e above 1.00000001) is refused with that reason: skipped and counted**, because its two-body motion needs the hyperbolic form of Kepler's equation, which is not included.
- `showAllSatellites` (default `false`): satellites below the horizon at the place are drawn only when it is `true`.
- What is placed: satellites need a time **and** a place (`setPlace`; a satellite is close, so its direction depends on where you stand; without them it has no position), comets need a time. With neither, nothing is drawn and `info()` answers with null positions. Positions follow `setTime`, `stepTime` and live mode like the bodies do.
- Ids: host ids `sat:<NORAD number>` and `comet:<designation>` (so `selectHostId`, `hostPosition` and `setList` take them); numeric ids 5,000,000 and up for satellites, 5,100,000 and up for comets (the position in the fed list). Searchable by name, designation and NORAD number while placed (kinds `satellite` and `comet`).
- `info(id)`: the element **epoch** (`epoch`, ISO UTC; `epoch_jd`), `age_days` at the component's time and `stale` (true when the time shown is more than 14 days from the epoch, in either direction; null without a time). Satellites add `norad_id`, `alt_deg`, `az_deg`, `range_km`, `sunlit` and `visible_pass` (above the horizon, in sunlight, with the Sun more than 6 degrees below the horizon at the place); comets add `mag` (the estimate `H + 5 log10(delta) + K log10(r)`), `r_au` and `delta_au`.
- A tap reaches a satellite or comet marker while its layer is on, before a star or catalogue object under it (see [layers](layers.md#satellites-and-comets)). Labels: the ISS, the Chinese Space Station (Tianhe) and Hubble by name (NORAD 25544, 48274, 20580, or a name that starts with ISS, CSS or HST or contains ZARYA, TIANHE or HUBBLE), comets of estimated magnitude 12 or brighter, and whichever is selected.

The attributes and the events are additive (ADR 0010's rule extends to them): none is renamed or removed once released.

`SkyPick = { host_id: string | null, id: number | null, is_body, ra_deg, dec_deg, x, y, dist_px }`. `id` is a star id from the pack, `1_000_000 + id` for a body, `null` for empty sky (then `ra_deg`/`dec_deg` are the sky point under the finger). This is the Go to payload. In pick mode (`setPickMode`) the event is `sky-pick` and its detail is a different shape, `SkyPickPoint = { ra_deg, dec_deg, ra_date_deg, dec_date_deg, x, y }` (a point, not an object); the two were once declared under one name in `sky-view.d.ts` and merged into one wrong type.

User objects and lists: `setUserObjects(list)`, `setList({ids, path, next})`, `setPickMode(on)` with the event `sky-pick` (`{ra_deg, dec_deg, ra_date_deg, dec_date_deg, x, y}`), `setEpochJd(jd)`, `selectHostId(hid)`, `hostPosition(hid)`, `precess(ra, dec, toDate)`. Host ids are `user:<id>`, `dso:<name>`, `star:<number>`, `body:<name>`. See [layers](layers.md#user-objects-and-the-observation-list) and ADR 0014.

Types: `crates/skyview-wasm/js/sky-view.d.ts`.

Landscape: property `landscape` (`{north_offset_deg, level_deg, tilt_deg, tilt_az_deg, opacity, brightness, pano}`, merged), `setLandscapeImage(bitmap, {vspanDeg})`, `clearLandscapeImage()`, event `sky-landscape`. See [layers](layers.md#landscape) and [landscapes](landscapes.md).
The pictures of the sky are the `allsky` layer's tiles (see [layers](layers.md#all-sky-imagery) and `addSurvey`); the old `imagery` layer of raw cutouts (property `imagery`, `images`, `imageAt`, event `sky-image`, attribute `no-images` for the cutouts) was removed. `setSurveyLook(id, {opacity, gamma, gain, far, from, to})` sets how a survey is shown (0: the pack's own); with `from` and `to` it changes with the field of view. `no-images` still leaves the offline tile files out of the download.

## Size caps and what is refused

Everything the host hands in is bounded, and the byte length is checked BEFORE the text is parsed (a hostile or mistaken input costs nothing). A refused input is an error thrown to the caller with the cap named, and the previous state stays. The numbers are in `crates/skyview-core/src/limits.rs` and are tested by `crates/skyview-core/tests/hostile.rs` (deterministic seeds, a counting allocator and a time bound).

| Input | Cap |
|---|---|
| `setUserObjects(list)` (JSON text) | 4 MiB; at most 20,000 objects; id up to 64 characters (`user:` and 58 of letters, digits, `- _ : .`), name 120, kind 40, note 1,000 characters; `ra_deg` 0 to under 360, `dec_deg` -90 to 90, `size_arcmin` 0 to 600, `mag` -30 to 60, all finite; ids unique |
| `setList({ids, path, next})` (JSON text) | 512 KiB; at most 5,000 ids of at most 80 bytes |
| `theme`, `layers`, `setLandscape(...)`, `cardinals` (JSON text) | 64 KiB each (cardinals: four letters of at most 8 characters) |
| `bodies` | 64 KiB; at most 100 bodies |
| `setSatellites(list)` (OMM JSON text) | 2 MiB; at most 2,000 satellites (and, before any is built, at most 4,000 `{` in the text); the fields above, all finite and in range; NORAD numbers unique |
| `setComets(list)` (JSON text) | 1 MiB; at most 2,000 comets (and at most 4,000 `{`); the fields above, all finite and in range; designations unique |
| `addSurvey` / surveys | 64 KiB; at most 16 surveys; tile width at most 4096 |
| A pack `manifest.json` | 1 MiB; a file at most 2 GiB and exactly the size and sha256 its manifest entry says, checked before it is parsed; a count inside a file is never trusted for an allocation (the file must hold the bytes it claims) |
| An `SVP1` pack | every star's ra, dec and magnitude finite; counts checked against the file length with checked arithmetic |
| A typed coordinate (`parseCoord`) | 64 characters after trimming |
| The renderer's text-width cache | emptied when it holds 4,096 entries |

A number that is not finite (`NaN`, `Infinity`) is refused by every setter that takes an angle, a size or a time (`setView`, `setViewAltAz`, `setSite`, `setEpochJd`, the `mount`, `fov-rect`, `ra`, `dec` and `fov` attributes): the call throws (an attribute warns on the console) and the state stays as it was. The one exception is `set_mag_limit(NaN)`, which means automatic. The observation list is resolved through an index (a host id is found in constant time), so a list at the cap costs no more than a short one.

The host should keep its own caps lower where it stores the data: SkyCtl stores at most 5,000 user objects, 200 lists, 5,000 items per list and notes of 500 characters; skyview's caps are the outer bound. A host that offers a paste box refuses text above 256 KiB and checks `file.size` before it reads a file (the demo's import checks 1 MiB).

## The wasm class `SkyView` (what the element calls)

State in: `set_user_objects`, `set_list`, `set_pick_mode`, `set_epoch_jd`, `select_host_id`, `resize`, `set_theme`, `set_view`, `set_layers`, `set_bodies`, `set_fov_rect`, `set_mount`/`clear_mount`, `set_selected`, `set_mag_limit`, `load_pack`.
Input: `pointer_down(id, x, y, t)`, `pointer_move`, `pointer_up(id, t)`, `wheel`, `tick(t)`. Time is always an argument.
Out: `set_on_event(fn)` (one callback, JSON strings), `draw_list_json()`, `labels_json()`, `pick_id(id)`.

## The core (pure)

`Scene::from_pack(&dyn Pack)`, `View` (stereographic; `project`, `unproject`, `drag_to`, `zoom_at`, `fov_corners_sky`), `build_draw_list(scene, view, theme, text_width) -> DrawList`, `hit_test`, `gesture::Gestures`, `Theme`. A backend takes a `DrawList` and knows no astronomy.

## Data packs

The core never reads a file: a host supplies a `Pack` (`stars()`, `segments()`). `SyntheticPack` (seeded) is for tests; `BinPack` reads/writes the little-endian `SVP1` format (17 bytes per star). The real catalogue packs (and their licences) are a separate decision.

## Trusting a downloaded pack: the pack index

A host that downloads a pack sets `el.packIndex` (an object or its text, the host's own `pack-index.json`, see [pack-index.md](pack-index.md)) **before** `pack-base` loads, and `packInstalledVersion` (`YYYY.M.N`) and `packAllowOlder` if it has one installed. The component then accepts only a manifest the index lists (a changed manifest, one not listed, one larger than its entry, or an older version is refused: `sky-pack-error`, nothing is loaded). Without `packIndex` the check is off (a pack inside the host's own package is pinned by the host). In wasm: `set_pack_index(json, installed, allow_older)`; an empty `json` removes the check; the index is capped at 256 KiB.
