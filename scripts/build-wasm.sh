#!/bin/bash
# Build the release artifact (dist/) and, with TEST=1, the test build (dist-test/) that also contains the CPU raster.
# Run from anywhere:  scripts/build-wasm.sh
set -e
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
OPT=node_modules/binaryen/bin/wasm-opt
build() { # $1 out dir, $2 cargo features, $3 name
  cargo build --release --target wasm32-unknown-unknown -p skyview-wasm $2
  mkdir -p "$1"
  wasm-bindgen --target web --no-typescript --out-dir "$1" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/skyview_wasm.wasm"
  echo "$3 wasm-bindgen output (raw): $(wc -c < "$1/skyview_wasm_bg.wasm")"
  if [ -x "$OPT" ]; then
    "$OPT" -Oz --converge --strip-producers --strip-target-features --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue "$1/skyview_wasm_bg.wasm" -o "$1/skyview_wasm_bg.wasm"
  fi
  for f in skyview_wasm_bg.wasm skyview_wasm.js; do echo "$3 $f raw $(wc -c < "$1/$f") gzip $(gzip -9 -c "$1/$f" | wc -c)"; done
}
build dist "" release
if [ "$TEST" = "1" ]; then build dist-test "--features test-raster" test-raster; fi
# the node (CommonJS) build of the test wasm, for the cross-toolchain hash check
if [ "$TEST" = "1" ]; then wasm-bindgen --target nodejs --no-typescript --out-dir dist-node "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/skyview_wasm.wasm"; fi
