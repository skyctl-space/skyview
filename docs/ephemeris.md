# Time, sidereal time and the Sun, Moon and planets

The element computes these when the host sets a time ([ADR 0018](adr/0018-time-and-bodies-the-host-sets-a-time-the-component-computes-the-sun-moon-and-planets.md)). The code is `crates/skyview-core/src/ephemeris.rs` and `lunar.rs` (pure Rust, no clock); the same numbers are available to a host as `SkyViewElement.bodiesAt(time, place)` and `siderealDeg(time, lon)`.

The same bodies are what **search** finds (`Sun`/`Sol`, `Moon`/`Luna`, `Mercury` to `Neptune`): a hit carries the J2000 place at the component's time, so a search a day later answers with the new place; a host's own `bodies` replace them for search as for drawing ([ADR 0020](adr/0020-the-ground-is-always-level-and-bodies-are-searchable.md)). The view is always level, so time passing rotates these bodies and the stars over the fixed horizon.

## Sources (clean-room: published formulas and tables only)

| What | Source |
|---|---|
| Julian date, sidereal time | Meeus, *Astronomical Algorithms*, 2nd ed., chapter 12 (formula 12.4) |
| Nutation (apparent sidereal time, the Moon's apparent place), mean obliquity | Meeus chapter 22: the four largest terms (about 0.5 arcsecond), formula 22.2 |
| Delta T (dynamical time minus UT) | Espenak and Meeus polynomial for 1986 to 2005 (NASA Eclipse Web Site); straight lines through the IERS/USNO values 2005 to 2025 (64.7, 66.1, 67.6, 69.4, 69.2 s) and +0.3 s a year after; Morrison and Stephenson parabola before 1986 |
| Sun, Mercury to Neptune | E. M. Standish, "Keplerian Elements for Approximate Positions of the Major Planets" (JPL Solar System Dynamics, table 1, valid 1800 to 2050): the Sun is minus the Earth-Moon barycentre's heliocentric position; light time is allowed for the planets |
| Moon | Meeus chapter 47: tables 47.A and 47.B (60 terms each), the additive terms and the eccentricity factor; the book's longitude is of the mean equinox of the date, the general precession in longitude is taken off to give J2000 |
| Moon's phase and bright limb, planets' phase | Meeus chapter 48 (formulas 48.2 to 48.5) |
| The Moon's parallax for an observer | Meeus chapter 40 (the Earth's flattening 1/298.26, height zero) |

No code, table or data comes from Stellarium or from any GPL or AGPL program. The two tables are published data of the lunar theory (ELP-2000/82 as truncated in the book).

## What the numbers are

Right ascension and declination are the **J2000 astrometric** place (the frame of the pack's stars), geocentric; with a place set, the Moon alone is topocentric (its parallax is up to a degree; the planets' is at most 30 arcseconds and is not applied). `size_deg` is the apparent diameter, `phase` the illuminated fraction (0 to 1), `limb_deg` the position angle of the bright limb from north through east (waxing: 180 to 360, the lit side faces west). Not applied: aberration (up to 20 arcseconds), nutation of the planets' places (up to 17 arcseconds), refraction, and the Earth's rotation irregularities beyond Delta T.

## Accuracy (stated; each line is a test)

