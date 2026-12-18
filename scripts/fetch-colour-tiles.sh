#!/bin/bash
# Put the DSS2 colour tiles (ADR 0016, addendum) into OUTDIR from the archive on this repository's own release, checked by size and
# sha256 against tools/pack/colour-tiles.json. Builds never ask the CDS. The archive is made by scripts/update-colour-tiles.sh.
#   scripts/fetch-colour-tiles.sh OUTDIR [ARCHIVE_CACHE_DIR]     SKYVIEW_COLOUR_ARCHIVE=<file> uses a local copy of the archive.
# The data are non-commercial and keep their own licence (LICENSE-DATA-sky-DSS2-colour.txt inside).
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="${1:?usage: fetch-colour-tiles.sh OUTDIR [ARCHIVE_CACHE_DIR]}"
CACHE="${2:-.cache/skyview-colour-archive}"
M=tools/pack/colour-tiles.json
get() { node -e 'console.log(JSON.parse(require("fs").readFileSync(process.argv[1]))[process.argv[2]])' "$M" "$1"; }
sha() { node -e 'const h=require("crypto").createHash("sha256");require("fs").createReadStream(process.argv[1]).on("data",d=>h.update(d)).on("end",()=>console.log(h.digest("hex")))' "$1"; }
[ "$(sha tools/pack/dss2-color-hips.json)" = "$(get pins_sha256)" ] || { echo "tools/pack/dss2-color-hips.json changed: the archive is for another tile list (scripts/update-colour-tiles.sh)" >&2; exit 1; }
A="${SKYVIEW_COLOUR_ARCHIVE:-$CACHE/$(get file)}"
if [ ! -f "$A" ] || [ "$(sha "$A")" != "$(get sha256)" ]; then
  [ -z "${SKYVIEW_COLOUR_ARCHIVE:-}" ] || { echo "$A: sha256 differs from $M" >&2; exit 1; }
  mkdir -p "$CACHE"
  curl --fail --location --silent --show-error --retry 3 -o "$A.part" "$(get url)"
  [ "$(sha "$A.part")" = "$(get sha256)" ] || { echo "$(get url): sha256 differs from $M" >&2; rm -f "$A.part"; exit 1; }
  mv "$A.part" "$A"
fi
rm -rf "$OUT"; mkdir -p "$OUT"
tar -xf "$A" -C "$OUT"
echo "colour tiles in $OUT ($(get tiles) tiles)"
