#!/bin/bash
# Only when the tile list changes: make the archive of the DSS2 colour tiles, write tools/pack/colour-tiles.json and print the
# command that publishes it (the owner runs it). This is the one step that asks the CDS master (one request at a time).
#   scripts/update-colour-tiles.sh TAG                 e.g. dss2-colour-tiles-2027-01 (never reuse a tag)
#   scripts/update-colour-tiles.sh TAG --from DIR      pack a folder already made by `skyview-packer fetch-colour`, no download
set -euo pipefail
cd "$(dirname "$0")/.."
TAG="${1:?usage: update-colour-tiles.sh TAG [--from DIR]}"
case "$TAG" in dss2-colour-tiles-*) ;; *) echo "the tag is dss2-colour-tiles-..., never v* (that would be a release)" >&2; exit 1;; esac
if [ "${2:-}" = --from ]; then DIR="${3:?--from needs a folder}"
else
  DIR=.cache/skyview-colour
  cargo run --release -p skyview-packer -- fetch-colour --cache .cache/skyview-pack --out "$DIR"
fi
FILE="skyview-$TAG.tar"
mkdir -p .cache/skyview-colour-archive
python3 -I - "$DIR" ".cache/skyview-colour-archive/$FILE" "$TAG" "$FILE" <<'PY'
import hashlib, json, os, sys, tarfile
src, out, tag, name = sys.argv[1:]
m = json.load(open(os.path.join(src, 'manifest.json')))
files = sorted(os.path.relpath(os.path.join(d, f), src) for d, _, fs in os.walk(src) for f in fs)
tiles = [f for f in files if f.endswith('.webp')]
assert len(tiles) == m['tiles'] and all(os.path.getsize(os.path.join(src, f)) for f in tiles), 'the folder is not the whole pack'
assert m['license_file'] in files and 'properties' in files, 'the licence or the properties are missing'
def clean(t):
    t.mtime, t.uid, t.gid, t.uname, t.gname, t.mode = 0, 0, 0, '', '', 0o644
    return t
with tarfile.open(out, 'w', format=tarfile.USTAR_FORMAT) as tar:   # plain tar: the tiles are compressed already
    for f in files:
        with open(os.path.join(src, f), 'rb') as h:
            tar.addfile(clean(tar.gettarinfo(os.path.join(src, f), arcname=f)), h)
sha = lambda p: hashlib.sha256(open(p, 'rb').read()).hexdigest()
json.dump({'tag': tag, 'file': name, 'url': f'https://github.com/skyctl-space/skyview/releases/download/{tag}/{name}',
           'bytes': os.path.getsize(out), 'sha256': sha(out), 'tiles': len(tiles), 'pins_sha256': sha('tools/pack/dss2-color-hips.json'),
           'spdx': m['spdx'], 'non_commercial': True, 'credit': m['credit']}, open('tools/pack/colour-tiles.json', 'w'), indent=2)
open('tools/pack/colour-tiles.json', 'a').write('\n')
PY
cat tools/pack/colour-tiles.json
cat <<MSG

Publish it (a pre-release, so it is never "latest"; this tag starts no workflow), then commit tools/pack/colour-tiles.json:
  gh release create $TAG --repo skyctl-space/skyview --prerelease --target main --title "DSS2 colour tiles ($TAG)" \\
    --notes "DSS2 colour tiles for skyview. NON-COMMERCIAL USE ONLY; do not clone this copy again (take your own from the CDS master). Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS. CC BY-NC-SA 4.0 (the CDS survey also states ODbL-1.0); not covered by the MIT licence of the code. Full text: LICENSE-DATA-sky-DSS2-colour.txt inside." \\
    .cache/skyview-colour-archive/$FILE
MSG
