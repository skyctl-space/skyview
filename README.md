# skyview

A testable sky map component for [SkyCtl](https://github.com/skyctl-space/skyctl): Rust compiled to WebAssembly, drawn with our own WebGL2 renderer through `web-sys`, behind a pure Rust core. It ships as a `<sky-view>` custom element, with its own tests, examples and theme support. Licence: MIT.

**Status: pre-0.1.** This is the seed from a framework spike: the projection, gestures, labels, hit testing, themes, the field-of-view overlay and the Moon and planets work and are tested. Real catalogues, context-loss recovery and inertia are not done yet. The API will change.

## Demo

A demo app (`demo/`: search, tap to select, layer switches, field-of-view rectangle, themes, site and time, a draggable mount crosshair) runs on the real data pack: https://skyctl.app/skyview/ (the organisation site's domain; the github.io address and, for a time, the old skyctl.space address redirect there; a saved list and settings kept on the old address do not follow to the new one). `scripts/package-demo.sh` builds it as a plain folder for any static web server. Guide: [docs/guide/demo.md](docs/guide/demo.md). Layers: [docs/layers.md](docs/layers.md).

## Data licences

The skyview code is MIT. The sky data packs carry their own licences, listed per file in the pack manifest, and you must follow them. The star data (ESA Hipparcos and Tycho-2) is CC BY-NC 3.0 IGO, credit "ESA". The deep-sky objects are OpenNGC (CC BY-SA 4.0), the star names are the IAU's (CC BY), the constellation figures are d3-celestial (BSD-3-Clause). Details: [docs/data-sources.md](docs/data-sources.md), [ADR 0009](docs/adr/0009-sky-data-keeps-its-own-licences.md). The optional DSS2 colour tiles are a separate, non-commercial pack (STScI images CC BY-NC-SA 4.0, the CDS HiPS ODbL-1.0): "Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS", survey P/DSS2/color (CDS/Aladin, doi:10.26093/cds/aladin/ht9n-7r). This is not legal advice.

## How it is built

- `crates/skyview-core`: pure, no GL, no browser. Scene, stereographic view, drag and pinch, culling, label placement, hit test, gesture state machine, themes, data pack interface, and the `DrawList` any backend draws.
- `crates/skyview-render`: `gl.rs` (WebGL2 for stars and discs, a 2D canvas overlay for labels, bodies, selection and crosshair; wasm32 only) and `cpu.rs` (tiny-skia and fontdue, byte-reproducible, used for golden images).
- `crates/skyview-wasm`: the wasm-bindgen API and `js/sky-view.js`, the custom element (`js/sky-view.d.ts` has the types).

## The host interface

```html
<sky-view theme="night" ra="83.8" dec="-5.4" fov="20" fov-rect="1.0,0.6,30" mount="83.8,-5.4"></sky-view>
```

- State in: attributes `theme` (built-in name, JSON, or `css`), `ra`, `dec`, `fov`, `layers`, `fov-rect="w,h,rotation"`, `mount="ra,dec"`, `frame="ra,dec"`, `frame-draggable`, `selected`, `pack`, `density`; properties `theme`, `bodies`, `setView()`, `refreshCssTheme()`.
- Events out: `sky-tap` and `sky-longpress` with `{ id, is_body, ra_deg, dec_deg, x, y, dist_px }` (`id` is `null` on empty sky and the sky point is still given, so a Go to an empty place works), and `sky-view` with `{ ra_deg, dec_deg, fov_deg }`.
- The camera's frame: `showFrame()` draws or hides it, `setFrame(ra, dec)` places it, event `sky-frame` ([api](docs/api.md#the-cameras-frame-the-field-rectangle)). Time slider: `time`, `setTime()`, `now()`, event `sky-time` and the maths `scrubOffset` / `scrubPosition` ([api](docs/api.md#time-sidereal-time-and-the-bodies-adr-0018-accuracy-and-sources)).
- Time: the element holds none until the host sets one (`setTime`, `stepTime`, `now()`, with `place` for the sidereal time); then it also computes the Sun, Moon and planets (accuracy: [docs/ephemeris.md](docs/ephemeris.md)), unless the host gives its own `bodies`. No threads, no `SharedArrayBuffer`: it works over plain HTTP.

Details: [docs/api.md](docs/api.md). All documentation: [docs/README.md](docs/README.md); decisions: [docs/adr/](docs/adr/README.md).

## Build and test

You need the Rust toolchain in `rust-toolchain.toml` (rustup installs it), `wasm-bindgen-cli` at the version in `Cargo.lock`, Node (LTS) and Python 3.

```sh
cargo test --workspace --exclude skyview-wasm     # core, gestures, golden images
cargo clippy --workspace --exclude skyview-wasm --all-targets -- -D warnings
cargo install wasm-bindgen-cli --locked --version "$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/[^0-9.]/,""); print; exit}' Cargo.lock)"
npm ci
TEST=1 scripts/build-wasm.sh && scripts/assemble.sh && scripts/build-react-example.sh
node scripts/wasm-hash.cjs                        # the wasm32 raster equals the native one
npx playwright install --with-deps chromium webkit
npx playwright test                               # phone-size Chromium and WebKit
UPDATE_GOLDEN=1 cargo test -p skyview-core -p skyview-render   # rewrite goldens; review the diff
```

The test strategy is in [docs/testing.md](docs/testing.md): the WebGL2 picture is deliberately not a golden (GPUs differ); the CPU raster is, and the browser and the native build must give the same bytes. A few WebKit specs (drag, pinch, wheel) are skipped because WebKit under Playwright has no DevTools-protocol touch; they run on Chromium.

## Try it on a phone

```sh
python3 scripts/serve.py 8000
```

Open `http://<computer-name>.local:8000/index.html` on a phone on the same network (plain HTTP, private addresses only). Other pages: `framing.html`, `themes.html`, `planetary.html`, `react.html`. The benchmark page posts its numbers back to the server, which prints them and saves them under `results/` (git-ignored).

## Themes

Four built-in themes (`default`, `night` which is red only, `high-contrast`, `light`), JSON themes with `"extends"`, and CSS custom properties (`theme="css"`, `--sky-*`). A change at runtime is a property set on the same element. See [docs/themes.md](docs/themes.md).

## How SkyCtl uses it

SkyCtl does not build this repository. It pins a release: a tag `vX.Y.Z` builds `skyview-X.Y.Z.tgz` (code: wasm, JS glue, `sky-view.js`, `sky-view.d.ts`, the font, the licences), `skyview-pack-X.Y.Z.tgz` (the data pack, per-file licences) and `skyview-artifact.json` (every file with its sha256, size and licence), attached to the GitHub release and nowhere else, with a build attestation. SkyCtl records the sha256 of the manifest and verifies the download. See [docs/releasing.md](docs/releasing.md) and [docs/integration.md](docs/integration.md).

## Licence

MIT, see [LICENSE](LICENSE). The bundled font and the dependencies are listed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
