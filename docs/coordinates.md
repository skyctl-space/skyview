# Typed coordinates

The core parses and formats coordinates (`skyview_core::coords`, in the wasm API `SkyViewElement.parseCoord` and `formatCoord`), so a host's form and the component agree on what a typed value means. Nothing is stored. Not legal advice, not a catalogue: just text to numbers and back.

## Right ascension (`kind = 'ra'`)

Hours, minutes, seconds: `05h35m17.3s`, `5h 35m`, `5 35 17`, `05:35:17.3`, `05:35:17,3`. A number with a unit mark (`83.82d`, `83°49′`, `5.5h`) or two or three fields (`5 35`) says its unit: `d` is degrees, `h` or several fields are **hours**. A **bare number** is **degrees** only when it is above 24 (`83.82`; it cannot be hours) or zero; a bare number from above 0 up to 24 (`5.5`) is **ambiguous**: it is refused with the error `ambiguous_unit` and **the caller chooses the unit**, with kind `'ra_hours'` or `'ra_deg'` (Rust: `parse_ra_with(text, BareUnit::Hours | Degrees)`). A CSV column's header or a field's own convention gives the unit; nothing guesses (decimal hours read as degrees would be 15 times off, and still a valid coordinate). 24h and 360 degrees are the same place as 0 and are returned as 0. The answer is in degrees, 0 up to but not including 360. A negative right ascension is refused.

## Declination (`kind = 'dec'`)

`-05:23:28`, `+41 16 09`, `-5°23′28.2″`, `-5d23m28s`, `-5.391`, `41.27`. The answer is degrees from -90 to +90. **The sign of a zero is kept**: `-00:30:00` is -0.5 and `-00:00:00` is negative zero (`negative_zero: true`), so a value just south of the equator is not moved north by a form that dropped the sign. Hours are refused.

## Any angle (`kind = 'deg'`)

The same forms, -360 to 360 degrees: a latitude, a longitude, a field angle.

## Errors

A text that is not a coordinate gives `{ok: false, error, message}`; the error code is one of `empty`, `too_long`, `garbage`, `shape`, `mixed_units`, `fraction_not_last`, `minutes_seconds` (60 or more, or too large), `out_of_range`, `negative`, `ambiguous_unit`. Nothing panics, whatever is typed (a property test feeds arbitrary text).

## Formatting

`formatCoord('ra', deg, decimals)` gives `05h35m17.3s` (0 to 3 decimals of a second, wrapped to 0..24 h, 59.96 s carries into the minute), `'dec'` gives `-05°23′28″` (0 to 2 decimals, the sign always written, `-` also for negative zero), `'deg'` plain decimals. A value that is not a number gives an empty string.
