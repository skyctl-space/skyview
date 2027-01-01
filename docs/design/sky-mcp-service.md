# A read-only sky service for AI assistants (MCP)

- Status: **Proposed** (design note only; nothing is built, nothing is hosted)
- Date: 2026-12-31
- Timing: the owner decided to build it **later, after SkyCtl 1.0**. When built, the code goes in a new public repository `skyctl-space/skyview-sky-mcp`, and the product is named **SkyView Sky** (decided 2026-12-31; the repository is created only when the work starts).
- Question from the owner: could skyview by itself be an online MCP service that gives Claude and other AI assistants good information about the sky?

Short answer: yes, and it should start as a **local stdio MCP binary** built from the sky maths we already have, with a **hosted remote endpoint** added once the tools, the licences and the privacy rules have been tested. It is a sky facts service. It never touches a telescope, and it is a separate product from SkyCtl's box connector.

## 1. Why: what assistants get wrong about the sky

A language model knows astronomy as text. It does not know where anything is **at a given time and place**, and it does not say when it is guessing. Typical failures:

| Question | What a model does without a tool |
|---|---|
| "When does Saturn rise tonight in Lisbon?" | gives a plausible time from an old article, off by hours or months |
| "What can I see tonight with binoculars?" | lists the same famous objects whatever the season, latitude or Moon |
| "Is the Moon in the way for M31 on Saturday?" | does not know the Moon's phase or its position on that date |
| "When is the next Venus-Jupiter conjunction, and can I see it from here?" | invents a date or quotes one already past; ignores whether it happens in daylight |
| "Where do I look for the Orion Nebula?" | "in Orion" with no direction or height for the user's time |
| "When does astronomical twilight end on 3 March in Oslo?" | wrong; also misses that there may be no astronomical night in summer |
| "Is NGC 7000 bright enough for my 80 mm?" | magnitude and size remembered wrongly or not at all |
| time zones | mixes UTC and local time, forgets daylight saving time |

