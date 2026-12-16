# 0003. MIT licence, public repository, clean-room rule

- Status: Accepted
- Date: 2026-12-16

## Context

Stellarium Web Engine was reviewed as a design reference. It is AGPL-licensed, and its data files have their own, partly unclear, provenance. Mixing any of it into an MIT repository would taint the licence.

## Decision

1. The repository is public and everything in it is MIT, except bundled third-party material listed with its own licence in `THIRD_PARTY_LICENSES.md` (today one font and the Rust dependencies).
2. **Clean-room rule:** nothing from Stellarium or Stellarium Web Engine (code, data files, constellation figures, name tables, shaders) enters this repository. A contributor who has copied or ported from it must not contribute to the same part. Design ideas that are general knowledge (a stereographic projection, HEALPix tiles) are fine; the code and the data are written or sourced independently.
3. Catalogue data keeps the licence of its source. The sources and their terms are recorded where the data is used (see `docs/pack-format.md` when it exists, and `THIRD_PARTY_LICENSES.md`). Data whose terms are unclear or incompatible is not included.

## Alternatives considered

- AGPL to reuse Stellarium Web Engine: would bind SkyCtl and every user of the component.
- Closed source: the owner wants an open, testable component.

## Consequences

More work for the renderer and the data. Reviewers check new data files and dependencies for licence and origin. This is a licence reading by the maintainers, not legal advice.