| Quantity | Stated accuracy | Tested against | Tolerance in the test |
|---|---|---|---|
| Mean sidereal time | below 0.1 arcsecond | Meeus example 12.a and 12.b (1987 April 10) | 0.00002 degree |
| Apparent sidereal time | 0.5 arcsecond | Meeus example 12.a (13h 10m 46.1351s) | 0.0003 degree |
| Nutation | 0.5 arcsecond | Meeus example 22.a (-3.788", +9.443") | 0.5" |
| Moon, ecliptic | 10 arcseconds in longitude (the book's claim) | Meeus example 47.a (1992 April 12 0h TD) | longitude and latitude 0.00002 degree, distance 0.2 km, apparent place 0.001 degree |
| Moon's phase and bright limb | 0.01 and 1 degree | Meeus example 48.a (0.6786, 285.0 degrees) | 0.01 and 1 degree |
| Moon phases | minutes | new Moon 2000-01-06 18:14 UTC and full Moon 2000-01-21 04:40 UTC | lit fraction under 0.003 and over 0.997 |
| Moon's parallax | 0.01 degree | the horizontal parallax 0.95 degree times the cosine of the altitude | 0.08 degree |
| Sun | 0.01 degree (36 arcseconds) | Meeus example 25.a (1992 October 13); the equinoxes and solstices of 2026 (USNO, to the minute) | 0.02 degree (29 minutes of the Sun's motion at the seasons) |
| Mercury to Saturn | a few arcminutes | Meeus example 33.a (Venus, 1992 December 20); NASA transits of Venus (2012) and Mercury (2016, 2019) on the Sun's disc; the greatest elongations (47.8 and 27.8 degrees); the Venus-Jupiter conjunction of 2023-03-01 | 0.1 and 0.12 degree; elongation inside a band |
| Uranus, Neptune | up to about 10 arcminutes | oppositions 2025 (Neptune 09-23, Uranus 11-21); their places in late 2026 (Uranus in Taurus, Neptune at the Pisces and Aries border) | 1.5 degrees in longitude at opposition |
| Mars, Jupiter, Saturn | a few arcminutes | oppositions: Mars 2025-01-16, Saturn 2025-09-21, Jupiter 2026-01-10 | 1.5 degrees (one day of the opposition date is up to 0.5 degree) |

The tolerances are loose on purpose where the reference is only a date to the day: they prove "right place, right side of the Sun", not arcseconds. A star chart pixel is about 3 arcminutes at a 30 degree field on a phone, so the series are well inside what can be seen. Outside 1800 to 2050 the planets slowly get worse (stated by the table's author); the Moon and the Sun stay good for centuries. For the arcsecond results an observatory needs, use SkyCtl's server (`crates/sky` with VSOP87 and the long ELP2000 series): the two agree to the tolerances above.

## Planets' moons

The layer `planet_moons` ([layers](layers.md#planets-moons), [ADR 0021](adr/0021-the-planets-moons-are-fitted-to-the-jpl-satellite-ephemerides-and-drawn-by-a-layer.md)); the code is `crates/skyview-core/src/moons.rs` and the generated `moons_data.rs` (pure Rust, no clock).

### Sources (our own fit to NASA/JPL data; no book table and no program is copied)

| What | Source |
|---|---|
| The moons' positions | the satellite ephemerides of NASA/JPL's Solar System Dynamics group as served by the Horizons system (ssd.jpl.nasa.gov): MAR099 (Phobos, Deimos: M. Brozovic, R. A. Jacobson, R. S. Park 2025), JUP365 (the Galilean moons: R. A. Jacobson 2021), SAT441 (the main Saturnian satellites: R. A. Jacobson 2022, AJ 164:199), URA111 (the Uranian satellites) and NEP097 (Triton), fetched on 2026-12-18. Credit: NASA/JPL. The page of the mean elements is not used: its period is given to four digits and the page says it is not for ephemeris computation. |
| The theory | per moon a Kepler ellipse round the pole of the moon's own mean orbit plane: mean longitude `L0 + n t + c2 t^2 + c3 t^3`, eccentricity and inclination constant, the apsis and the node turning at constant rates, plus a few periodic terms in kilometres (radial, along the orbit, normal), chosen from combinations of the system's mean longitudes, the moon's own apsis and node and the planet's longitude round the Sun (Standish table 1). Fitted by least squares to geometric positions relative to the planet, 2000 to 2050, in stages from 30 periods to 50 years; a term is kept when it is larger than 0.2 arcsecond at the planet's closest approach and also improves an independent set of times. `tools/moons/fetch.py` and `fit.py` redo it; the output is `moons_data.rs`. |
| The geometry | the planet's geocentric place with light time (the planet's own computation, ephemeris.rs), the moon taken at the planet's light time, the offset as the gnomonic coordinates at the planet's direction, the depth along the line of sight, the shadow as a cylinder of the planet's equatorial radius away from the Sun |
| The magnitudes (the dot's size class only) | typical mean opposition V magnitudes, rounded to 0.1, from general reference tables (not checked one by one against a primary source: they only choose one of three dot sizes) |

### Accuracy (stated; each line is a test)

The error is the angle between our offset of the moon from its planet and the one from Horizons (the OBSERVER table, geocentric, astrometric), at seven fixed UTC times between 2000-03-05 and 2049-08-10 (`tests/data/moons-horizons.json`; the times are in the file). The planet's own place is not part of it (that is the table above, a few arcminutes). The test limits are slightly above the numbers.

| Planet | Moons: worst error in 2000 to 2050, arcseconds | Outside the years (1995 and 2058), worst |
|---|---|---|
| Mars | Phobos 0.02, Deimos 0.05 | 0.01, 0.07 |
| Jupiter | Io 0.14, Europa 0.26, Ganymede 0.47, Callisto 0.70 | 0.1 to 0.9 |
| Saturn | Dione 0.14, Rhea 0.19, Tethys 0.20, Enceladus 0.25, Titan 0.47, Iapetus 1.0, **Mimas 2.1** | Tethys 1.6, Iapetus 1.9, **Mimas 12.6** (the 70 year libration of the Mimas-Tethys resonance is only partly in the terms), the others 0.1 to 0.4 |
| Uranus | Ariel 0.03, Umbriel 0.03, Miranda 0.08, Titania 0.10, Oberon 0.13 | 0.01 to 0.35 |
| Neptune | Triton 0.003 | 0.01 |

On the fit's own independent set of 3,001 times between 2000 and 2050 the rms error is under 0.3 arcsecond at the planet's closest approach for every moon but Mimas (0.7) and Iapetus (0.35), and the largest single error is 3 arcseconds (Mimas), 1.9 (Iapetus), under 0.6 for the rest. A pixel of the view is 0.5 arcsecond at the narrowest field (0.2 degrees across 1,280 px) and 3 to 30 arcseconds at a wide one, so what the fit leaves is under a pixel for every moon but Mimas. For years outside 2000 to 2050 refit (the two tools take a window). The moons are not checked against an eyepiece or a photograph.

| Other check | Tested against | Limit |
|---|---|---|
| Which side of the planet a moon is on | the difference of the moon's and the planet's distances in Horizons, for every row where it is more than 30,000 km | the sign, and the size within 6,000 km plus 2 percent |
| The shadow | Io spends 3 to 12 percent of a month in the planet's shadow (published: about 2 hours of a 42 hour orbit) | share |
| The planet in the drawn list | the offset of Io from the Jupiter of the body list equals its stated offset | 0.01 arcsecond |

## Satellites and comets

The host feeds the elements ([api](api.md#satellites-and-comets-the-host-feeds-the-elements)); the code is `crates/skyview-core/src/sgp4.rs`, `satellites.rs`, `comets.rs` and `moving.rs` (pure Rust, no clock).

### Sources (clean-room: published equations only)

| What | Source |
|---|---|
| SGP4 propagation (near-Earth) | F. R. Hoots and R. L. Roehrich, *Spacetrack Report No. 3* (1980), in the form of D. A. Vallado, P. Crawford, R. Hujsak and T. S. Kelso, "Revisiting Spacetrack Report #3", AIAA 2006-6753 (the equations, the WGS-72 constants and the verification set). **No code from any other program was read or copied**, and none of it is GPL or AGPL. |
| Verification data | the same paper's published set (`SGP4-VER.TLE` and the Matlab output `tmatverDec2015.out` in the archive at celestrak.org/publications/AIAA/2006-6753/): rows of cases 5, 6251, 22312, 28057, 28350 and 88888 (the report's own test case) are in `crates/skyview-core/tests/data/sgp4-verification.txt`. Only numbers are used, not the archive's source. |
| TEME to the observer | sidereal time of Meeus chapter 12 (`gmst_deg`), the observer on the WGS-72 ellipsoid at height zero (Vallado, *Fundamentals of Astrodynamics and Applications*, the topocentric horizon frame), precession to J2000 of the library (IAU 1976) |
| The Earth's shadow | a cylinder of the Earth's radius behind the Earth as seen from the Sun (the Sun's place from the Standish elements above) |
| Comets | the two-body problem: Kepler's equation for an ellipse (Newton's method held inside a bracket, so it cannot leave the root for any e below 1), Barker's equation for a parabola (Meeus chapter 34), the orbit turned by the argument of perihelion, the inclination and the node (the standard rotation, as in Meeus chapter 33), ecliptic to equatorial J2000, the Earth's place from the Sun's vector |
| Comet magnitude | `m = H + 5 log10(delta) + K log10(r)`, the usual total-magnitude formula of the MPC and JPL |

### What the numbers are

- **Satellites.** SGP4 gives TEME positions in kilometres from the mean elements of a TLE or OMM; the component turns them into the direction from the observer (right ascension and declination of J2000, altitude and azimuth, range). The time is the component's time taken as UT (UTC to within a second, the element epoch likewise); polar motion, the equation of the equinoxes in the frame and refraction are ignored (not measured here against an independent observer: the test below checks the chain of frames to a degree, the propagation itself to a metre). **Only near-Earth orbits (period under 225 minutes)** are computed: the deep-space model (SDP4) is not included, so the ISS, Tiangong, Hubble and the other low satellites are; geostationary, GPS and Molniya satellites are skipped and counted. An element set is good for days at best (the drag term grows with time): that is why `info` marks it **stale** beyond 14 days from the time shown, and why a host should refresh its elements every day or two ([integration](integration.md#feeding-satellites-and-comets)). A **visible pass** is above the horizon and sunlit (cylindrical shadow) with the Sun more than 6 degrees below the horizon at the place; brightness is not estimated.
- **Comets.** A two-body position from the elements, J2000, geocentric (the Sun's vector is the Earth's place), **without** planetary perturbations, light time or the observer's parallax: an old element set drifts (the MPC refits comets often), which is what the 14 day stale mark is for. The magnitude is an estimate: real comets differ from `H + 5 log10(delta) + K log10(r)` by a magnitude or more. `K` is the coefficient of `log10(r)` (the MPC and JPL call it K, about 10 for a typical comet, i.e. 2.5 times an index n of 4); a host that holds the MPC's slope parameter converts it. The tail marker is only a direction: the great circle from the Sun's place through the comet's, continued away from the Sun. **Hyperbolic orbits (e above 1.00000001) are not computed** (skipped and counted by `setComets`), a parabola is computed exactly, an ellipse to 1e-14 radians of eccentric anomaly.

### Accuracy (stated; each line is a test)

| Quantity | Stated accuracy | Tested against | Tolerance in the test |
|---|---|---|---|
| SGP4 position and velocity, near-Earth | the model's own (a kilometre or so a day for a good element set); the code reproduces the published results | the verification set (22 rows of 6 cases, including the low-perigee and the very eccentric ones) | 1 metre and 1 cm/s |
| A deep-space or invalid orbit | refused, with its reason | the set's 24 hour case, NaN, a negative mean motion, an eccentricity of 1.2 | exact |
| Topocentric frames | not stated beyond the check | an orbit seen from the point on the ground below it stands at the zenith (above 89 degrees) at the height SGP4 gives, and 90 degrees of longitude away it is below the horizon | 1 degree and 15 km |
| Shadow and visible pass | a cylinder | a day of an ISS-like orbit: 20 to 45 percent in shadow, a visible pass is always above the horizon and lit | bounds |
| Kepler's equation | 1e-12 | residual for e from 0 to 0.99999999 and every anomaly | 1e-12 |
| Two-body motion | the equations | perihelion at q, aphelion at a(1+e) half a period later, the vis-viva (energy) relation by finite difference for e = 0 to 1, a parabola joining a near-parabolic ellipse | 1e-12, 2e-6 relative, 1e-4 relative |
| Magnitude and tail | the formulas | `H` at delta = r = 1, `+5` at delta = 10, `+K` at r = 10 and the state carrying the same number; the tail marker is one degree beyond the comet on the great circle from the Sun | 1e-12 and 1e-6 degree |

The deep-space part of SGP4 and the hyperbolic comets are the two things this model leaves out; SkyCtl's server (`crates/sky`) is the place for anything beyond a chart.
