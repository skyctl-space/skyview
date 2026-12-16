# 0012. Landscape layer: procedural default, equirectangular panoramas, user photos stay on the device

- Status: Accepted
- Date: 2026-12-16

## Context

A sky view without the ground around it is hard to relate to the place you stand in. People want their own horizon, or at least a believable one. A landscape picture is a photograph: it carries a licence of its own, and a user's own photo of their garden is private.

## Decision

1. A new layer id `landscape` (additive, [ADR 0010](0010-layer-ids-are-additive-only.md)), group `lines`, default off. It needs the site, like the horizon line.
2. **Procedural by default**: no picture, no licence, no bytes: the ground under a gentle skyline, in the theme's colours.
3. **Equirectangular panoramas** (360 degrees across, a span of altitude down) given by the host as a decoded bitmap (`setLandscapeImage`). The pure core only places a mesh in alt-az (north offset, level, tilt) and projects it exactly through the view; the host decodes (`createImageBitmap`), the renderer textures. No codec in the wasm.
4. **Order**: over the stars, the lines and the pictures; under the labels, the planets' discs and the object ellipses (overlays).
5. **Taps**: below the landscape's horizon a tap selects nothing (the user is tapping the ground). The component never reads the picture's pixels, so a tree above the horizon line does not take taps.
6. **Night theme**: the landscape's luminance is multiplied by the theme's tint, red only, so green and blue are 0.
7. **Privacy**: the component never fetches, stores or sends a landscape. A user's own photo stays on the device: the demo reads it in the browser, keeps it in memory only, and refuses more than 8192 px wide or 20 MB with a visible message.
8. **Bundled panoramas** are only added with a licence verified at the source and quoted ([data sources](../data-sources.md)).

## Alternatives considered

- A fragment shader that unprojects every pixel: exact, but it needs the view's inverse and the site in the shader, and has no CPU twin for the goldens. The mesh is exact to a fraction of a pixel (a property test) and shares one code path with the CPU raster.
- A cube map: no seams to handle, but phones and stitchers make equirectangular pictures.
- Uploading the user's photo to a server for resizing: refused by rule 7.

## Consequences

The wasm grows by about 5 KB gzip. Goldens for the procedural ground, two north offsets, a level change and the night theme. The tap rule is the one place where a layer changes what another layer's objects answer to, and the layer test says so.
