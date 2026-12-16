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

## Objects, lists and picking a point

- Your own objects: `el.setUserObjects([{ id: 'user:<uuid>', name, ra_deg, dec_deg, kind?, size_arcmin?, mag?, note? }])` (J2000, replaces all, throws with the object named). They are searchable (`el.search`, kind `user`), selectable, tappable (`sky-tap` has `host_id`) and drawn on the layer `user_objects`.
- The list: `el.setList({ ids: ['user:..', 'dso:M 31', 'star:32349', 'body:Moon'], path: true, next: 0 })` draws numbered rings in order, the path and the next target (layer `observation_list`). The component keeps nothing: call it again when the list changes.
- Pick a point for a Go to or a new object: `el.setPickMode(true)`; listen to `sky-pick` (`ra_deg`/`dec_deg` J2000 and `ra_date_deg`/`dec_date_deg` of the date); `el.setPickMode(false)` clears the crosshair.
- Both layers are on by default; turn them off with `layers`. The night theme draws them in red only.
- Not stored anywhere: if the person's objects must survive a reload, the host keeps them (SkyCtl keeps them in its own storage).

