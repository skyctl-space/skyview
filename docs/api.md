# skyview API

Layers, bottom to top: `skyview-core` (pure Rust) -> `skyview-render` (CPU raster, WebGL2) -> `skyview-wasm` (wasm-bindgen host API) -> `sky-view.js` (custom element) -> a framework wrapper (see `examples/react/SkyView.tsx`).

## The element `<sky-view>`

Attributes (declarative state): `theme` (built-in name, JSON object, or `css`), `ra`, `dec`, `fov` (degrees; fov is the width of the element), `layers` (JSON, [layers reference](layers.md)), `cardinals` (`N,E,S,W` in the host's language), `mount-draggable`, `pack-base`, `fov-rect="w,h,rotation"` (degrees), `mount="ra,dec"` (absent: no crosshair, no rectangle), `selected` (object id), `pack` (URL of an SVP1 pack), `density`, `list-label` (the accessible list's name: the component contains no literal text).

Properties and methods: `theme`, `refreshCssTheme()`, `bodies` (Moon, planets, Sun), `setView(ra, dec, fov)`, `setViewAltAz(alt, az, fov)`, `viewMode` (`'sky'` or `'horizon'`, see [layers](layers.md)), `fovDeg`, `getState()` (what is drawn, parsed JSON), `ready` (promise). Static helpers `SkyViewElement.coordsReady()`, `parseCoord(kind, text)` and `formatCoord(kind, deg, decimals)`: typed coordinates, see [coordinates](coordinates.md).
Events (DOM CustomEvents): `sky-tap`, `sky-longpress` (`detail: SkyPick`), `sky-view` (`detail: SkyViewChange`, at most once per frame).

`SkyPick = { host_id: string | null, id: number | null, is_body, ra_deg, dec_deg, x, y, dist_px }`. `id` is a star id from the pack, `1_000_000 + id` for a body, `null` for empty sky (then `ra_deg`/`dec_deg` are the sky point under the finger). This is the Go to payload. In pick mode (`setPickMode`) the event is `sky-pick` and its detail is a different shape, `SkyPickPoint = { ra_deg, dec_deg, ra_date_deg, dec_date_deg, x, y }` (a point, not an object); the two were once declared under one name in `sky-view.d.ts` and merged into one wrong type.

User objects and lists: `setUserObjects(list)`, `setList({ids, path, next})`, `setPickMode(on)` with the event `sky-pick` (`{ra_deg, dec_deg, ra_date_deg, dec_date_deg, x, y}`), `setEpochJd(jd)`, `selectHostId(hid)`, `hostPosition(hid)`, `precess(ra, dec, toDate)`. Host ids are `user:<id>`, `dso:<name>`, `star:<number>`, `body:<name>`. See [layers](layers.md#user-objects-and-the-observation-list) and ADR 0014.

Types: `crates/skyview-wasm/js/sky-view.d.ts`.

Landscape: property `landscape` (`{north_offset_deg, level_deg, tilt_deg, tilt_az_deg, opacity, brightness, pano}`, merged), `setLandscapeImage(bitmap, {vspanDeg})`, `clearLandscapeImage()`, event `sky-landscape`. See [layers](layers.md#landscape) and [landscapes](landscapes.md).
The pictures of the sky are the `allsky` layer's tiles (see [layers](layers.md#all-sky-imagery) and `addSurvey`); the old `imagery` layer of raw cutouts (property `imagery`, `images`, `imageAt`, event `sky-image`, attribute `no-images` for the cutouts) was removed. `no-images` still leaves the offline tile files out of the download.

## The wasm class `SkyView` (what the element calls)

State in: `set_user_objects`, `set_list`, `set_pick_mode`, `set_epoch_jd`, `select_host_id`, `resize`, `set_theme`, `set_view`, `set_layers`, `set_bodies`, `set_fov_rect`, `set_mount`/`clear_mount`, `set_selected`, `set_mag_limit`, `load_pack`.
Input: `pointer_down(id, x, y, t)`, `pointer_move`, `pointer_up(id, t)`, `wheel`, `tick(t)`. Time is always an argument.
Out: `set_on_event(fn)` (one callback, JSON strings), `draw_list_json()`, `labels_json()`, `pick_id(id)`.

## The core (pure)

`Scene::from_pack(&dyn Pack)`, `View` (stereographic; `project`, `unproject`, `drag_to`, `zoom_at`, `fov_corners_sky`), `build_draw_list(scene, view, theme, text_width) -> DrawList`, `hit_test`, `gesture::Gestures`, `Theme`. A backend takes a `DrawList` and knows no astronomy.

## Data packs

The core never reads a file: a host supplies a `Pack` (`stars()`, `segments()`). `SyntheticPack` (seeded) is for tests; `BinPack` reads/writes the little-endian `SVP1` format (17 bytes per star). The real catalogue packs (and their licences) are a separate decision.
