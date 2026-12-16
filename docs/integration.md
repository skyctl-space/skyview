# Integrating skyview into SkyCtl

## Pinning a release

A pushed tag `vX.Y.Z` makes a GitHub release with `skyview-X.Y.Z.tgz` and `skyview-X.Y.Z.tgz.sha256`. The package holds `skyview_wasm_bg.wasm`, `skyview_wasm.js`, `sky-view.js`, `sky-view.d.ts`, `DejaVuSansMono.ttf`, the font and project licences and a `SHA256SUMS`. SkyCtl pins it as it pins its vendor SDKs: a manifest with version, asset URL, size and sha256, a fetch script that downloads and verifies into a cache, and a web build that copies the files into `web/public/skyview/`. SkyCtl's CI then needs neither the Rust wasm target nor `wasm-bindgen-cli`. The licence files must be kept next to the font.

## Theme mapping

SkyCtl has `data-theme` = `night` (default), `day` and `red`. One function maps them (see `skyThemeFromSkyctl` in `examples/react/SkyView.tsx`):

- `red` maps to the built-in `night` theme, never derived from tokens.
- `night` maps to `default` with `background` from `--bg`, `label` from `--fg`, `constellation_line` and `grid` from `--muted`, `fov` from `--accent`, `crosshair` from `--danger`, and `density` 1.3 on a phone.
- `day` maps to `light` with the same overrides.

The shell reads the tokens with `getComputedStyle` and sets `el.theme = {...}` when `data-theme` changes (a `MutationObserver` on `<html>`), or sets `theme="css"` and the `--sky-*` variables in CSS and calls `refreshCssTheme()`.

Note: the built-in `night` theme is pure red (G = B = 0, tested). A host red theme that carries green and blue in its tokens will look less red than the sky; the host may pass its own tokens as a JSON theme, but then the red-only guarantee no longer holds for that theme.