Each of these is a **computation** (ephemeris, rise and set, twilight, altitude and azimuth) or a **lookup in a catalogue**. We already compute them, with tests against published examples, in `skyctl-sky` (SkyCtl's crate behind `/api/sky/*`: rise, transit and set, twilights, dark windows, Moon phase, the Tonight ranking, search) and in `skyview-core` (the Sun, Moon, planets and their moons, satellites and comets from given elements; [ephemeris.md](../ephemeris.md)).

### Proposed tools

Seven read-only tools. All carry the annotations `readOnlyHint: true`, `idempotentHint: true`, `openWorldHint: false`. Each returns `structuredContent` that matches a declared `outputSchema`, plus a short text summary for clients that only read text.

**Conventions, the same in every tool.** These are written into every tool description because a model will otherwise guess:

- **Place**: `lat_deg` (north positive), `lon_deg` (**east positive**; the Americas are negative), optional `elevation_m`. The server rounds them to 0.1 degree before use (section 4), and the answer says so (`place_used`).
- **Time**: ISO 8601 **with an offset** (`2027-01-05T21:30:00+01:00`) or `"now"`. A time without an offset is refused with a message, not guessed. A date-only input (`night_of: "2027-01-05"`) means the night that **starts** on that local evening.
- **Time zone**: optional `tz` (an IANA name such as `Europe/Lisbon`). With it, every time in the answer is given twice: `utc` and `local` (with its offset). Without it, the answer is in UTC and says so. The server never guesses a zone from coordinates in v1.
- **Angles**: degrees, named in the field: `alt_deg`, `az_deg` (from north through east), `dec_deg`, `ra_hours` (and `ra_deg`). Altitudes are geometric unless the field says `_refracted`.
- **Every answer** carries `accuracy` (for example "Moon about 10 arcseconds, planets a few arcminutes, times about 1 minute"), `sources` (catalogue, licence, credit line; section 5) and, when the Sun is involved, a fixed safety line ("Never look at the Sun through binoculars or a telescope without a proper solar filter").

| Tool | Input | Output |
|---|---|---|
| `sky_search` | `query` (a name, designation or description: "Andromeda galaxy", "M 31", "NGC 224", "Sirius", "Jupiter"), `limit` (at most 20) | candidates: `id` (`dso:...`, `star:...`, `body:...`), names, type, magnitude, constellation |
| `sky_object` | `id` | facts: designations and common names, type, magnitude, size (arcmin), J2000 position, constellation, distance where the catalogue has it, `sources` |
| `sky_position` | `id`, `place`, `time`, `tz` | position of date and J2000, `alt_deg`, `az_deg`, **where to look in words** (16-point direction, height in fists, as skyctl #1388), above the horizon or not, for the Moon and planets also phase, illuminated fraction, apparent size, distance, elongation from the Sun, separation from the Moon |
| `sky_rise_set` | `id`, `place`, `night_of` or `date`, `tz`, `limit_alt_deg` (default the standard horizon) | rise, transit, set (`utc`, `local`), highest altitude, `visibility` (`normal`, `always_above`, `never_rises`), the hours it is above the limit in the dark |
| `sky_night` | `place`, `night_of`, `tz` | sunset, the three twilights, dark window (or "no astronomical night"), sunrise, Moon rise, set, phase and illumination, the moonless dark hours, a 10-minute curve of the Sun's and the Moon's altitude (as skyctl #1387) |
| `sky_tonight` | `place`, `night_of`, `tz`, filters: `kinds`, `max_mag`, `min_alt_deg` (default 30), `equipment` (`eye`, `binoculars`, `small_scope`, `large_scope`), `limit` (at most 30) | ranked list, the same ranking as SkyCtl's Tonight: best time, highest altitude, hours above the limit, distance from the Moon, one-line reason |
| `sky_events` | `from` (a date), `days` (at most 60), optional `place` and `tz`, `kinds` | Moon phases, conjunctions and close approaches, oppositions, greatest elongations, equinoxes and solstices, the Moon near bright planets and stars (as skyctl #1389); with a place, each event also says whether it can be seen from there (in the dark, above the horizon) |

Left out of v1 on purpose: satellite passes (no element data we may redistribute, see section 5), imagery, a place-name lookup (a geocoder brings its own data licence and a privacy question; the model nearly always knows a city's coordinates), anything that writes.

Also offered as MCP **resources**: `sky://licences` (every source, its licence and credit line) and `sky://conventions` (the list above), so a client can read them once.

## 2. What exists already

Read 2026-12-31 from search listings; their code was **not** read and their accuracy not checked.

| Project | What it is | How ours would differ |
|---|---|---|
| `@cyanheads/astronomy-mcp-server` (npm) | local server: planet and Moon positions, rise and set with twilights, phases, eclipses, seasons; optional JPL Horizons extension | no deep-sky catalogue, no observing ranking |
| `mcp-stargazing` (PyPI) | local server on Astropy: rise and set, alt/az, planets above the horizon | Python and Astropy at run time; no curated catalogue or licence statement in answers |
| `chuk-mcp-celestial` (PyPI) | planet events, rise, set, transit, from the US Navy Astronomical Applications API (or a local ephemeris file) | depends on a third-party web API; we compute everything locally |
| `ephemeris-mcp` (PyPI) | planetary positions with the Swiss Ephemeris | the Swiss Ephemeris is AGPL or commercial; ours is MIT code |
| An "Ephemeris MCP" actor on Apify | hosted Sun, Moon and planet positions | a paid platform; no deep-sky objects or observing advice |

The gaps we would fill: **deep-sky objects** (13,371 OpenNGC objects with common names) and a **"what is good tonight" ranking** that knows the Moon, the twilight and the user's limit; directions in words; events filtered by whether they can be seen from the caller's place; the **source and licence in every answer**; the same numbers as SkyCtl and skyview, tested against published examples; and a hosted endpoint with written privacy rules.

### The MCP specification today (read 2026-12-31)

The current revision is **2026-07-28** (modelcontextprotocol.io, "Transports" and "Authorization"):

- Two standard transports: **stdio** and **Streamable HTTP**. In this revision Streamable HTTP is **stateless**: each JSON-RPC request is its own POST to one endpoint, there is no `initialize` handshake, no `Mcp-Session-Id` and no GET stream. Every request carries its protocol version and client info in `_meta`, mirrored into the headers `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name`, which the server must check against the body (error `-32020 HeaderMismatch`). The old HTTP+SSE transport (2024-11-05) is deprecated. A server that also wants clients on 2025-03-26 to 2025-11-25 must implement their session behaviour as well.
- The server **must validate `Origin`** (403 when it is present and wrong).
- **Authorization is optional.** When used, it is OAuth 2.1 with Protected Resource Metadata (RFC 9728), Client ID Metadata Documents preferred and Dynamic Client Registration deprecated. A public, read-only service can run with **no authorization**.
- Claude's custom connectors accept a server with no sign-in ("No sign in"), and the calls come from Anthropic's cloud, so the server must be public on port 443. One public report says a no-auth server failed to connect; we would test this before announcing anything.
- The official Rust SDK (`rmcp`, 3.x) is said to support stateless Streamable HTTP for 2026-07-28 (docs.rs; not tried).

A stateless protocol suits us: no session store, any instance answers any request, and a request is cheap to cache.

## 3. Architecture options

### What can run where

| Piece | Size | Notes |
|---|---|---|
| Sun, Moon, planets, twilights, rise/set, events | code only, no data | `skyctl-sky` and `skyctl-tracking` (VSOP87, Meeus Moon), or `skyview-core`'s `ephemeris.rs`. **Pick one engine** (below) |
| Deep-sky objects (OpenNGC, `objects.svo`) | under 1 MB | fits everywhere |
| Named stars (IAU WGSN, 449 stars) | tens of KB | fits everywhere |
| Stars to V = 9 (Hipparcos and Tycho-2) | about 2 MB of the 2.8 MB base pack | fits everywhere, but **non-commercial** (section 5) |
| Deep stars to V = 12, imagery tiles (Gaia, DSS2) | tens of MB | not needed by any tool; left out |

**One engine.** Both repositories compute the Sun, Moon and planets. `skyctl-sky` is the more exact (IAU 2006 precession, 63-term nutation, VSOP87) and is what SkyCtl's `/api/sky/*` already serves, including rise, set, twilight and the Tonight ranking, so the service should use `skyctl-sky`, and `skyview-core` only for what it alone has (the planets' moons, SGP4, comets) when those tools come. The answers then match what a SkyCtl box shows.

**What blocks WebAssembly today.** `skyctl-sky` depends on `skyctl-core` for `clean_text`, and `skyctl-core` pulls in `serialport` and `libc`, which do not build for `wasm32-unknown-unknown`. A native build has no problem. A WebAssembly build needs `clean_text` and the sky maths in a crate without I/O dependencies (a small move in SkyCtl, done as a pure move; or a feature on `skyctl-core`). That move is the one piece of work outside the new service.

### Free hosting on a home computer (preferred path)

Decided order, cheapest first:

1. **A local stdio program** (section (b)). No network, no cost, works in Claude Code and Claude Desktop.
2. **The same arm64 binary on a home Raspberry Pi, published with Tailscale Funnel**, as a free public beta. Funnel gives a public https address on `*.ts.net` with a certificate, needs no port opened on the router and keeps the home IP address out of sight. Claude's remote connectors call from Anthropic's servers, not from the user's device, so a public address is required; a private tailnet address would not work for them.
3. **Cloudflare Workers** only if the service becomes popular. The free plan works only with precomputed results (10 ms of CPU per request); the paid plan is USD 5 a month (section (a)).

**Performance on a Pi 3 (1 GB).** The light tools (`sky_search`, `sky_object`, `sky_position`, `sky_rise_set`, `sky_night`) are a few milliseconds of maths and are fine. The heavy tools are made fast by precomputing, not by a faster machine:

- `sky_events` is computed **once a day for the whole world** (it is mostly geocentric), and the per-place visibility is added to the cached result cheaply per request.
- `sky_tonight` is cached **per night and per 0.1 degree grid cell**, which is the same rounding the privacy rules already apply (section 4), so the cache key carries no more detail than the service keeps.
- Leaving Hipparcos and Tycho-2 out (section 5: non-commercial licence) keeps the data set and the memory small: named stars, OpenNGC and the planets need well under 1 MB of data.

**Availability and limits.** The service is down when the home power or internet is, and a restart or an update of the Pi takes it down for a moment. That is acceptable for a beta and must be said on the terms page. Funnel has bandwidth and connection limits set by Tailscale; they are not quoted here, so check Tailscale's current Funnel documentation before relying on it. The answers are small, which helps.

**Security.** A public service on a home network must not become a way in.

- **Best:** a separate device (an old Pi used for nothing else) or an isolated container with **no route into the home network**.
- **If it must share a Pi that is also the Tailscale gateway:**
  - run it as its own unprivileged user, and sandbox it with systemd: `DynamicUser=yes` (or `User=` with a dedicated account), `ProtectSystem=strict`, `ProtectHome=yes`, `PrivateTmp=yes`, `NoNewPrivileges=yes`, `RestrictAddressFamilies=AF_INET AF_INET6` (or `AF_UNIX` only if Funnel hands it a socket), `IPAddressDeny=any` with `IPAddressAllow=` for its own port on loopback only, `CapabilityBoundingSet=` (empty), and `MemoryMax=` (for example 200M) so a bug cannot starve the gateway;
  - no access to the Tailscale state directory or socket (it is owned by root and the service's user cannot read it; Funnel forwards to the service's local port, the service never talks to `tailscaled`);
  - a **tailnet ACL** so that the Funnel node cannot open connections to any other device on the tailnet (it accepts nothing from the tailnet except what the Funnel rule needs, and initiates nothing).
- The service itself is **read-only**: it takes no URLs, tokens or file paths, writes nothing, and **keeps no logs** beyond the counters of section 4.

**Privacy of the address.** A Funnel address shows the tailnet's name (`<machine>.<tailnet-name>.ts.net`). Use a **neutral tailnet name** that says nothing about a person or a place, or later put a custom domain in front of it (a reverse proxy or a Worker that forwards), which also lets the service move without breaking the addresses people have added.

**Build detail.** The Pi path builds natively, so the `skyctl-core` dependency is no problem there. `skyctl-sky` depends on `skyctl-core` only for `clean_text`, but `skyctl-core` also carries the engine's serial helper (`serialport`, `libc`), which blocks a WebAssembly build. A pure move of `clean_text` and the sky maths into a crate without I/O dependencies would fix it. It is needed only for option 3, not for the Pi.

### (a) Hosted remote server

| Where | How | Rough monthly cost | Fit |
|---|---|---|---|
| **Cloudflare Workers** (Rust to WebAssembly, `workers-rs`) | the data compiled in or as static assets; the stateless protocol maps onto one Worker | **Free** plan: 100,000 requests a day, but only 10 ms of CPU per request, which `sky_tonight` and `sky_events` may exceed. **Paid: USD 5** a month, with 10 million requests and 30 million CPU-milliseconds included, then USD 0.30 per million requests (Cloudflare's pricing page, read 2026-12-31) | best: global, no server to patch; needs the WebAssembly split above; bundle size limits to check |
| Cloudflare Containers | the native binary in a container behind a Worker | needs the USD 5 plan plus usage (not priced here) | if the WebAssembly split is not wanted |
| Fly.io | one small machine running the native binary | a few USD (not checked) | simple; one region unless paid for more |
| A small VPS | the native binary behind Caddy or nginx | about USD 4 to 6 (not checked) | cheapest fixed cost; we patch the OS ourselves |

Load is small: a request does a few milliseconds of maths. `sky_events` for a given window is mostly geocentric and the same for everyone, so it can be computed once a day and served from a cache. Only the visibility filter depends on the place.

### (b) Local stdio binary

`skyview-sky-mcp` (name in section 6) as a single static binary for macOS, Windows and Linux on x86-64 and arm64, built from the same crate, with the data compiled in (a few MB). It runs with no network at all: no privacy question, no rate limits, no hosting cost, and it works in Claude Code, Claude Desktop and other MCP clients today. It cannot be used from Claude on the web or a phone. A Claude plugin can carry it, as for the box connector ([skyctl ADR 0097](https://github.com/skyctl-space/skyctl/pull/1261)).

### (c) Both from one crate (recommended)

One library crate holds the tools: schemas, conventions, the maths calls, the attribution. Two thin front ends: `stdio` (native) and `http` (Streamable HTTP, stateless, as a Worker or a native server). The tool tests run once against the library, and a conformance test runs each front end with an MCP client. The repository is decided in section 7. It should **not** be SkyCtl's repository, which is too large for the connector directory (ADR 0097 found its 50 MiB limit) and carries the hardware code.

## 4. Privacy and abuse

A caller sends a place. That is personal data when it is someone's home.

- **Round first.** The server rounds latitude and longitude to **0.1 degree** (about 11 km) before anything else, and only the rounded value is used or returned. The effect on the answer is at most about 30 seconds on a rise time (the bigger term is the horizon, which we do not model). The tool descriptions ask the model to send city-level coordinates.
- **No accounts, no keys, no cookies.**
- **No request logging.** The service logs counters only: tool name, status, duration, protocol version, the client name from `_meta` (Claude, Cursor and so on), with no place, no time argument, no IP address and no request body. The host's own request logs are turned off where the host allows it (Workers Logs and Logpush off). The privacy policy says what the host itself still sees (IP addresses at the edge).
- **Rate limits.** Calls from Claude's connectors come from Anthropic's address ranges, so a per-IP limit would throttle all Claude users at once. Limits are on **work** instead: hard caps in every schema (`days` at most 60, `limit` at most 30), a time budget per request, a cache for place-independent results, a global request ceiling with a polite `429`, and the host's DDoS protection. An abuse case is a cost case, not a data case: there is nothing to steal.
- **Inputs are data.** Search text is length-capped and only matched, never echoed into instructions. Catalogue text goes through `clean_text` (skyctl ADR 0070), so a name cannot carry markup or control characters into a model's context. No tool takes a URL, a host name or a file path, so there is nothing to make the server fetch.
- **Terms**: free, no warranty, not for navigation or safety, not for pointing at the Sun. Credits and data licences on the same page. A short privacy policy (rounding, no logs, no accounts, the host) is needed for a directory listing anyway.

## 5. Licences of the data

A hosted service **distributes** the data in its answers. The base pack's licences ([data-sources.md](../data-sources.md), [ADR 0009](../adr/0009-sky-data-keeps-its-own-licences.md)) decide what the service may include. skyview #88 (one list of every data file with its upstream sources) should be finished first and is the list this section points to. Not legal advice.

| Data | Licence | Hosted service | Local binary |
|---|---|---|---|
| Sun, Moon, planets, twilights, events | our MIT code; published formulas and tables (Meeus, Standish, VSOP87) | **yes** | yes |
| OpenNGC (deep-sky objects) | CC BY-SA 4.0 | **yes, with attribution in each answer that uses it** ("OpenNGC, M. Verga, CC BY-SA 4.0") and a link to the licence. The converted file stays its own file, as in the pack | yes |
| IAU WGSN star names (449 stars, positions, magnitudes) | CC BY (version not stated, 4.0 assumed) | **yes**, credit "IAU WGSN" | yes |
| Hipparcos and Tycho-2 (stars to V = 9) | CC BY-NC 3.0 IGO, credit "ESA" | **not in v1.** A free, no-ads service is very probably non-commercial use, but any donation, sponsor, paid plan or hosting on a company account reopens the question. No v1 tool needs faint stars: named stars cover bright-star questions and star hops | yes, as non-commercial with its licence text, as the pack does today |
| Constellation figures and boundaries (d3-celestial) | BSD-3-Clause for the repository; upstream terms not stated (flagged in data-sources.md and #88) | **the name of the constellation an object is in** needs the boundaries. Use them only after #88 settles them, or take the boundaries from their original publication (Delporte's IAU boundaries; Roman 1987, CDS VI/42) after reading its terms | same |
| Lynds dark nebulae, RCW regions | terms not confirmed (the owner bundled them on 2026-12-18) | **not in v1** of the hosted service; publishing them on the internet is a wider use than bundling them in an app | owner's choice |
| DSS2, Gaia imagery | CC BY-NC-SA 4.0; CC BY-SA 3.0 IGO | not used: no tool returns pictures | not used |
| Satellite and comet elements (CelesTrak, MPC) | no redistribution grant found (CelesTrak); not checked (MPC) | not in v1. Passes are predictions computed from the elements, not a copy of them, but fetching on behalf of every caller needs CelesTrak's usage policy read again and probably a question to them | a user may point it at their own files later |

**Attribution in answers.** Each answer lists only the sources it used (`sources: [{name, licence, credit, url}]`), and the text summary ends with one credit line. The full list is the `sky://licences` resource and a page on the service.

## 6. Kept apart from SkyCtl's box connector

The box connector ([skyctl ADR 0097](https://github.com/skyctl-space/skyctl/pull/1261)) is a local plugin that controls a telescope on a home network, behind a token and safety tags. The sky service must never be confused with it:

- **A different name.** Proposed: **"SkyView Sky"**, binary and package `skyview-sky-mcp`, tools prefixed `sky_`. Never "SkyCtl" in its name, and its listing never suggests it can control anything.
- **No hardware.** No tool moves, connects to or reads a device. No tool accepts an address, a host name or a token. The answers carry no "Go to" or mount commands, only positions and words.
- **No shared credentials or infrastructure secrets.** The sky service has none. It uses its own repository, its own release keys and its own host account or project. A box token is never sent to it and it has no field for one.
- **No call between them.** A user may install both, and the model may then use positions from one when asking the other to act. That is the user's choice in their client. The services do not know about each other. The box keeps its own `/api/sky/*` for its own screens.

## 7. Effort, risks, first step

**Effort** (agent-weeks, rough):

| Step | Effort |
|---|---|
| Library crate with the seven tools on `skyctl-sky`, schemas, conventions, attribution, tests against published examples and against SkyCtl's own answers | 1.5 |
| `sky_events` (depends on skyctl #1389's event finder; reuse it, do not write a second one) | 0.5 after #1389 |
| stdio front end, release binaries for 6 targets, a Claude plugin | 0.5 |
| Split `clean_text` and the sky maths out of `skyctl-core` so they build for WebAssembly (a pure move in SkyCtl) | 0.5 |
| Streamable HTTP front end (stateless, Origin check, header checks), Worker build, caps, cache, terms and privacy pages | 1 |
| Hosting steps (account, domain, deploy) | the owner |

**Risks**

- **Wrong answers stated with confidence.** The tools must state accuracy and refuse what they cannot do (for example a date outside 1800 to 2050, where the planet series stop). Tested against USNO and published examples, as the crates already are.
- **Time zones.** The most likely source of user-visible errors. Mitigation: no guessing; `utc` always present; `local` only with an IANA `tz` the caller gave. The time-zone database adds about 100 KB or more to a build.
- **Licences.** Kept narrow by section 5; finishing #88 first removes the d3-celestial question.
- **Scope creep** into a planetarium: no pictures, no charts, no accounts in v1.
- **Cost or abuse** on a public endpoint: caps and the global ceiling; the worst case is a USD 5 plan's overage, which an alert on the host can watch.
- **Spec churn**: the 2026-07-28 revision changed the HTTP transport. Older clients may still speak 2025-11-25. The SDK should handle both, and a conformance test pins it.
- **Maintenance**: the ephemeris series are valid to 2050, Delta T needs a yearly look, and the catalogues have releases. That work is shared with SkyCtl.

**Recommended first step.** Build the library crate and the **local stdio binary** with five tools (`sky_search`, `sky_object`, `sky_position`, `sky_rise_set`, `sky_night`) and only the MIT, CC BY-SA and CC BY data. Try it in Claude Code against a list of 30 real questions, with the answers checked against USNO and the box. Then add `sky_tonight` and `sky_events` (after skyctl #1389), and then the hosted endpoint on Cloudflare Workers once the WebAssembly split is done.

## Decisions for the owner

1. **Do it at all, and in which order.** *Recommended:* local stdio binary first, hosted later. Alternative: hosted first, which needs the WebAssembly split and the privacy policy before anyone can try it.
2. **Where the code lives.** *Recommended:* a new public repository `skyctl-space/skyview-sky-mcp`, MIT, depending on `skyctl-sky` (after the split) and on skyview's pack. Alternatives: a crate in this repository, which mixes a server into the component's repository and its release; or in SkyCtl, which is too large for a directory listing and sits next to the hardware code.
3. **Name.** *Recommended:* "SkyView Sky" (`skyview-sky-mcp`). Anything without "SkyCtl" will do.
4. **Hipparcos and Tycho-2 in the hosted service.** *Recommended:* no in v1; named stars only. Alternative: include them as a non-commercial service, with the ESA credit in each answer.
5. **Lynds and RCW in the hosted service.** *Recommended:* no until the terms are confirmed (the CDS question draft could ask).
6. **Host.** *Decided order:* local stdio, then the same binary on a home Raspberry Pi behind Tailscale Funnel as a free public beta (section 3, "Free hosting on a home computer"), then Cloudflare Workers only if it gets popular, on the USD 5 plan (the free plan's 10 ms CPU limit is too tight for two of the tools). Alternative: a small VPS with the native binary, if the WebAssembly split is not wanted.
7. **Domain.** *Recommended:* a subdomain of the project's site (for example `sky.skyctl.app/mcp`), on its own Worker with no other secrets. Alternative: a separate domain, which makes the separation from the box connector even clearer.
8. **Location rounding.** *Recommended:* 0.1 degree. Alternatives: 0.01 degree (about 1 km; more exact, less private) or 1 degree (too coarse for rise and set times).
9. **Directory listing.** *Recommended:* only after the hosted service has run for a month with the counters looking sane; it needs a privacy policy and a support contact (as ADR 0097 found).

## Sources read for this note (2026-12-31)

- MCP specification 2026-07-28: modelcontextprotocol.io/specification/latest/basic/transports, .../transports/streamable-http, .../basic/authorization
- Claude custom connectors (no sign-in option, calls from Anthropic's cloud): claude.com/docs/connectors/custom/add-unlisted, support.claude.com article 11175166
- Cloudflare Workers pricing: developers.cloudflare.com/workers/platform/pricing/
- Search listings for existing servers: npm `@cyanheads/astronomy-mcp-server`, PyPI `mcp-stargazing`, `chuk-mcp-celestial`, `ephemeris-mcp`, Apify "Ephemeris MCP"
- `rmcp` on docs.rs (stateless Streamable HTTP for 2026-07-28)
- This repository: [data-sources.md](../data-sources.md), [ephemeris.md](../ephemeris.md); SkyCtl: `crates/sky/README.md`, ADR 0070, ADR 0097 (PR #1261), `docs/project/mockups-sky-ideas-2026-12-31/README.md`
