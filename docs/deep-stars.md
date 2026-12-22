# Deep stars for narrow fields (the deep star pack)

Issue 68: below a field of about 1 degree the map drew almost no stars, because the base pack stops at magnitude 9. This page records the measured design and how to use it.

## What it is

An **optional second pack**, `skyview-pack-deep-X.Y.Z.tgz`, with its own `manifest.json`, three star layers (L2 9 to 10, L3 10 to 11, L4 11 to 12 magnitude, HEALPix orders 3, 4 and 5, the format of [pack-format.md](pack-format.md) section 4) and the ESA licence text. The code stays MIT in its own archive; the deep stars keep their ESA licence (CC BY-NC 3.0 IGO, non-commercial) in theirs, exactly like the base pack's star files. The base pack is unchanged, byte for byte.

Built by `skyview-packer build-deep --cache <cache> --out <folder> --allow-non-commercial` (module `crates/skyview-packer/src/deep.rs`), from the **same pinned sources** as the base pack (Hipparcos and Tycho-2 from the mirror release, checked against the sha256 in `tools/pack/sources.json`). Nothing new is downloaded. Two runs give the same bytes.

## How deep, how big, which sky (measured)

Counts from the real, pinned files (Tycho-2 stars without a Hipparcos number, V from BT and VT as in the base pack, plus the Hipparcos stars fainter than 9):

| Whole sky, V from 9 | stars | raw size (16 bytes a star) |
|---|---|---|
| 9 to 10 | 199k | 3.2 MB |
| 9 to 11 | 767k | 12.3 MB |
| 9 to 12 | 1.83M | 29.3 MB |

Tycho-2 is about 99% complete to V = 11 and thins out after 12 (88,795 stars from 12.5 to 13, 10,978 from 13 to 13.5, none after 15), so **12.0 is the useful depth** and it is what the automatic star limit asks for from 1 degree (`auto_mag_limit`: 9 at 5 degrees, 12 from 1 degree). The same layers serve a 1, 0.5 and 0.2 degree field: the renderer draws what the field's limit allows.

The whole sky would fit a 150 MB budget easily (29 MB) but two things rule it out: a star id must stay below 1,000,000 (above are the bodies, objects and lists: 350,000 are free next to the base pack's 47,000 Tycho-2 stars), and a browser would hold 1.8 million stars in memory. So the pack covers:

- the **ecliptic band**, 5 degrees either side (the Moon, the planets, and their moons), and
- a **disc of 2 degrees around each of the 247 framing targets** (Messier, Caldwell and the brightest planetary nebulae: the same list as the DSS2 detail).

| Sky | stars V 9 to 12 | raw size |
|---|---|---|
| ecliptic +-2 degrees and discs of 1 degree | 94k | 1.5 MB |
| **ecliptic +-5 degrees and discs of 2 degrees (built)** | **279k Tycho-2 + 5k Hipparcos** | **4.7 MB** |
| ecliptic +-10 degrees and discs of 3 degrees | 538k | 8.6 MB |

The build (2026-12-21): `stars-L2.svs` 556,416 bytes (34,198 stars), `stars-L3.svs` 1,459,984 (88,943), `stars-L4.svs` 2,724,560 (161,067), manifest and licence 6 KB: **284,208 stars, 4.74 MB, 3.96 MB as a `.tgz`**. Under the 150 MB budget by a factor of thirty.

A fix that belongs only to this pack: the base pack reads Hipparcos only to V = 9 and drops every Tycho-2 star that has a Hipparcos number, so a Hipparcos star between 9 and 12.4 is in no base layer. The deep build adds them (they keep their HIP numbers).

## How a host opts in

Attribute `pack-deep="<url of the unpacked deep folder>"` (or the data-source function, which then gets `dataSource(path, 'deep')`). The component reads it **once, the first time the field is under 3 degrees**, after the base pack: a host that never zooms in downloads nothing. The reader's `feed_manifest_add` merges the second manifest without dropping what is loaded; the events are `sky-deep` (with the pack info) and `sky-deep-error`. A host that does not set the attribute behaves as before. The credits of the deep pack (ESA, non-commercial) arrive in the event's `sources` like the base pack's.

## What a field of 0.8 degrees shows (stars in a circle of 0.4 degrees radius, from the real files)

| Field | before (V < 9) | after (V < 12) |
|---|---|---|
| M42, the Orion Nebula | 12 | 36 |
| M13 | 2 | 17 |
| M31 | 0 | 27 |
| the ecliptic at RA 180 | 0 | 6 |

So an empty field gains tens of stars. Tycho-2 is a sparse catalogue by the standards of a 0.2 degree field.

## Possible follow-up (needs an owner decision: Gaia is not pinned)

Real depth at 0.5 and 0.2 degrees (magnitude 15 to 17, thousands of stars a field) needs Gaia, which is not one of the pinned sources and is far larger (billions of stars; even only a few degrees around the framing targets would be hundreds of MB). It carries the same ESA licence (CC BY-NC 3.0 IGO, see [data-sources](data-sources.md), "Excluded"), so it could be a second deep archive on the same mechanism. Adding it is a decision about a new source, its mirror and its size, and is not part of this change.
