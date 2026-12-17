# Time, sidereal time and the Sun, Moon and planets

The element computes these when the host sets a time ([ADR 0018](adr/0018-time-and-bodies-the-host-sets-a-time-the-component-computes-the-sun-moon-and-planets.md)). The code is `crates/skyview-core/src/ephemeris.rs` and `lunar.rs` (pure Rust, no clock); the same numbers are available to a host as `SkyViewElement.bodiesAt(time, place)` and `siderealDeg(time, lon)`.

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
