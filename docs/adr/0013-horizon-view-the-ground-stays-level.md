# 0013. Horizon view: the ground stays level

- Status: Accepted (items 1 and 7 superseded by [0020](0020-the-ground-is-always-level-and-bodies-are-searchable.md): the horizon view is the only one)
- Date: 2026-12-16

## Context

The view was a chart: a stereographic projection centred on a point of the sky with north up. With the landscape on, a drag made the ground turn and tilt depending on where you took hold of it, because the chart's "up" is the celestial pole, not the zenith. People who look at the sky from a place (a planetarium app, and the Go to sheet of a mount's web app: a person looking at the sky from the box's site) expect the horizon to stay level while they look around.

## Decision

1. The view has a **frame**: `Equatorial` (the chart, north up; the default and exactly what it was) or `Horizon { lat, lst }` (the zenith is up). The host chooses it with `element.viewMode = 'horizon' | 'sky'` (`set_view_mode` in the wasm class); the same place stays in view when it changes.
2. In the horizon frame the same projection is used on altitude and minus the azimuth, so east is still to the left and the maths, the clipping, the hit test and the drawing are the ones that were tested for the chart. The horizon never rolls: the direction to the zenith is straight up at the centre of the picture (`roll_deg` is 0 within 1e-9, a property test).
3. **A drag** keeps the sky point under the finger under it (the grab invariant; the existing `drag_to`). Moving sideways therefore turns the azimuth and moving up or down changes the altitude. The altitude of the centre is held between **-10 degrees** (a little ground is always in reach) and **89.99 degrees** (so that the azimuth is defined). A drag never goes over the zenith (the view stops short of it instead of turning upside down); at the zenith the azimuth keeps turning around the vertical.
4. Wheel and pinch zoom, tap, long press and the double-tap centring are unchanged: they work through `project` and `unproject`.
5. **Everything else is placed through the same projection**, so the field rectangle (on the sky), the selection ring, the mount crosshair, the labels, the object ellipses (their angle on the sky is turned by the screen angle of north at the object) and the night tint work in both frames. The goldens of the chart are untouched; the horizon view has its own (day and night).
6. Time passing (`setSite` with a new sidereal time) keeps the azimuth and altitude of a horizon view: the stars drift under it, the ground does not.
7. The demo: with the landscape layer on the view is a horizon view by default; a switch "Sky-fixed (north up)" returns to the chart. The demo remembers that choice (its own storage key); the component stores nothing.
8. The state: `getView()` has `mode`, `az_deg`, `alt_deg` and `roll_deg` next to `ra_deg`, `dec_deg` and `fov_deg`, and the `sky-view` event too.

## Alternatives considered

- Rolling the chart so that the horizon is level at the centre only: the ground would then still turn as you drag away from the centre line, and the drag would not keep the point under the finger.
- Free altitude to 90 or beyond: a drag over the zenith turns the view upside down, or needs a roll, which is the thing to avoid.
- Making the horizon view the default for every use: a chart user (finder, search, framing) expects north up; the default stays the chart and the host (and the demo, with the landscape on) opts in.

## Consequences

About 1.5 KB more wasm (gzip). `drag_to` tries up to 40 corrections instead of 8 (it stops when the point is within 1e-4 pixel), because at a wide field the first corrections are slow; a chart drag that had already converged is unchanged. The horizon view is the one the Go to sheet of the host uses.
