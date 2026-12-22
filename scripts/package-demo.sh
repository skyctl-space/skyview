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
"$CARGO_TARGET_DIR/release/skyview-packer" fetch-images --cache "$CACHE" --cutouts "$CUTOUTS"
"$CARGO_TARGET_DIR/release/skyview-packer" fetch-gaia --cache "$CACHE"
# the colour tiles come from this repository's own release archive, checked by sha256 (no CDS request)
if [ "${SKYVIEW_COLOUR:-}" = 1 ]; then scripts/fetch-colour-tiles.sh "$COLOUR"; fi
rm -rf "$OUT"; mkdir -p "$OUT/pkg"
"$CARGO_TARGET_DIR/release/skyview-packer" build --cache "$CACHE" --cutouts "$CUTOUTS" --out "$OUT/pack" --allow-non-commercial --no-images --tiles > /dev/null
# hosts pin the files at <demo>/pack/ by sha256 (SkyCtl's package build downloads them): a deploy must not change them by accident.
# A pack that is meant to change goes to a new path, or tools/pack/published-pack.sha256 is changed together with the hosts' pins.
node -e 'const fs=require("fs"),h=require("crypto").createHash("sha256").update(fs.readFileSync(process.argv[1])).digest("hex"),w=fs.readFileSync("tools/pack/published-pack.sha256","utf8").trim();if(h!==w){console.error("pack/manifest.json is "+h+", the published pack is "+w);process.exit(1)}' "$OUT/pack/manifest.json"
# the optional deep star pack (docs/deep-stars.md), served at pack-deep/ and read by the page when the field gets narrow
"$CARGO_TARGET_DIR/release/skyview-packer" build-deep --cache "$CACHE" --out "$OUT/pack-deep" --allow-non-commercial > /dev/null
# the index a host ships (tools/pack/pack-index.json, docs/pack-index.md) must list exactly this manifest
"$CARGO_TARGET_DIR/release/skyview-packer" index-check --pack "$OUT/pack"
cp examples/pkg/skyview_wasm_bg.wasm examples/pkg/skyview_wasm.js examples/pkg/sky-view.js examples/pkg/DejaVuSansMono.ttf examples/pkg/DejaVu-LICENSE.txt examples/pkg/bodies.webp "$OUT/pkg/"
cp LICENSE THIRD_PARTY_LICENSES.md "$OUT/"
cp demo/index.html demo/demo.css "$OUT/"
# without the colour pack the page is told so by a small file, so it asks for nothing that is not there
# With the colour tiles the page reads a second pack without the DSS2 red detail (the tiles are the detail), at a path of its own.
if [ "${SKYVIEW_COLOUR:-}" = 1 ]; then
  cp -R "$COLOUR" "$OUT/colour"
  SUB="pack/$(node -p 'require(require("path").resolve(process.argv[1])).pack_version' "$OUT/pack/manifest.json")-nodetail"
  "$CARGO_TARGET_DIR/release/skyview-packer" build --cache "$CACHE" --cutouts "$CUTOUTS" --out "$OUT/$SUB" --allow-non-commercial --no-images --tiles --no-detail > /dev/null
  node -e 'const fs=require("fs"),f=process.argv[1],m=JSON.parse(fs.readFileSync(f));m.pack_base=process.argv[2]+"/";fs.writeFileSync(f,JSON.stringify(m))' "$OUT/colour/manifest.json" "$SUB"
else mkdir -p "$OUT/colour"; echo '{"format":"none"}' > "$OUT/colour/manifest.json"; fi
mkdir -p "$OUT/brand"; cp demo/brand/*.svg "$OUT/brand/"
mkdir -p "$OUT/landscapes"
cp demo/landscapes/*.webp demo/landscapes/LICENSE-DATA-landscapes-PolyHaven.txt tools/landscapes/sources.json "$OUT/landscapes/"
node_modules/.bin/tsc --noEmit --strict --skipLibCheck --target es2020 --module esnext --moduleResolution bundler --lib es2020,dom demo/src/main.ts
node_modules/.bin/tsc --noEmit --strict --skipLibCheck --target es2020 --module esnext --moduleResolution bundler --lib es2020,dom tests/types/*.ts   # the declared types themselves
node_modules/.bin/esbuild demo/src/main.ts --bundle --minify --format=esm --target=es2020 --external:../../examples/pkg/sky-view.js --outfile="$OUT/demo.js"
sed -i.bak 's#\.\./\.\./examples/pkg/sky-view\.js#./pkg/sky-view.js#g' "$OUT/demo.js" && rm "$OUT/demo.js.bak"
node scripts/hash-demo-files.mjs "$OUT"   # hash-named code files and an integrity on the entry script (security review F17)
echo "demo folder $OUT: $(du -sk "$OUT" | cut -f1) KB total; demo.js raw $(wc -c < "$OUT"/demo.*.js) gzip $(gzip -9 -c "$OUT"/demo.*.js | wc -c); wasm gzip $(gzip -9 -c "$OUT"/pkg/skyview_wasm_bg.*.wasm | wc -c); pack $(du -sk "$OUT/pack" | cut -f1) KB$([ "${SKYVIEW_COLOUR:-}" = 1 ] && echo "; colour $(du -sk "$OUT/colour" | cut -f1) KB")"
