// Cross-toolchain check: the CPU raster compiled to wasm32 (run by node's V8) must give the same pixels as the native build.
const w = require('../dist-node/skyview_wasm.js');
console.log('WASM default', w.cpu_pixel_hash('default'));
console.log('WASM night', w.cpu_pixel_hash('night'));
