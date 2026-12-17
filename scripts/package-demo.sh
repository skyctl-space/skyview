#!/bin/bash
# Build the demo as a plain folder that any static web server can serve: index.html, demo.js, demo.css,
# pkg/ (wasm, glue, font) and pack/ (the data pack), all with relative URLs, no server logic. HTTP is enough: no service worker,
# no SharedArrayBuffer.   scripts/package-demo.sh [OUTDIR]   (default: demo-dist). The release wasm must be built first (TEST=1 scripts/build-wasm.sh && scripts/assemble.sh; assemble needs both builds).
set -e
cd "$(dirname "$0")/.."
OUT="${1:-demo-dist}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
CACHE="${SKYVIEW_PACK_CACHE:-.cache/skyview-pack}"
COLOUR="${SKYVIEW_COLOUR_CACHE:-.cache/skyview-colour}"   # the DSS2 colour pack, only with SKYVIEW_COLOUR=1 (ADR 0016, addendum)
CUTOUTS="${SKYVIEW_CUTOUTS:-.cache/skyview-dss}"   # the DSS2 red cutouts (slow to fetch once: one polite request at a time)
[ -f examples/pkg/skyview_wasm_bg.wasm ] || { TEST=1 scripts/build-wasm.sh && scripts/assemble.sh; }
cargo build --release -p skyview-packer
"$CARGO_TARGET_DIR/release/skyview-packer" fetch --cache "$CACHE"
# with the colour pack the Gaia tiles go without the DSS2 red detail (the colour tiles are the detail), so no cutout is needed
DETAIL=""
if [ "${SKYVIEW_COLOUR:-}" = 1 ]; then DETAIL="--no-detail"; else "$CARGO_TARGET_DIR/release/skyview-packer" fetch-images --cache "$CACHE" --cutouts "$CUTOUTS"; fi
"$CARGO_TARGET_DIR/release/skyview-packer" fetch-gaia --cache "$CACHE"
# the colour tiles come from the CDS master, one request at a time (slow the first time; kept, converted to WebP, in the cache)
if [ "${SKYVIEW_COLOUR:-}" = 1 ]; then "$CARGO_TARGET_DIR/release/skyview-packer" fetch-colour --cache "$CACHE" --out "$COLOUR"; fi
rm -rf "$OUT"; mkdir -p "$OUT/pkg"
"$CARGO_TARGET_DIR/release/skyview-packer" build --cache "$CACHE" --cutouts "$CUTOUTS" --out "$OUT/pack" --allow-non-commercial --no-images --tiles $DETAIL > /dev/null
cp examples/pkg/skyview_wasm_bg.wasm examples/pkg/skyview_wasm.js examples/pkg/sky-view.js examples/pkg/DejaVuSansMono.ttf examples/pkg/DejaVu-LICENSE.txt "$OUT/pkg/"
cp LICENSE THIRD_PARTY_LICENSES.md "$OUT/"
cp demo/index.html demo/demo.css "$OUT/"
# without the colour pack the page is told so by a small file, so it asks for nothing that is not there
if [ "${SKYVIEW_COLOUR:-}" = 1 ]; then cp -R "$COLOUR" "$OUT/colour"; else mkdir -p "$OUT/colour"; echo '{"format":"none"}' > "$OUT/colour/manifest.json"; fi
mkdir -p "$OUT/brand"; cp demo/brand/*.svg "$OUT/brand/"
mkdir -p "$OUT/landscapes"
cp demo/landscapes/*.webp demo/landscapes/LICENSE-DATA-landscapes-PolyHaven.txt tools/landscapes/sources.json "$OUT/landscapes/"
node_modules/.bin/tsc --noEmit --strict --skipLibCheck --target es2020 --module esnext --moduleResolution bundler --lib es2020,dom demo/src/main.ts
node_modules/.bin/tsc --noEmit --strict --skipLibCheck --target es2020 --module esnext --moduleResolution bundler --lib es2020,dom tests/types/*.ts   # the declared types themselves
node_modules/.bin/esbuild demo/src/main.ts --bundle --minify --format=esm --target=es2020 --external:../../examples/pkg/sky-view.js --outfile="$OUT/demo.js"
sed -i.bak 's#\.\./\.\./examples/pkg/sky-view\.js#./pkg/sky-view.js#g' "$OUT/demo.js" && rm "$OUT/demo.js.bak"
echo "demo folder $OUT: $(du -sk "$OUT" | cut -f1) KB total; demo.js raw $(wc -c < "$OUT/demo.js") gzip $(gzip -9 -c "$OUT/demo.js" | wc -c); wasm gzip $(gzip -9 -c "$OUT/pkg/skyview_wasm_bg.wasm" | wc -c); pack $(du -sk "$OUT/pack" | cut -f1) KB$([ "${SKYVIEW_COLOUR:-}" = 1 ] && echo "; colour $(du -sk "$OUT/colour" | cut -f1) KB")"
