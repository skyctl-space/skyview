# Concepts

## Frames and projection

Positions are right ascension and declination (ICRS-like, J2000, degrees at the API, radians inside the core). The view is a **stereographic** projection centred on `(ra, dec)`; `fov` is the field of view across the width of the element, in degrees (0.2 to 170). East is to the left, as on a sky chart. Dragging keeps the sky point under the finger (`View::drag_to`), pinch and wheel keep the point under the gesture (`View::zoom_at`). The horizon needs a site latitude and a local sidereal time given by the host: the component keeps no clock ([ADR 0007](../adr/0007-host-interface-and-themes.md)).

## Layers

`stars`, `constellations`, `labels`, `grid`, `horizon`, `fov` (the sensor rectangle), `crosshair` (the mount), `bodies` (Sun, Moon, planets, supplied by the host). Switched with the `layers` attribute. The limiting magnitude follows the zoom unless set.

## Themes

JSON, a built-in name, or CSS custom properties; the `night` theme is red only. See [themes](../themes.md) and [ADR 0007](../adr/0007-host-interface-and-themes.md).

## Data packs

The core never reads a file: the host supplies a pack through a data-source interface ([ADR 0008](../adr/0008-data-through-a-data-source-open-pack-format.md)). Today `SyntheticPack` (seeded, for tests) and the small `SVP1` format exist; the open, versioned real format is in preparation (`docs/pack-format.md` once merged).

## The host interface

State in (attributes and properties), events out (CustomEvents), time as an argument, no literal text inside. Details: [api](../api.md).

## What is drawn

The core produces a `DrawList` (stars, lines, labels, grid, FOV, crosshair, horizon, bodies, selection) that a backend draws. Backends know no astronomy ([ADR 0005](../adr/0005-renderer-own-webgl2-behind-a-pure-core.md)).
