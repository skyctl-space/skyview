# 0018. Time and the bodies: the host sets a time, the component computes the Sun, Moon and planets from published series

- Status: Accepted
- Date: 2026-12-16

## Context

The element held no clock: "time is always an argument", and the host gave the sidereal time (`setSite(lat, lst)`) and the Sun, Moon and planets (`bodies`). Every host (the demo, SkyCtl) then had to carry the same time maths, and a time slider or a "what does the sky look like at midnight" feature needed a second implementation next to the map. SkyCtl already computes the same bodies on its server (`crates/sky`), so the two must agree.

## Decision

1. **The element keeps a time only when the host sets one.** New, additive API (the ids and names of ADR 0010 are untouched): `setTime(date)`, `time`, `stepTime(seconds)`, `now()` (live: renewed every second), `clearTime()`, the attributes `time` (ISO string), `live` and `place="lat,lon"`, the property `place` and method `setPlace`, and the event `sky-time` (`{time_ms, iso, jd, live, lst_deg}`). Without a time nothing is computed: an old host sees no change.
2. **The sidereal time follows the time.** With a place and a time the element sets the site's sidereal time itself (apparent, Meeus 12 and 22); the horizon, the altitude grid and the landscape follow. `setSite(lat, lst)` still works and replaces the place. The epoch of the of-date coordinates (`setEpochJd`) follows the time.
3. **The element computes the Sun, the Moon and Mercury to Neptune** when the host gives none: the Sun and planets from the JPL approximate Keplerian elements (Standish), the Moon from Meeus chapter 47, the phase and the bright limb from Meeus chapter 48, the Moon's parallax from Meeus chapter 40 when a place is set. The host's own list wins: assigning `bodies` (even an empty list) switches the computation off for that element, assigning `null` gives it back. Static helpers `SkyViewElement.bodiesAt(time, place)` and `siderealDeg(time, lon)` give the same numbers to a host that draws its own.
4. **Clean-room and MIT-compatible only:** published formulas and published tables (a book and a public JPL table), written here; nothing from Stellarium or any GPL or AGPL project. The sources and the accuracy are stated in [ephemeris.md](../ephemeris.md); every claim is tested against a published value (almanac, book example, transit and opposition dates) with a stated tolerance.
5. **New body ids:** the Sun is 1, the Moon 2, Mercury to Neptune 3 to 9 (host ids `body:Sun`, `body:Moon`, `body:Mars`, ...). A host's own bodies keep their own ids.

## Alternatives considered

- Keep the time out of the component: every host repeats the maths and the horizon cannot move by itself. Rejected.
- VSOP87 and the full ELP-2000: arcsecond accuracy for tens of kilobytes of tables; a star chart shows a pixel as about three arcminutes. The wasm budget (300,000 gzip) and the clean-room data rule argue against; a later pack-based series stays possible behind the same API.
- A clock inside the component by default: a page that never asked for one would start redrawing. Live mode is opt-in.

## Consequences

The wasm grows by the Moon's two tables (about 4 KB) and the planet elements; the number is in the pull request. SkyCtl's server and the map agree to the stated tolerances, not to the last arcsecond (the server uses the longer series). Accuracy outside 1800 to 2050 degrades for the planets (stated). The Moon's drawn phase is still the crude shifted disc of the renderer; the bright-limb angle is exported (`limb_deg`) for a later renderer change.
