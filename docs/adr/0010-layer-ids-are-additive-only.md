# 0010. Layer ids are a contract: additive only

- Status: Accepted
- Date: 2026-12-16

## Context

Hosts (the demo, SkyCtl, other pages) switch layers by id and may store the choice. A renamed id silently resets a user's saved choice; a removed one breaks a host. Hosts and the component are released separately.

## Decision

1. Each layer has a stable snake_case **id**, a default, a group and a theme colour ([layers reference](../layers.md)).
2. Once released, an id is **never renamed or removed**; its default may change only in a release that says so. New layers are added, with `later: true` while they draw nothing.
3. **Unknown ids are ignored** on input (an older component with a newer host), and values that are not booleans too.
4. The state is typed (`SkyLayers`) and one boolean per layer, plus `mag_limit`, the one level (a number, or `null` for automatic).
5. The component never changes layers itself and stores nothing; there is no `layers-changed` event for that reason. A host that remembers the choice stores it itself.
6. Before the first release the ids of the early prototype (`constellations`, `boundaries`, `objects`, `bodies`, `grid`, `crosshair`, `labels`) were replaced; they are accepted as input aliases.

## Alternatives considered

- Free-form strings per host: no discovery, no tests.
- One bitmask: unreadable in a URL or a test.

## Consequences

`LAYER_DEFS` in `crates/skyview-core/src/layers.rs` is the single list; a test fails if a released id disappears; the reference and the typed state follow it.
