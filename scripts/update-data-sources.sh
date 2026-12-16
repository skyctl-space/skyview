#!/usr/bin/env bash
# Refresh the mirror of the pack's source files (ADR 0015): fetch every source file from its ORIGINAL source, verify it against the sha256
# pinned in tools/pack/sources.json and tools/pack/dss2-red-cutouts.json, stage the files exactly as fetched with the licence texts and a
# README, and PRINT the `gh release` command for the owner to run. This script never creates or changes a release.
#
# Usage: scripts/update-data-sources.sh [--cache DIR] [--out DIR] [--stage-only]
#   --cache DIR    where the downloads are kept (default .cache/skyview-pack; the cutouts go to DIR/../skyview-dss unless SKYVIEW_CUTOUTS is set)
#   --out DIR      the staging folder (default .cache/data-sources-<tag>)
#   --stage-only   do not ask the sources: stage what the cache already holds (it is still verified against the pins)
# A new source or a changed file is a change to sources.json first (`skyview-packer fetch --record`), reviewed in a pull request; the release
# is made from that commit. Needs: cargo (or a built target/release/skyview-packer), python3, gh (only to run the printed command).
set -euo pipefail
cd "$(dirname "$0")/.."
CACHE=.cache/skyview-pack; OUT=""; STAGE_ONLY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --cache) CACHE="$2"; shift ;;
    --out) OUT="$2"; shift ;;
    --stage-only) STAGE_ONLY=1 ;;
    *) sed -n 2,12p "$0" >&2; exit 2 ;;
  esac
  shift
done
CUTOUTS="${SKYVIEW_CUTOUTS:-$(dirname "$CACHE")/skyview-dss}"
SRC=tools/pack/sources.json
TAG=$(python3 -I -c 'import json;print(json.load(open("tools/pack/sources.json"))["mirror"]["tag"])')
REPO=$(python3 -I -c 'import json;print(json.load(open("tools/pack/sources.json"))["mirror"]["repo"])')
OUT="${OUT:-.cache/data-sources-$TAG}"
PACKER="${CARGO_TARGET_DIR:-target}/release/skyview-packer"
[ -x "$PACKER" ] || cargo build --release -p skyview-packer
if [ "$STAGE_ONLY" = 0 ]; then
  echo "asking the original sources (slow the first time: the DSS service is asked one request at a time)" >&2
  "$PACKER" fetch --upstream-only --cache "$CACHE" >&2
  "$PACKER" fetch-images --upstream-only --cache "$CACHE" --cutouts "$CUTOUTS" >&2
  "$PACKER" fetch-gaia --upstream-only --cache "$CACHE" >&2
fi
rm -rf "$OUT"; mkdir -p "$OUT"
python3 -I - "$SRC" "$CACHE" "$CUTOUTS" "$OUT" "$TAG" "$REPO" <<'PY'
import gzip, hashlib, json, os, shutil, sys
src, cache, cutouts, out, tag, repo = sys.argv[1:7]
doc = json.load(open(src))
def sha(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""): h.update(b)
    return h.hexdigest()
rows, readme = [], []   # (asset, source id, size, sha256)
names = set()
def stage(path, asset, sid):
    if asset in names: sys.exit(f"duplicate asset name {asset}")
    names.add(asset)
    shutil.copyfile(path, os.path.join(out, asset))
    rows.append((asset, sid, os.path.getsize(path), sha(path)))
for s in doc["sources"]:
    for d in s.get("downloads", []):
        p = os.path.join(cache, d["file"])
        if not os.path.exists(p): sys.exit(f"{d['file']}: not in the cache")
        if sha(p) != d["sha256"]: sys.exit(f"{d['file']}: sha256 differs from sources.json")
        stage(p, d["file"], s["id"])
    sv = s.get("service") or {}
    if sv.get("file") and not s.get("cutouts"):   # a source with one file fetched by its own command (the Gaia image, in <cache>/gaia/)
        p = os.path.join(cache, "gaia", sv["file"])
        if not os.path.exists(p): sys.exit(f"{sv['file']}: not in {cache}/gaia (run skyview-packer fetch-gaia)")
        if sha(p) != sv["sha256"]: sys.exit(f"{sv['file']}: sha256 differs from sources.json")
        stage(p, sv["file"], s["id"])
    if s.get("cutouts"):
        lst = json.load(open(s["cutouts"]))
        for c in lst["cutouts"]:
            if "missing" in c: continue
            cp = os.path.join(cutouts, c["file"])
            if not os.path.exists(cp): sys.exit(f"{c['file']}: not in {cutouts}")
            with gzip.open(cp, "rb") as g:
                h = hashlib.sha256()
                for b in iter(lambda: g.read(1 << 20), b""): h.update(b)
            if h.hexdigest() != c["sha256"]: sys.exit(f"{c['file']}: sha256 differs from the cutout list")
            stage(cp, c["file"], s["id"])
    lf = s.get("license_file")
    if lf and os.path.exists(os.path.join("tools/pack", lf)) and os.path.basename(lf) not in names:   # one licence text can serve two sources
        stage(os.path.join("tools/pack", lf), os.path.basename(lf), s["id"])
