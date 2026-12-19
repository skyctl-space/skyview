# Demo guide

The demo is a small plain TypeScript page (`demo/`) over the `<sky-view>` element: the real sky data pack, search, tap to select, the field-of-view rectangle, themes, site and time, and a draggable mount crosshair. It is the main test vehicle of the component and is hosted on GitHub Pages (https://skyctl.space/skyview/ (the address GitHub Pages reports; the github.io address redirects there), after the first deploy).

## Controls

- **Search** (top): `M13`, `NGC 224`, `Vega`, `Orion`. Enter or a tap centres the object and opens its card.
- **Tap** an object or star: the card shows its names, kind, magnitude, size, constellation and J2000 position, its altitude now (from the Site tab) and a curve of the next 12 hours. **Search on AstroBin** is a plain link that opens AstroBin's search for the object in a new tab; the demo calls no API and sends nothing; it is greyed with its reason while the browser is offline.
- **Time** (the button under the search row, over the map): opens a strip with a slider that moves the time up to 3 days back or forward from the time it opened at, a **Now** button that returns to the present and follows the clock, and **Done**. The keys are listed on the strip and act only while it has the focus: arrows 1 minute, Shift and arrows 1 hour, PgUp and PgDn 1 day, N now, Esc closes.
- **Frame** (next to Time): shows or hides the camera's field rectangle. Drag inside the rectangle to place it apart from the mount crosshair.
- **Field**: a presets list (sensor and focal length), width, height and a rotation slider for the rectangle that follows the mount crosshair.
- **Mount**: drag the crosshair on the map; **Go to here** shows the RA and Dec a host would send to its mount (nothing is sent).
- **Site**: latitude, longitude and a UTC time (an example place, not a real one); the horizon, the altitude and the local sidereal time follow.
- **Display**: theme (dark, day, night which is red only, high contrast), layers, and **Credits**.
- **Landscape** (Layers panel): the ground under the horizon. *Procedural* is a soft ground under a gentle skyline; two bundled night panoramas (Poly Haven, CC0); or **My own picture**, an equirectangular panorama from your device (at most 8192 px wide, 4096 tall and 20 MB, at most as tall as half its width). Your picture is decoded in the browser and kept in memory only: it is not uploaded, not stored, and gone when you close the page. Sliders turn it (north offset), raise it (horizon level) and fade it (opacity). A tap on the ground selects nothing. How to make a picture: [landscapes](../landscapes.md).
- **View** (Layers panel): with the Landscape on, the view is the one from the ground: the horizon stays level, a sideways drag turns you around and an up or down drag tilts you (between 10 degrees under the horizon and the zenith). Tick **Sky-fixed (north up, like a chart)** to get the chart back. The demo remembers the choice on this device; [why](../adr/0013-horizon-view-the-ground-stays-level.md).
- **Credits** (the footer link): the data licences and credit lines, read from the pack manifest, and the bundled landscapes with their licence texts. The footer says: Code: MIT. Star data: ESA, CC BY-NC 3.0 IGO: non-commercial use; see Credits. Not legal advice.

## Copy it to any static web server

```sh
scripts/package-demo.sh demo-dist      # builds the wasm, fetches and builds the pack, bundles the page
```

`demo-dist/` is a plain folder with relative URLs (`index.html`, `demo.js`, `demo.css`, `pkg/`, `pack/`, and `colour/` when built with `SKYVIEW_COLOUR=1`: the DSS2 colour tiles, a separate non-commercial pack, see [data-sources](../data-sources.md)). Copy it to any static server (GitHub Pages, nginx or `python3 -m http.server`). The pack is fetched next to the page (`pack-base="pack/"`); the component itself never talks to the internet (the demo page can fetch finer sky pictures when the visitor leaves that switch on).

## Tests

`tests/e2e/demo.spec.ts` (Chromium phone viewport and WebKit iPhone viewport) reads the page's state export (`window.demoState()`) and the element, not pixels. `crates/skyview-render/tests/realdata.rs` is the golden of a real-data view (run with `SKYVIEW_PACK=<pack>`).
