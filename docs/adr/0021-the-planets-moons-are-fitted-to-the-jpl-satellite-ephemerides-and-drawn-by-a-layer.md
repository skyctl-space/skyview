# 0021. The planets' moons: theories fitted to the JPL satellite ephemerides, drawn by the layer `planet_moons`

- Status: Accepted
- Date: 2026-12-18

## Context

The owner asked for the sky map to show the major moons of the planets (Jupiter, Saturn, Mars and, if cheap, Uranus and Neptune) at their true places when one zooms in on the planet. The component already computes the Sun, the Moon and the planets from published series (ADR 0018) and draws pictures of them. A moon theory needs coefficients, and the usual published ones are in books (Meeus, *Astronomical Algorithms*, chapters 44 and 46 give low-accuracy theories for Jupiter's and Saturn's moons) or in GPL code (the L1.2 and TASS theories as implemented by planetarium programs). The plan says: do not copy GPL code and do not copy large coefficient tables that cannot be licensed.

## Decision

1. **The coefficients are our own, fitted to NASA/JPL's satellite ephemerides** (JUP365, SAT441, MAR099, URA111, NEP097, as served by Horizons). `tools/moons/fetch.py` downloads geometric positions of each moon relative to its planet, 2000 to 2050; `tools/moons/fit.py` fits, by least squares, a Kepler ellipse round the pole of the moon's own mean orbit plane with a mean longitude that has a quadratic and a cubic term, a constant rate of the apsis and of the node, then adds the few periodic terms (radial, along the orbit, normal, in kilometres) that are larger than 0.2 arcsecond at the planet's closest approach, chosen by matching pursuit among combinations of the system's mean longitudes and kept only when they also improve an independent set of times. The result is `crates/skyview-core/src/moons_data.rs` (generated, never edited). No code or table from a book or a program is used; the fitting code is ours; the data are NASA/JPL's, credited.
2. **The theory is stated for 2000 to 2050.** Inside those years every moon is within the numbers of [ephemeris](../ephemeris.md#planets-moons) of Horizons (most under half an arcsecond; Mimas about 2 arcseconds, Iapetus 1); outside them the error grows (tested at 1995 and 2058: Mimas about 13 arcseconds, the rest under 2). Standish's planet table has the same window.
3. **A layer `planet_moons`**, off by default, with the parent `planets` (ADR 0010: the id is new, nothing is renamed). It needs a time and the planet in the body list. Positions are the offsets (gnomonic east and north) of each moon from the planet **as drawn**, so a host's own body list moves the moons with its planet. A moon behind the globe is not drawn, one in front is; one in the planet's shadow (a cylinder of the equatorial radius) is drawn as a ring. A moon inside the stand-in disc (a planet is drawn at least 7 px wide) is not drawn, so the layer is silent at a wide field and the moons appear as one zooms in.
4. **Names are the host's.** The component has the English proper names (like the planets' names in ADR 0018) and `moonNames` lets a host replace them by key; there is no other text.
5. **Taps and ids.** A moon is a hit target of the layer `planet_moons` (nearest of the planet and the moon wins), selected like any object, answers `sky-tap` with `host_id` `moon:<key>`, searchable by name while placed, numeric ids 5,200,000 and up.
6. **Not done:** the shadow of a moon on the planet's globe, Saturn's rings in front of or behind a moon, mutual events of the moons, the planet's own displacement during the light time of the moon, orbit lines, the irregular moons.

## Alternatives considered

- Meeus chapter 44 and 46 (low accuracy, a few thousandths of the planet's radius for Jupiter): the book's terms could not be bundled with certainty and cover only two planets.
- L1.2, TASS 1.7 or the JPL ephemerides themselves (SPK files): megabytes, or GPL, for no gain on a chart.
- The JPL mean-element table (ssd.jpl.nasa.gov/sats/elem): too coarse (the period is given to four digits, which is a minute of error per week for Phobos) and the page itself says it is not for ephemeris computation.
- Free-frequency sinusoids only: smaller but not physical; the combinations of the system's own mean motions generalise better outside the window.

## Consequences

The wasm grows by about 10 KB gzipped (the number is in the pull request). The theories must be refitted for dates beyond 2050 (rerun the two tools with a new window; the tests then move with it). The fit has not been checked against a real eyepiece view; the numbers are against Horizons only.
