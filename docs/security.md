# Security notes

What skyview trusts, what it refuses, and the findings of the security review of 2026-12-16 (issue #36 for the code, #35 for the pack index) with what became of each. Report a problem by a private security advisory on this repository, not a public issue.

## What the component trusts

- The **host** (the page or SkyCtl) is trusted to call the API; everything it passes in is still checked: JSON has a byte cap before it is parsed (4 MiB user objects, 512 KiB a list, 64 KiB the rest, `limits.rs`, documented in [api.md](api.md)), counts are capped again inside, numbers must be finite, text is cleaned and drawn as text, never as markup.
- **Packs and tiles are data**, never code. The readers are bounded (checked arithmetic, size caps, a hash per file against the manifest). A pack reaches a box only through a hash the host already holds (see [pack-index.md](pack-index.md) once it is merged, and [releasing.md](releasing.md)).
- **Living data** (comets, satellite elements, a list somebody sent) can never be pinned: it is untrusted text for ever, parsed strictly, capped, displayed only.

## Findings of the review of 2026-12-16 and their disposition

| Finding | State | Where |
|---|---|---|
| F3 JSON escaping of names | fixed | #26 |
| F4 ambiguous bare right ascension | fixed | #28 |
| F6 memory and time bombs inside the caps | fixed: byte caps before parsing, typed structs, counts, host ids resolved once into an index (a 5,000-id list draws a frame in budget), the text-width cache is emptied at 4,096 entries | #39; tests `an_oversized_json_is_refused_before_parsing`, `a_list_of_5000_ids_draws_a_frame_in_budget` |
| F6 paste box (`clipboardData` over 256 KiB refused) | a rule for the host, not code here: the demo has no paste box and its file import checks `file.size` (1 MiB); SkyCtl applies the rule in its own UI (written in [api.md](api.md)) | accepted as a host rule |
| F7 numbers that are not numbers | fixed: every setter refuses NaN and infinity and keeps its state, `total_cmp` in the sort, `BinPack::parse` refuses non-finite numbers | #39; `no_setter_accepts_a_non_finite_number` |
| F8 the element remembers a bad list | fixed: stored only after the component accepted it | #39 |
| F17 plain HTTP | fixed: Pages enforces HTTPS (checked 2026-12-21) | repository settings |
| F17 CSP for the demo | fixed: a `<meta>` policy, `default-src 'none'`, own origin only; a browser test fails on a violation | #39 |
| F17 hash-named files and `integrity` | fixed: `scripts/hash-demo-files.mjs` names the code files by content and pins the entry script with a sha384 `integrity` (a stale cache cannot mix an old script with a new wasm) | this change |
| F17 own host name for the demo | **open, needs the owner (DNS)**: the demo is a path (`/skyview/`) on the organisation's domain and shares its origin. Nothing is stored in the demo but the user's own list, layers and (only by their choice) site; a root service worker of that domain could still control it. Until a subdomain exists: keep nothing else on `skyctl.space` that writes `localStorage` under keys of the demo or registers a root service worker | tracked in #36 |
| Geolocation in the demo | the demo does have "Use my location" (#31): only on a press, HTTPS only, rounded (0.01 degree, the owner's choice, finer than the 0.1 proposed), kept in memory and stored only behind "remember", never in the URL or hash; test `the_site_is_never_in_the_url_or_in_storage` | accepted |
| F14 authenticated pack index | design in [pack-index.md](pack-index.md) | #35 |
| manifest `url` as a link | fixed: only `https:` links are links; `a_manifest_with_a_javascript_url_shows_no_link` | #39 |
