# The pack index (ADR 0017, Option A)

A host trusts a **downloadable pack** only through an index it already holds. The pack's own files are chained to its `manifest.json` by sha256 (see [pack format](pack-format.md)); the manifest was chained to nothing, so whoever could replace a release asset could publish a pack. The index closes that: **the sha256 of the manifest must be in the index**, and the index ships inside the host's own package (SkyCtl's `.deb`), never from the place the pack comes from. A pack inside the host's package needs no index: the host pins its sha256 itself.

## Format (`tools/pack/pack-index.json`)

```json
{ "format": "skyview-pack-index", "format_version": 1,
  "packs": [ { "pack_version": "2026.12.2", "pack_format_version": 1,
               "manifest_sha256": "<64 hex: sha256 of the bytes of manifest.json>",
               "total_bytes": 14513283, "max_file_bytes": 7339168 } ] }
```

One entry per trusted pack version. `pack_version` is `YYYY.M.N`, compared as three numbers (`2026.2.9` is older than `2026.12.1`). `total_bytes` is what the host reserves before the first byte; `max_file_bytes` caps each layer. The size caps come from the index, not from the manifest. An index is at most 256 KiB and 1000 entries; an unknown `format_version` is refused, never partly read (a later signed index, Option B, is a newer version with a signature, so an old reader cannot ignore it by mistake).

## What a host checks (`PackIndex::verify_manifest`, `PackReader::feed_manifest_checked`, in the browser `set_pack_index` / the element's `packIndex`)

1. The sha256 of the **exact bytes** of `manifest.json` is in the index. One changed byte (a file hash, a path, `pack_version`, whitespace) is a different hash: refused (`a_changed_manifest_is_refused`).
2. The manifest parses, and its `pack_version` and `format_version` are the entry's.
3. Its files add up to no more than `total_bytes` and none is bigger than `max_file_bytes`.
4. **No downgrade**: a version lower than the installed one is refused unless the person asks for the older pack by name (`allow_older`) (`an_older_pack_is_refused_unless_asked_for`). The same version again is accepted.
5. Then every file is checked against the manifest as before: a tampered file is refused (`a_tampered_pack_file_is_refused_after_a_vouched_manifest`). A failure loads nothing and changes nothing.

The host also downloads to `.part`, hashes, then renames; deletes a mismatch and says so; and reserves `total_bytes` first. That is the host's code; skyview supplies the checks above as the contract the host's tests must also pass (`crates/skyview-core/tests/packindex.rs`).

## Pinning, and how SkyCtl stays compatible

SkyCtl pins sha256 values in its vendor manifests; the index is the same idea one level up: the host copies `tools/pack/pack-index.json` of the tagged commit into its repository (a pull request that a person reviews, like a vendor pin) and packages it. The entry's `manifest_sha256` is the value SkyCtl already pins for a pack (`tools/pack/published-pack.sha256` is the same number for the published demo pack). Nothing about the release files changes: `skyview-artifact.json` and `SHA256SUMS` stay as they are.

## Publishing a pack

`skyview-packer index-add --pack DIR` adds the entry of `DIR/manifest.json` to `tools/pack/pack-index.json` (sorted, deterministic); `skyview-packer index-check --pack DIR` fails unless the index lists exactly that manifest. CI runs the check on the pack it builds and `package-demo.sh` on the demo's pack, so a changed pack with no new index line does not pass. Packs change with host releases (the cadence of the data). Option B (a signed, downloaded index with a sequence number and expiry, key custody off GitHub) is later and uses the same entries.

## Not covered

Living data (comet and satellite elements) cannot be pinned: it stays untrusted text with strict parsing, caps and cleaned names ([security notes](security.md)). A pack the owner publishes by mistake is trusted: the checks for that are the packer's licence check and the reproducible build. Links in a manifest are shown only if `https:`.
