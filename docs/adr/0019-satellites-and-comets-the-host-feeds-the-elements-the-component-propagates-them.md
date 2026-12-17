# 0019. Satellites and comets: the host feeds the elements, the component propagates them (near-Earth SGP4, two-body comets)

- Status: Accepted
- Date: 2026-12-17

## Context

The layers `satellites` and `comets` were in the catalogue marked Later (ADR 0010: the ids stay). Both need data that goes stale in days and whose terms of redistribution are unclear, and both need a model of the motion. The component fetches nothing (ADR 0008) and keeps a clock only when the host sets one (ADR 0018).

## Decision

1. **The host feeds elements, the component never fetches.** `setSatellites(list)` takes OMM as JSON (the CelesTrak and Space-Track GP JSON; one format, chosen because it carries 6-digit catalogue numbers and an unambiguous epoch); `setComets(list)` takes heliocentric elements in one documented JSON form (MPC style, J2000). Both are bounded before they are parsed (2 MiB and 1 MiB, 2,000 objects), every number finite and in range, a bad input throws and the previous set stays, a report of what was skipped comes back. Nothing is bundled or fetched by the component, and the demo bundles none (a file chooser for the person's own files).
2. **Positions follow the component's time and place.** The component places the objects when a time is set (satellites also need a place); without them nothing is drawn. A layer that is off costs no computation.
3. **SGP4 near-Earth only, from the published specification.** Hoots and Roehrich (Spacetrack Report No. 3) in the form of Vallado, Crawford, Hujsak and Kelso (AIAA 2006-6753), WGS-72, checked against rows of the paper's published verification set to a metre. The deep-space model (period 225 minutes or more) is not included: such an element set is skipped and counted, not an error. The ISS, Tiangong and Hubble are near-Earth.
4. **Comets: a two-body position.** Kepler's equation for e below 1, Barker's equation for a parabola, **hyperbolic orbits refused with that reason** (skipped and counted), no perturbations, light time or parallax; a magnitude estimate `H + 5 log10(delta) + K log10(r)` and a tail marker that is only a direction away from the Sun. An element set more than 14 days from the time shown is marked stale on the object info.
5. **The hit-target rule grows by name.** Hit targets belong to the layers `stars`, `planets`, `deep_sky_objects`, `user_objects`, `satellites` and `comets`; a satellite or comet marker, like the host's own objects, answers before a star or object under it because the host asked to see it. The test (`tests/layers.rs`) and `docs/layers.md` say so.
6. **Additive only (ADR 0010):** new members `setSatellites`, `setComets`, `showAllSatellites`, new theme tokens `satellite` and `comet` (red only in the night theme), new host ids `sat:<NORAD>` and `comet:<designation>`; no existing id, name or shape changes.

## Alternatives considered

- TLE text as the input: no 6-digit catalogue numbers, a two-digit year; hosts can ask for JSON.
- A bundled snapshot in the demo: no redistribution grant was found for the sources, and a snapshot is stale within days (docs/data-sources.md).
- The full SGP4 with the deep-space model: about 600 more lines for orbits a chart of low satellites does not show; it can be added later behind the same API.
- Hyperbolic orbits through the hyperbolic Kepler equation: a few lines, but this first version refuses them; skipped with a count, so a host sees how many.

## Consequences

The wasm grows (the number is in the pull request). A host must refresh its elements and show their age; the component helps with `epoch`, `age_days` and `stale`. Real element sets were not available to the tests (they are synthetic or from the published verification set): the live behaviour with CelesTrak data is the host's first check.
