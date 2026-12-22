# 0017. A downloadable pack is trusted only through an authenticated index

- Status: Accepted, Option A (the owner, 2026-12-17). Option B (a signed, downloaded index) stays a later step, built on A; Option A is built (docs/pack-index.md).
- Date: 2026-12-16

## Context

The pack format ([ADR 0008](0008-data-through-a-data-source-open-pack-format.md)) chains every file to the manifest: the reader checks each file's size and sha256 against the manifest before it parses a byte (`packfmt/reader.rs`). The manifest chains to nothing: `Manifest::parse` checks its shape (format, version, safe paths, hex hashes, known sources), not who wrote it. `pack_version` is a date string that nothing compares. This is the finding F14 of the 2026-12-16 security review of the SkyCtl integration (issue #35).

What that means depends on where a pack comes from:

- **A pack inside the host's own package (SkyCtl's `.deb`, "T0").** The host pins the sha256 of the skyview artifact and of the pack in its own repository and its CI and `build-deb.sh` check them (ADR 0002's design, the vendor SDK pattern). The publisher is whoever merges that pin. Nothing more is needed.
- **A pack the box downloads later ("T1": a finer catalogue, a newer pack, more pictures).** Nothing says where the manifest comes from or what vouches for it. If it is a release asset, anyone who can replace an asset (an account with write access, a leaked token) publishes a pack to every box on which someone presses Install. The readers are bounded and fuzzed, so the likely harm is not code execution but wrong data (objects moved, names changed), a full disk, or a licence problem (a file that is not what its licence entry says). A replayed older manifest is accepted: there is no downgrade protection.
- **Living data (comet elements, satellite elements, anything refreshed daily).** It cannot be pinned by a hash that ships with the host, because it changes every day.

The threat is a replaced or replayed manifest, not a broken file: a file that differs from its manifest entry is already refused.

## Decision (accepted 2026-12-17: Option A for the first downloadable pack; Option B later, on the same index format)

1. **A downloadable pack is trusted only through an index that the host already trusts.** The reader keeps checking each file against the manifest; the host additionally checks the manifest against the index. The index is one line per pack version: `pack_version`, the sha256 of its `manifest.json`, the total size of its layers (the size cap per layer comes from the index, not from the manifest), and the earliest host version that may use it.
2. **Option A, the one recommended for the first downloadable pack: the index is a file that ships inside the host's package** (`pack-index.json` in the `.deb`), and a pack is installable only if its manifest hash is in it. Packs then change with host releases, which is the cadence of the data today (a catalogue release a few times a year). It needs no key, no key custody and no signature code; the publisher is, as for T0, whoever merges the pin and tags the host release.
3. **Option B, when packs must change between host releases: a signed index.** The host downloads `pack-index.json` and its detached Ed25519 signature; the public key is compiled into the host (and may be rotated by a host release that carries both keys for one cycle); the private key is the owner's, kept off GitHub (a hardware token or an offline machine), never in CI secrets. The signed index also carries a monotonic `sequence` number and an `expires` date, so an old index cannot be replayed and a stale one stops being accepted.
4. **Option B is built on A, not instead of it:** the index file format is the same, only where it comes from changes (inside the package, or downloaded and signed). So A can ship first and B can be added without touching the reader or the pack.
5. **No downgrade.** A `pack_version` lower than the installed one is refused unless the person asks for it by name (a "use the older pack" action). `pack_version` becomes a compared value (the date-based `YYYY.M.N` is parsed, not left as a string).
6. **Downloads go to `.part`, are hashed, then renamed; a mismatch deletes the file and says so.** The host reserves the total size from the index before the first byte and refuses a pack that does not fit.
7. **Living data stays untrusted text for ever.** Comet and satellite elements are read by a strict parser with caps, shown and used for display only (never to aim a mount unconfirmed), and every name goes through the host's text cleaning. They never become part of a pack's hash chain and never replace a pack file.
8. **The component stays out of it.** skyview's reader keeps its interface (the host feeds bytes); the check against the index is the host's, because the host owns the download, the disk and the key. skyview ships the helper that compares versions and the test `a_changed_manifest_is_refused` (one byte changed in a file hash, in a path, in `pack_version`; a manifest not in the index; an older manifest) as the contract a host's code must also pass.
9. **A link in a manifest is only ever shown as a link if it is `https:`** (the demo and the host's Credits panel; this part is already done in the demo).

## Alternatives considered

- **Trust the release asset, as today.** The hash chain is real but ends at a file anyone with write access can replace. Fine for T0 (the host pins it); not for a download.
- **A hash list in the host's release manifest only (Option A alone, for ever).** Simple and key-free, but a pack can then never be newer than the host release that lists it; a data fix needs a host release. Good enough while that is true.
- **A signature on every file.** More signatures, more key handling and no gain: the manifest already hashes every file, so signing the manifest (or the index of manifests) covers them all.
- **TLS and the GitHub account alone.** TLS protects the wire, not the publisher; a leaked token publishes over a valid connection. Branch and tag protection and two-person release are good and are done separately, but they are a control on GitHub, not a property of the file the box checks.
- **A transparency log or sigstore.** The right answer for a large ecosystem; far more machinery than one maintainer and a handful of packs need. Revisit if packs ever have third-party publishers.
- **A key per pack publisher (several trusted keys).** Not needed while the owner is the only publisher; the index format leaves room (a `key_id`) without building it.

## Consequences

What it costs the host (SkyCtl):

- **Option A:** a `pack-index.json` in the repository, updated in the pull request that bumps a pack, checked in CI (the pack in the release matches the index line) and packaged in the `.deb`. A small check before Install: hash the downloaded manifest, find it in the index, compare versions, reserve the size. No key. A pack newer than the host's release cannot be installed, which is the price.
- **Option B:** all of A, plus the public key compiled in, a verifier (one Ed25519 verification, a small dependency or a few hundred lines), a refresh of the index with its `sequence` and `expires`, a key-rotation procedure and a documented answer to "the private key is lost or leaked" (a host release with a new key; boxes that cannot update must be told). The owner takes on custody of one key and a signing step at each pack release (offline, a script that prints the command, like the vendor release).
- **The first downloadable pack must not ship before this is decided and built** (the beta plan keeps it out of the first release: T0 only). Until then the host treats "Install a newer pack" as not available.
- **What it does not protect:** a pack the owner publishes by mistake (wrong data, wrong licence) is trusted, because the owner is the publisher; the checks that remain for that are the packer's own (the licence check that fails closed, the golden pack, the reproducible build). A compromised owner machine signs a bad index; keeping the key off the build machine is the point of option B's custody rule.
- **Testing:** the contract tests are written once in skyview (`a_changed_manifest_is_refused`, `an_older_pack_is_refused`, `a_manifest_with_a_javascript_url_shows_no_link`) and repeated in the host with its own index; they need no network.
