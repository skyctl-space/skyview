# skyview API

Layers, bottom to top: `skyview-core` (pure Rust) -> `skyview-render` (CPU raster, WebGL2) -> `skyview-wasm` (wasm-bindgen host API) -> `sky-view.js` (custom element) -> a framework wrapper (see `examples/react/SkyView.tsx`).

## The element `<sky-view>`

Attributes (declarative state): `time` (ISO string), `live` (boolean), `place="lat,lon"` (east longitude positive; see Time below), `theme` (built-in name, JSON object, or `css`), `ra`, `dec`, `fov` (degrees; fov is the width of the element), `layers` (JSON, [layers reference](layers.md)), `cardinals` (`N,E,S,W` in the host's language), `mount-draggable`, `pack-base`, `fov-rect="w,h,rotation"` (degrees), `mount="ra,dec"` (absent: no crosshair, no rectangle), `selected` (object id), `pack` (URL of an SVP1 pack), `density`, `list-label` (the accessible list's name: the component contains no literal text).

Properties and methods: `time`, `live`, `place`, `setTime`, `stepTime`, `now`, `clearTime`, `setPlace`, `theme`, `refreshCssTheme()`, `bodies` (Moon, planets, Sun), `setView(ra, dec, fov)`, `setViewAltAz(alt, az, fov)`, `viewMode` (`'sky'` or `'horizon'`, see [layers](layers.md)), `fovDeg`, `getState()` (what is drawn, parsed JSON), `ready` (promise). Static helpers `SkyViewElement.coordsReady()`, `parseCoord(kind, text)` and `formatCoord(kind, deg, decimals)`: typed coordinates, see [coordinates](coordinates.md).
Events (DOM CustomEvents): `sky-tap`, `sky-longpress` (`detail: SkyPick`), `sky-view` (`detail: SkyViewChange`, at most once per frame), `sky-time` (`detail: SkyTimeChange`, see Time).

### Time, sidereal time and the bodies ([ADR 0018](adr/0018-time-and-bodies-the-host-sets-a-time-the-component-computes-the-sun-moon-and-planets.md), [accuracy and sources](ephemeris.md))

The element keeps a time only when the host sets one; without it nothing below is computed and a host that gives `setSite` and `bodies` sees no change.

- `setTime(t)` (a `Date`, milliseconds since 1970 or an ISO string; a bad value throws a `RangeError`), `time` (a `Date` or `null`; assigning is `setTime`, `null` is `clearTime`), `stepTime(seconds)` (from the time set, or from the clock when none; negative goes back), `now()` (follow the clock, renewed every second), `live` (true while following; assigning is `now()` or stop), `clearTime()`. `setTime`, `stepTime` and `clearTime` stop live mode.
- `setPlace(latDeg, lonEastDeg)` / `place` (`{lat_deg, lon_deg}` or `null`) / attribute `place="lat,lon"`: the observer. With a place and a time the element sets the apparent local sidereal time itself, so the horizon view, the altitude grid and the landscape follow the time; it also makes the Moon topocentric. `setSite(lat, lst)` still works and replaces the place.
- Event `sky-time`, `detail: {time_ms, iso, jd, live, lst_deg}` (`lst_deg` is `null` without a place; everything is `null` after `clearTime`), fired by each of the calls above, by each live tick and once when the element becomes ready with a time set.
- The of-date epoch (`setEpochJd`) follows the time while a time is set.
- Bodies: with a time set and no `bodies` assigned, the element draws the Sun, the Moon and Mercury to Neptune (ids 1 to 9, host ids `body:Sun`, `body:Moon`, `body:Venus`, ...), J2000, with `size_deg`, `phase` (illuminated fraction) and `limb_deg` (position angle of the bright limb). **The phase is drawn** from `phase` and `limb_deg`: the lit part is a half disc on the bright-limb side closed by the terminator (an ellipse), turned by the limb's direction through the view's own projection, so it stays right when the view is rotated or in a horizon view; the rest of the disc is a dim version of the theme's body colour (red only at night). A body without `limb_deg` (a host's own) is drawn as a whole disc: there is nothing to orient a phase by. **The host can override:** assigning a list to `bodies` (even `[]`) replaces them; assigning `null` gives them back. The getter returns what is drawn.
- Static helpers (after `await SkyViewElement.coordsReady()`): `bodiesAt(time, place?)` and `siderealDeg(time, lonEastDeg)`, the same numbers for a host that draws its own.

The attributes and the events are additive (ADR 0010's rule extends to them): none is renamed or removed once released.

`SkyPick = { host_id: string | null, id: number | null, is_body, ra_deg, dec_deg, x, y, dist_px }`. `id` is a star id from the pack, `1_000_000 + id` for a body, `null` for empty sky (then `ra_deg`/`dec_deg` are the sky point under the finger). This is the Go to payload. In pick mode (`setPickMode`) the event is `sky-pick` and its detail is a different shape, `SkyPickPoint = { ra_deg, dec_deg, ra_date_deg, dec_date_deg, x, y }` (a point, not an object); the two were once declared under one name in `sky-view.d.ts` and merged into one wrong type.

User objects and lists: `setUserObjects(list)`, `setList({ids, path, next})`, `setPickMode(on)` with the event `sky-pick` (`{ra_deg, dec_deg, ra_date_deg, dec_date_deg, x, y}`), `setEpochJd(jd)`, `selectHostId(hid)`, `hostPosition(hid)`, `precess(ra, dec, toDate)`. Host ids are `user:<id>`, `dso:<name>`, `star:<number>`, `body:<name>`. See [layers](layers.md#user-objects-and-the-observation-list) and ADR 0014.

Types: `crates/skyview-wasm/js/sky-view.d.ts`.

Landscape: property `landscape` (`{north_offset_deg, level_deg, tilt_deg, tilt_az_deg, opacity, brightness, pano}`, merged), `setLandscapeImage(bitmap, {vspanDeg})`, `clearLandscapeImage()`, event `sky-landscape`. See [layers](layers.md#landscape) and [landscapes](landscapes.md).
The pictures of the sky are the `allsky` layer's tiles (see [layers](layers.md#all-sky-imagery) and `addSurvey`); the old `imagery` layer of raw cutouts (property `imagery`, `images`, `imageAt`, event `sky-image`, attribute `no-images` for the cutouts) was removed. `no-images` still leaves the offline tile files out of the download.

## Size caps and what is refused

Everything the host hands in is bounded, and the byte length is checked BEFORE the text is parsed (a hostile or mistaken input costs nothing). A refused input is an error thrown to the caller with the cap named, and the previous state stays. The numbers are in `crates/skyview-core/src/limits.rs` and are tested by `crates/skyview-core/tests/hostile.rs` (deterministic seeds, a counting allocator and a time bound).

| Input | Cap |
|---|---|
| `setUserObjects(list)` (JSON text) | 4 MiB; at most 20,000 objects; id up to 64 characters (`user:` and 58 of letters, digits, `- _ : .`), name 120, kind 40, note 1,000 characters; `ra_deg` 0 to under 360, `dec_deg` -90 to 90, `size_arcmin` 0 to 600, `mag` -30 to 60, all finite; ids unique |
| `setList({ids, path, next})` (JSON text) | 512 KiB; at most 5,000 ids of at most 80 bytes |
| `theme`, `layers`, `setLandscape(...)`, `cardinals` (JSON text) | 64 KiB each (cardinals: four letters of at most 8 characters) |
| `bodies` | 64 KiB; at most 100 bodies |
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
