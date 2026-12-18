#!/bin/bash
# Assemble the publishable package (examples/pkg/) from the wasm build + the JS wrapper + the font, and a manifest with sha256.
# The test package (examples/pkg-test/, with the CPU raster) is only for the test suite and is never released.
set -e
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
FONT=crates/skyview-render/assets/DejaVuSansMono.ttf
BODIES=crates/skyview-wasm/assets/bodies.webp
rm -rf examples/pkg examples/pkg-test
mkdir -p examples/pkg examples/pkg-test
cp dist/skyview_wasm_bg.wasm dist/skyview_wasm.js crates/skyview-wasm/js/sky-view.js crates/skyview-wasm/js/sky-view.d.ts "$FONT" "$BODIES" examples/pkg/
# the licences ship with the package: the font has its own
cp crates/skyview-render/assets/DejaVu-LICENSE.txt LICENSE THIRD_PARTY_LICENSES.md examples/pkg/
cp dist-test/skyview_wasm_bg.wasm dist-test/skyview_wasm.js crates/skyview-wasm/js/sky-view.js "$FONT" "$BODIES" examples/pkg-test/
if command -v sha256sum >/dev/null; then SUM=sha256sum; else SUM="shasum -a 256"; fi
(cd examples/pkg && $SUM skyview_wasm_bg.wasm skyview_wasm.js sky-view.js sky-view.d.ts bodies.webp DejaVuSansMono.ttf DejaVu-LICENSE.txt LICENSE THIRD_PARTY_LICENSES.md > SHA256SUMS && cat SHA256SUMS)
echo '{"type":"commonjs"}' > dist-node/package.json
