# 0011. Imagery: DSS2 red cutouts as a separate NC-SA pack, true-scale WCS placement, night tint

- Status: Accepted
- Date: 2026-12-16

## Context

Objects are more useful with a picture. The pictures must be offline, small, honest about their size and orientation, and carry their own licence ([ADR 0009](0009-sky-data-keeps-its-own-licences.md)).

## Decision

1. **Source.** DSS2 red (STScI), CC BY-NC-SA 4.0, as cutouts for the Messier and Caldwell lists and the brightest planetary nebulae; a separate pack file with its own licence text and credit line, left out by a build that does not accept non-commercial data. Pan-STARRS is not bundled.
2. **Format.** An `images` section (`SVIM`): per object a WCS (centre, scale, rotation with north up, size) and an encoded WebP blob, lossy at a documented quality; strict limits, a bad WCS or a huge size is rejected ([pack format](../pack-format.md)).
3. **Placement.** The core maps the picture's tangent plane through the view with an 8 x 8 mesh whose corners are projected exactly: true position, size and orientation at any field of view. A property test compares the mesh with the exact projection.
4. **Fade.** A picture appears at 32 screen pixels and is full at 96.
5. **Decoding** is the host's (`createImageBitmap`); the core never decodes, and the wasm carries no image codec.
6. **Night theme** tints the pictures with the theme's `image_tint`, pure red, so green and blue are 0.
7. **Online detail** is not part of the component: it never talks to the internet; a host may add a source through the data-source interface.
8. The layer id `imagery` is on by default (it was added before the first release; ADR 0010).

## Alternatives considered

- Pan-STARRS cutouts: more detail but its terms were not bundled by the owner's decision.
- Decoding in the wasm: a codec would cost far more than the 8 KB the geometry costs; the browser decodes for free.
- One tile per cutout fetched online: needs a host, and the component never talks to the internet.

## Consequences

The wasm grows by about 8 KB gzip; the budget in CI is now 170,000 bytes. A pack without the images file simply draws none.
