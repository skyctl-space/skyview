# Architecture Decision Records

Decisions that shape skyview, in short [MADR](https://adr.github.io/madr/) form. Add one by copying [template.md](template.md) to the next number; never rewrite an accepted record, supersede it and link both ways. Process: [contributing](../guide/contributing.md).

| # | Title | Status |
|---|---|---|
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-own-repository-and-pinned-release-artifact.md) | The component lives in its own repository; SkyCtl integrates a pinned release artifact | Accepted |
| [0003](0003-mit-licence-public-repository-clean-room.md) | MIT licence, public repository, clean-room rule | Accepted |
| [0004](0004-all-rust-compiled-to-wasm.md) | All Rust, compiled to WebAssembly; no TypeScript fallback | Accepted |
| [0005](0005-renderer-own-webgl2-behind-a-pure-core.md) | Renderer A1: our own WebGL2 through web-sys, behind a pure core | Accepted |
| [0006](0006-testability-first.md) | Testability first | Accepted |
| [0007](0007-host-interface-and-themes.md) | State in, events out; a theme system whose night theme is strictly red | Accepted |
| [0008](0008-data-through-a-data-source-open-pack-format.md) | Data comes only through a data-source interface; the pack format is open | Accepted |
| [0009](0009-sky-data-keeps-its-own-licences.md) | Sky data keeps its own licences; the star files are ESA CC BY-NC; MIT code does not relicense data | Accepted |
| [0010](0010-layer-ids-are-additive-only.md) | Layer ids are a contract: additive only | Accepted |
| [0011](0011-imagery-dss2-red-cutouts-as-a-separate-nc-sa-pack.md) | Imagery: DSS2 red cutouts as a separate NC-SA pack, true-scale WCS placement, night tint | Accepted |
| [0012](0012-landscape-layer-procedural-default-equirectangular-panoramas-user-photos-stay-on-the-device.md) | Landscape layer: procedural default, equirectangular panoramas, user photos stay on the device | Accepted |
| [0013](0013-horizon-view-the-ground-stays-level.md) | Horizon view: the zenith is up, the ground stays level; a drag turns the azimuth and changes the altitude (held between -10 and 89.99 degrees); the chart stays the default. |
| [0014](0014-user-objects-the-observation-list-and-pick-a-point.md) | User objects, the observation list and pick-a-point: host ids, two layers, `sky-pick` with precession | Accepted |
| [0015](0015-source-files-are-mirrored-in-a-release-with-pinned-hashes.md) | Source files are mirrored in a public release with pinned hashes; the packer asks it first | Accepted |
| [0016](0016-continuous-imagery-hips-style-tiles-an-offline-base-map-online-detail-through-a-host-interface.md) | Continuous imagery: HiPS-style tiles, an offline base map (Gaia) with detail regions (DSS2 cutouts), online CDS detail as an advanced option | Accepted |
| [0017](0017-a-downloadable-pack-is-trusted-only-through-an-authenticated-index.md) | A downloadable pack is trusted only through an authenticated index (a pinned hash list first, a signed index later) | Accepted (Option A) |
| [0018](0018-time-and-bodies-the-host-sets-a-time-the-component-computes-the-sun-moon-and-planets.md) | Time and bodies: the host sets a time, the component computes the Sun, Moon and planets from published series | Accepted |
| [0019](0019-satellites-and-comets-the-host-feeds-the-elements-the-component-propagates-them.md) | Satellites and comets: the host feeds the elements, the component propagates them (near-Earth SGP4, two-body comets) | Accepted |
| [0020](0020-the-ground-is-always-level-and-bodies-are-searchable.md) | The ground is always level; the Sun, Moon and planets are searchable | Accepted |
| [0021](0021-the-planets-moons-are-fitted-to-the-jpl-satellite-ephemerides-and-drawn-by-a-layer.md) | The planets' moons: theories fitted to the JPL satellite ephemerides (2000 to 2050), drawn by the layer `planet_moons` | Accepted |
