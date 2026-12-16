# 0008. Data comes only through a data-source interface; the pack format is open

- Status: Proposed (until the pack format document and its reader are merged)
- Date: 2026-12-16

## Context

SkyCtl runs offline in a field, on a Raspberry Pi. The component must work from a static folder, with no server of ours, and must not depend on the internet. Catalogue data has licences that must stay visible and separable.

## Decision

1. The core never fetches anything and never talks to the internet. The host supplies bytes through a data-source interface (the host fetches, the reader parses). `NotAvailable` is a normal answer: the core draws what it has and says so in its exported state.
2. The demo's source is static files next to the page. SkyCtl's source is its own server routes. The component does not care.
3. The pack format is **open, documented and versioned** in this repository (`docs/pack-format.md`): a JSON manifest (version, sha256 of every file, licence and attribution per source, generated-on date) plus compact little-endian binary files (stars in magnitude layers and HEALPix tiles, objects, names, constellation lines). Share-alike data (OpenNGC, CC BY-SA 4.0) goes in a separate file with its own licence.
4. A reader of bad input returns an error: it never panics and never produces a coordinate out of range.

## Alternatives considered

- The component fetches by URL itself: hides the offline policy inside the component.
- Reusing a catalogue's native format: larger, mixed licences, no sha256 manifest.

## Consequences

Status changes to Accepted when the format document, the reader and its property tests are merged. A pack and a reader in another language (SkyCtl's server) are possible from the document alone.
