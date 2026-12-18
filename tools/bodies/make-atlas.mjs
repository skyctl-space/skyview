// Makes crates/skyview-wasm/assets/bodies.webp, the discs of the Moon and the planets: an orthographic view (equator on, full phase; the
// component shades the phase and turns the disc itself) of each equirectangular map in sources.json.
//   node tools/bodies/make-atlas.mjs <folder with the downloaded maps>
// The maps are not in the repository (get them from the `url`s); each is checked against its sha256. Needs Playwright's Chromium.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { chromium } from '@playwright/test';

const dir = process.argv[2];
if (!dir) throw new Error('give the folder with the maps');
const { cell, columns, bodies } = JSON.parse(readFileSync(new URL('./sources.json', import.meta.url)));
const maps = bodies.map((b) => {
  const bytes = readFileSync(`${dir}/${b.file}`);
  if (createHash('sha256').update(bytes).digest('hex') !== b.sha256) throw new Error(`${b.file}: sha256 does not match`);
  return `data:image/jpeg;base64,${bytes.toString('base64')}`;
});
const browser = await chromium.launch();
const page = await browser.newPage();
const url = await page.evaluate(async ({ maps, bodies, cell, columns }) => {
  const out = document.createElement('canvas');
  out.width = cell * columns; out.height = cell * Math.ceil(maps.length / columns);
  const octx = out.getContext('2d');
  for (let k = 0; k < maps.length; k++) {
    const img = await createImageBitmap(await (await fetch(maps[k])).blob());
    // the map shrunk first, so that a disc pixel averages the map and does not pick one point of it
    const w = cell * 4, h = cell * 2, src = new OffscreenCanvas(w, h).getContext('2d');
    src.imageSmoothingQuality = 'high';
    src.drawImage(img, 0, 0, w, h);
    const m = src.getImageData(0, 0, w, h).data;
    const disc = octx.createImageData(cell, cell), r = cell / 2 - 1, n = 3;
    for (let y = 0; y < cell; y++) for (let x = 0; x < cell; x++) {
      let sum = [0, 0, 0], inside = 0;
      for (let i = 0; i < n; i++) for (let j = 0; j < n; j++) {
        const dx = (x + (i + 0.5) / n - cell / 2) / r, dy = (cell / 2 - y - (j + 0.5) / n) / r, rr = dx * dx + dy * dy;
        if (rr > 1) continue;
        const mu = Math.sqrt(1 - rr), lat = Math.asin(dy), lon = Math.atan2(dx, mu);
        // east (the right of the disc) is the right of the map
        const u = Math.min(w - 1, Math.floor((lon / (2 * Math.PI) + 0.5) * w)), v = Math.min(h - 1, Math.floor((0.5 - lat / Math.PI) * h));
        const dark = 1 - bodies[k].limb_darkening * (1 - Math.sqrt(mu));
        for (let c = 0; c < 3; c++) sum[c] += m[(v * w + u) * 4 + c] * dark * bodies[k].gain;
        inside++;
      }
      if (!inside) continue;
      const at = (y * cell + x) * 4;
      for (let c = 0; c < 3; c++) disc.data[at + c] = sum[c] / inside;
      disc.data[at + 3] = (255 * inside) / (n * n);
    }
    octx.putImageData(disc, (k % columns) * cell, Math.floor(k / columns) * cell);
  }
  return out.toDataURL('image/webp', 0.82);
}, { maps, bodies, cell, columns });
await browser.close();
writeFileSync(new URL('../../crates/skyview-wasm/assets/bodies.webp', import.meta.url), Buffer.from(url.split(',')[1], 'base64'));
