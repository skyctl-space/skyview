# 0020. The ground is always level; the Sun, Moon and planets are searchable

- Status: Accepted
- Date: 2026-12-17

## Context

The owner's review of the live demo found two defects. (1) Since the component computes the Sun, Moon and planets (ADR 0018), they are drawn and can be tapped, but a search for "Moon" or "Jupiter" found nothing. (2) The default view was the chart (north up, ADR 0013): dragging did not keep the horizon level, and when the time was moved the horizon and alt-az grid moved while the stars stayed put, so it looked as if the ground moved instead of the sky. A mode switch (`viewMode`, the demo's "Sky-fixed" box) was meant to offer both, but nobody asked for the chart once the sky is something you stand under.

## Decision

1. **The ground is always level.** The view is a horizon view (zenith up, horizon horizontal, ADR 0013 items 2 to 6) from the moment the element exists, with or without the landscape. There is no other mode. A place that was never set uses the scene's own default site, so the picture is still level.
2. **Time moves the sky, not the ground.** A new sidereal time (`setTime`, `stepTime`, live mode, `setPlace`, `setSite`) keeps the azimuth and altitude of the centre; the stars, bodies and objects rotate over the fixed horizon and alt-az grid.
3. **The camera may look down.** The altitude limit goes from -10 degrees to -89.99 degrees (the nadir has no azimuth, like the zenith). A drag stops short of the nadir as it does short of the zenith; the zenith never rolls, below the horizon either. Selecting or centring an object under the horizon centres it.
4. **`viewMode` is deprecated and ignored** (ADR 0010, additive only: nothing is removed). Reading it gives `'horizon'`; assigning `'horizon'` or `'sky'` is accepted and changes nothing; any other value throws as before. The wasm `set_view_mode` behaves the same. The pure core keeps its `Frame::Equatorial` (a chart is still the right frame for a library user of `skyview-core` and for the CPU goldens), only the element and the wasm class start in the horizon frame. This changes what an existing host sees by default (it used to get the chart): a deliberate pre-1.0 change, recorded in `docs/api.md`.
5. **The demo** drops the "View" group and its "Sky-fixed" switch and the key it stored.
6. **Search finds the bodies.** `search()` also matches the Sun, the Moon and the planets Mercury to Neptune by name (and `Sol`, `Luna`), whichever list is in force: the component's computed bodies, or the host's `bodies` when it assigned some (the host wins, as for drawing). A hit has `kind: 'body'` and the id `1,000,000 + body id`; `info(id)` answers for it (`kind: 'body'`, `body_kind`, `host_id: 'body:<name>'`, `major_arcmin` from the apparent size, `phase`, J2000 position), so the info card, the observation list (`body:<name>`) and pick-a-point work as for any object. The position is the one at the component's time; without a time and without host bodies there is nothing to find.

## Alternatives considered

- Keep the switch and change only its default: the owner decided there is no case for a chart-oriented screen, and two modes mean two sets of behaviours to test for every feature.
- Rolling the chart to keep the horizon level at the centre only: the ground still turns away from the centre (ADR 0013).
- Remove `viewMode`: breaks hosts that set it, against ADR 0010.

## Consequences

The CPU goldens draw through the pure core, whose default frame is unchanged, so none changed. The wasm grows by a few hundred bytes. A host that wanted the chart no longer can through the element; it can still use the core. The ADR supersedes ADR 0013 items 1 and 7 (the two frames, the demo's switch).
