# 0014. User objects, the observation list and pick-a-point

- Status: Accepted
- Date: 2026-12-16

## Context

A host (SkyCtl's web app) needs more than the bundled catalogue: the person's own targets by name and coordinates, an observation list worked through in order, and a way to pick a point on the sky for a Go to or a new object. The component must stay stateless: it stores nothing and never goes online, so the host holds the objects and the list and hands them in.

## Decision

1. **User objects** are handed in by the host: `setUserObjects([{id: "user:<uuid>", name, ra_deg, dec_deg, kind?, size_arcmin?, mag?, note?}])` (J2000, replaces the previous set, throws on a bad one; the object is named in the error). They are drawn as diamonds (layer `user_objects`), searchable by name (kind `user`), selectable, hit-tested before a star or a catalogue object under the same marker, and labelled.
2. **Host ids** are strings that stay the same across pack versions: `user:<id>`, `dso:<primary name>`, `star:<number>`, `body:<name>`. Numeric draw-list ids stay internal; user objects use `USER_ID_BASE` (4,000,000) and up, above every bundled id (tested). `sky-tap` and `sky-longpress` carry `host_id`.
3. **The list** is `setList({ids, path?, next?})`: layer `observation_list` draws a numbered ring per known id in the list's own order (an id that is not known now leaves a gap and is not renumbered), an optional great-circle path between them, and the next target in a bigger ring. The numbers are always shown (they are the point of the list).
4. **Pick-a-point**: `setPickMode(true)` turns a tap on the sky into the event `sky-pick` (`ra_deg`, `dec_deg` J2000, `ra_date_deg`, `dec_date_deg` of the date, `x`, `y`) and shows a preview crosshair; nothing is selected. Of-date coordinates use IAU 1976 precession (`precess`, also `setEpochJd` for a fixed epoch; the default is the page clock).
5. Two layers, appended at the end of the catalogue (ADR 0010): `user_objects` and `observation_list`, both on by default. Colours are theme entries (`user_object`, `list_marker`, `list_next`, `list_path`, `pick`); the night theme is red only (tested).
6. The component stores nothing. A host that wants the objects kept keeps them (the demo uses its own localStorage key and says so).

## Alternatives considered

- Letting the component store the objects: refused, it stores nothing and a host has its own storage and sync.
- Using numeric ids across the API: they change with the pack, so a saved list would break; host ids are strings.
- Fixed colours for the marks: refused, they are theme entries so the night theme can stay red only.

## Consequences

- About 6 KB more wasm gzip (see [ADR 0005](0005-renderer-own-webgl2-behind-a-pure-core.md)).
- The draw list gains `user` and `marks`; the draw-list JSON is unchanged when there are none, so older goldens hold.
- Not done: dragging a user object to move it (the host edits coordinates with the form or pick mode).
