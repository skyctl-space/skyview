# Third-party licences

skyview itself is MIT (see `LICENSE`). It bundles one font and links these Rust crates; all are compatible with MIT. The exact crate versions are in `Cargo.lock`.

## Font: DejaVu Sans Mono

`crates/skyview-render/assets/DejaVuSansMono.ttf` is DejaVu Sans Mono, under the Bitstream Vera licence with public-domain changes (and Arev terms for imported glyphs). The full text is in `crates/skyview-render/assets/DejaVu-LICENSE.txt` and ships next to the font in every release package. The names "Bitstream Vera" and "DejaVu" may not be used for a modified font.

## Demo landscapes: Poly Haven (CC0)

`demo/landscapes/dikhololo_night.webp` and `demo/landscapes/moonless_golf.webp` are cropped, faded and re-encoded from the Poly Haven HDRIs "Dikhololo Night" and "Moonless Golf" by Greg Zaal (polyhaven.com), CC0 1.0. They are only in the demo, not in the component or the data pack. Source, hashes and the licence text quoted from the source are in `tools/landscapes/sources.json` and `demo/landscapes/LICENSE-DATA-landscapes-PolyHaven.txt`.

## Test data: the SGP4 verification set

`crates/skyview-core/tests/data/sgp4-verification.txt` holds 22 rows of numbers (test case inputs and the expected positions and velocities) selected from the verification set published with Vallado, Crawford, Hujsak and Kelso, "Revisiting Spacetrack Report #3", AIAA 2006-6753 (celestrak.org/publications/AIAA/2006-6753/), which the authors published so that others can check their implementations. Only the numbers are used, no source code. It is a test file, not in the component or the package.

`crates/skyview-core/tests/data/moons-horizons.json` holds numbers (apparent offsets of 19 planetary moons from their planet, at nine fixed UTC times) read from NASA/JPL Horizons (ssd.jpl.nasa.gov, observer tables for the satellite ephemerides JUP365, SAT441, MAR099, URA111 and NEP097); the fetch script is `tools/moons/fixtures.py`. No licence text comes with the service; only the numbers are used, as test expectations, and no private data. It is a test file, not in the component or the package. The satellite coefficients in `crates/skyview-core/src/moons_data.rs` are our own least-squares fit to the same ephemerides (`tools/moons/fit.py`, ADR 0021).

## Rust crates (runtime)

| Licence | Crates |
|---|---|
| MIT OR Apache-2.0 | serde, serde_json, ttf-parser, wasm-bindgen, web-sys, js-sys, hashbrown |
| MIT | libm, core_maths, slab, zmij |
| BSD-3-Clause | tiny-skia, tiny-skia-path |
| BSD-2-Clause | arrayref |
| MIT OR Apache-2.0 OR Zlib | fontdue |
| Zlib | foldhash |
| Zlib OR Apache-2.0 OR MIT | bytemuck |
| Unlicense OR MIT | memchr |
| (MIT OR Apache-2.0) AND Unicode-3.0 | unicode-ident |

The CPU raster (tiny-skia, fontdue, the font) is compiled into the test build only; the release package contains the WebGL2 renderer and the core.

The pack builder (`skyview-packer`, a tool: not in the package) also uses flate2 (MIT OR Apache-2.0) and `webp` (MIT OR Apache-2.0) with `libwebp-sys` (MIT), which compiles Google's libwebp (BSD-3-Clause) to encode the pictures; the tests use `image-webp` (MIT OR Apache-2.0) to make small test images.

## npm packages (development and tests only; none ships in the package)

React 18 and React DOM (MIT, used by the example), esbuild (MIT), TypeScript (Apache-2.0), binaryen (Apache-2.0, the `wasm-opt` tool), Playwright (Apache-2.0), pngjs (MIT).

## Catalogue data (the pack builder's inputs)

Not part of the code or of the release package. Each source, its licence as read, and the sources refused are in [docs/data-sources.md](docs/data-sources.md) and `tools/pack/sources.json`; `scripts/check-licences.mjs` fails the build if a source has no explicit licence on the allow-list. Share-alike data (OpenNGC, CC BY-SA 4.0) is a file of its own with its own licence text.

**The code is MIT; the data packs are not.** Each data file keeps its own licence (listed per file in `manifest.json`): stars from ESA's Hipparcos and Tycho-2 catalogues are CC BY-NC 3.0 IGO, credit "ESA" (`LICENSE-DATA-stars-ESA.txt`); the sky pictures are cutouts of the Digitized Sky Survey (STScI), CC BY-NC-SA 4.0 (`LICENSE-DATA-images-DSS2.txt`); objects are OpenNGC, CC BY-SA 4.0; the dark nebulae and emission regions are Lynds (1962) and Rodgers, Campbell and Whiteoak (1960), tables from the CDS VizieR catalogues VII/7A and VII/216, **terms not confirmed** (the owner's decision of 2026-12-18, see `docs/data-sources.md`); star names are the IAU's, CC BY; constellation figures are d3-celestial, BSD-3-Clause. [ADR 0009](docs/adr/0009-sky-data-keeps-its-own-licences.md). Not legal advice.

## The DSS2 colour tiles (a separate, non-commercial pack)

Not in the repository, the component package or the data pack. `skyview-packer fetch-colour` copies them from the CDS master (survey P/DSS2/color, doi:10.26093/cds/aladin/ht9n-7r) into a folder of their own. Credit: "Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS". STScI images: CC BY-NC-SA 4.0, non-commercial; the CDS HiPS states ODbL-1.0. The licence text with the full acknowledgement is `tools/pack/licenses/LICENSE-DATA-sky-DSS2-colour.txt` and travels with the tiles.

## The SkyCtl mark and the SkyView icon (`demo/brand/`)

`demo/brand/skyctl-mark.svg` is the SkyCtl project's own mark (the small-size variant of its telescope badge), and `demo/brand/favicon.svg` is the project's own icon for SkyView. They identify the project: the MIT licence of the code does not give a right to use the names, the mark or the icon for another product.

## Pictures of the Moon and the planets

`crates/skyview-wasm/assets/bodies.webp` (44 KB) holds discs made by `tools/bodies/make-atlas.mjs` from the maps listed with their sha256 in `tools/bodies/sources.json`.

- Moon: NASA's Scientific Visualization Studio, [CGI Moon Kit](https://svs.gsfc.nasa.gov/4720) (Lunar Reconnaissance Orbiter). [NASA's Images and Media Usage Guidelines](https://www.nasa.gov/nasa-brand-center/images-and-media/): "NASA content ... generally are not subject to copyright in the United States." No endorsement by NASA is implied.
- Mercury, Venus, Mars, Jupiter, Saturn, Uranus, Neptune: [Solar System Scope](https://www.solarsystemscope.com/textures/), licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/): "Distributed under Attribution 4.0 International license: You may use, adapt, and share these textures for any purpose, even commercially." Changed: seen as discs and made smaller. Saturn's rings are drawn by the component, not from a picture.
