# Theme tokens

A theme is JSON (`Theme` in `crates/skyview-core/src/theme.rs`). Colours are `[r,g,b]` or `"#rrggbb"`. `"extends": "night"` starts from a built-in and overrides.

| key | meaning |
|---|---|
| `background` | sky colour |
| `star_mode` | `mono` (all stars `star_mono`) or `spectral` (`star_spectral[0..6]` = O B A F G K M) |
| `constellation_line`, `constellation_alpha` | segment colour and opacity |
| `label`, `font_family`, `font_px` | text |
| `horizon`, `grid`, `fov`, `crosshair`, `selection`, `body` | the other layers |
| `satellite`, `comet` | the satellites' squares and the comets' rings and tails (night: red only) |
| `marker_planned`, `marker_running`, `marker_done`, `marker_skipped` | the host's target markers by state ([api](api.md#target-markers-a-nights-plan-on-the-sky)); the selected one's brackets use `selection`; a shape tells the states apart too (night: four reds of different brightness) |
| `object`, `boundary` | deep-sky ellipses, constellation boundaries |
| `meridian`, `equator`, `ecliptic`, `altaz_grid`, `ground`, `cardinal` | the meridian, equator and ecliptic lines, the alt-az grid, the ground fill (drawn at 60 % opacity), the cardinal letters; the compass uses `fov` |
| `density` | 1.0 desktop, about 1.3 phone: scales star sizes, line widths, label size and the tap radius, not the sky |

Built-ins: `default`, `night` (red only: G and B are 0 in every token, asserted by a unit test on the tokens and by a pixel test on the rendered image, CPU raster and browser), `high-contrast`, `light`.

CSS custom properties (`theme="css"`): `--sky-background`, `--sky-star`, `--sky-line`, `--sky-label`, `--sky-horizon`, `--sky-grid`, `--sky-fov`, `--sky-crosshair`, `--sky-selection`, `--sky-body`, `--sky-object`, `--sky-boundary`, `--sky-meridian`, `--sky-equator`, `--sky-ecliptic`, `--sky-altaz-grid`, `--sky-ground`, `--sky-cardinal`, `--sky-satellite`, `--sky-comet`, `--sky-marker-planned`, `--sky-marker-running`, `--sky-marker-done`, `--sky-marker-skipped`, `--sky-font-family`, `--sky-font-size`, `--sky-density`. Read from the element's computed style; call `refreshCssTheme()` after the host changed a class. A host that switches to night should pass the built-in `night`, not derive it from tokens, so no stray blue can enter.