# the README: every file, its source, the licence quoted, the reading date, the non-commercial notice
L = [f"# Source files of the skyview data pack ({tag})", "",
     f"These are the files that `skyview-packer` reads to build the sky data pack of [{repo}](https://github.com/{repo}), **exactly as fetched** from the original sources (the DSS cutouts are the service's FITS answers, gzipped without change to the data). Each file is pinned by the sha256 in `tools/pack/sources.json` (and `dss2-red-cutouts.json` for the cutouts: the sha256 there is of the decompressed FITS); the packer checks it and refuses a mismatch. The code of the repository is MIT; **the data keeps the licence of its source, listed below.** Not legal advice.", "",
     "**Non-commercial notice.** The ESA star catalogues (Hipparcos, Tycho-2) are CC BY-NC 3.0 IGO and the DSS2 pictures are CC BY-NC-SA 4.0: use for commercial purposes is not allowed. The ESA Gaia all-sky image is CC BY-SA 3.0 IGO (or the ESA Standard Licence); it is kept in tile files of its own, apart from the DSS2 detail tiles, which contain no Gaia pixel (ADR 0016). Credit lines are given with each source.", ""]
by = {}
for r in rows: by.setdefault(r[1], []).append(r)
for s in doc["sources"]:
    if s["id"] not in by: continue
    fs = by[s["id"]]
    L += [f"## {s['name']} (`{s['id']}`)", "", f"- Source: {s['url']}", f"- Licence: {s['license']} ({s['spdx']}) {s.get('license_url','')}",
          f"- Read on: {s.get('retrieved','')}", f"- Terms read: {s.get('terms_read','')}", f"- Credit: {s['attribution']}"]
    if s.get("non_commercial"): L.append("- **Non-commercial use only.**")
    if s.get("cutouts"):
        L.append(f"- Origin of each cutout: {s['service']['url']} (survey {s['service']['survey']}); its URL is in `{s['cutouts']}`.")
        n = [x for x in fs if x[0].startswith("dss2r-")]
        L.append(f"- {len(n)} cutouts, {sum(x[2] for x in n)} bytes in all.")
        fs = [x for x in fs if not x[0].startswith("dss2r-")]
    else:
        for d in s.get("downloads", []): L.append(f"- `{d['file']}` from {d['url']}")
        if sv_ := s.get("service"):
            if sv_.get("file"): L.append(f"- `{sv_['file']}` from {sv_['url']}")
    L += ["", "| file | bytes | sha256 |", "|---|---|---|"] + [f"| {a} | {sz} | {h} |" for a, _, sz, h in fs] + [""]
open(os.path.join(out, doc["mirror"]["readme"]), "w").write("\n".join(L))
with open(os.path.join(out, "SHA256SUMS"), "w") as f:
    for a, _, _, h in sorted(rows): f.write(f"{h}  {a}\n")
PY
echo >&2
echo "staged in $OUT:" >&2
( cd "$OUT" && ls -l | awk 'NR>1 {n++; t+=$5} END {printf "%d files, %.1f MB in all\n", n, t/1e6}' ) >&2
( cd "$OUT" && ls -lS | awk 'NR>1 && NR<8 {printf "  %10d %s\n", $5, $9}' ) >&2
cat <<CMD

# To publish (the owner runs this; it makes a PUBLIC release of third-party data under the licences in the README):
gh release create $TAG --repo $REPO --title "Source files of the data pack ($TAG)" --notes-file "$OUT/README-data-sources.md" "$OUT"/*
# To change an existing release (a refreshed or added file):
gh release upload $TAG --repo $REPO --clobber "$OUT"/*
CMD
