# 0009. Sky data keeps its own licences; the star files are ESA CC BY-NC; MIT code does not relicense data

- Status: Accepted
- Date: 2026-12-16

## Context

The code of skyview is MIT. The sky data it draws is not ours: the stars come from ESA's Hipparcos and Tycho-2 catalogues, which ESA distributes under CC BY-NC 3.0 IGO (credit "ESA"); the deep-sky objects are OpenNGC (CC BY-SA 4.0); the names are the IAU's (CC BY); the constellation figures are d3-celestial (BSD-3-Clause). A permissively licensed star catalogue of the same quality does not exist: the alternatives were a synthetic field (not a sky), HYG or d3 star files (derived from the same ESA data, with extra terms) and older catalogues with unclear terms. The sources and what was read are in [data-sources](../data-sources.md). The project is non-commercial (the owner's decision, 2026-12-16).

## Decision

1. The data packs use the ESA star data under its own terms: CC BY-NC 3.0 IGO, credit "ESA". Gaia (ESA/Gaia/DPAC, the same licence) may follow as optional deeper layers.
2. The MIT licence covers the code only. Every data file carries its own licence in the pack manifest (`spdx` per file, `non_commercial` per source), in its own file with its own licence text (stars: `LICENSE-DATA-stars-ESA.txt`; OpenNGC: CC BY-SA 4.0 text), never merged across licences.
3. The build fails closed: a source needs an explicit SPDX id on the allow-list, a licence URL and its credit line; a non-commercial source needs its flag, its own file and `--allow-non-commercial`; CI checks the sources, the manifest and that the Credits panel names every source.
4. The licences are said plainly in the README, the manifest notice, the demo (a footer line and a Credits panel), `THIRD_PARTY_LICENSES.md` and the release notes. None of this is legal advice.
5. The star source is pluggable (a catalogue file and a `sources.json` entry) because that is good design, not for any other scenario.

## Alternatives considered

- Synthetic stars only: honest, but the demo is then not a sky and the tests prove less.
- Mixing sources into one star file to hide the origin: no single source's terms disappear that way, and it would break the per-file licence.

## Consequences

The release and the demo carry non-commercial star data, and say so. The code stays MIT and usable on its own with any pack. A pack built from other sources needs a new `sources.json` entry with an explicit licence.
