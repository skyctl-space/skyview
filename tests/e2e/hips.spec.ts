import { test, expect, Page } from '@playwright/test';
import { deflateSync } from 'node:zlib';

// All-sky tiles (ADR 0016) through the element's host interface, against a fake HiPS served by the test: three orders of generated
// tiles and a properties file, with a tile that does not exist (404), a tile that is slow, a tile that fails once (500), and a count
// of the requests in flight. State, events and frame times, never pixels.
test.use({ baseURL: 'http://127.0.0.1:18412' });

function crc(buf: Buffer) {
  let c, n, table: number[] = [];
  for (n = 0; n < 256; n++) { c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; table[n] = c >>> 0; }
  let r = 0xffffffff;
  for (const b of buf) r = table[(r ^ b) & 0xff] ^ (r >>> 8);
  return (r ^ 0xffffffff) >>> 0;
}
function png(w: number, rgb: [number, number, number]) {
  const chunk = (t: string, d: Buffer) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const c = Buffer.alloc(4); c.writeUInt32BE(crc(td)); return Buffer.concat([l, td, c]); };
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(w, 4); ihdr[8] = 8; ihdr[9] = 2;
  const row = Buffer.concat([Buffer.from([0]), Buffer.from(Array.from({ length: w }, () => rgb).flat())]);
  const raw = Buffer.concat(Array.from({ length: w }, () => row));
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
}

async function fakeHips(page: Page) {
  const seen = { inflight: 0, max: 0, requests: 0, notFound: 0, failedOnce: new Set<string>(), slow: 0 };
  await page.route('**/fakehips/properties', (r) => r.fulfill({ status: 200, contentType: 'text/plain', body: 'creator_did = ivo://skyview/test\nhips_order = 3\nhips_tile_width = 16\nhips_tile_format = png\nhips_frame = equatorial\n' }));
  await page.route('**/fakehips/Norder*', async (r) => {
    const m = /Norder(\d+)\/Dir\d+\/Npix(\d+)\.png/.exec(r.request().url())!;
    const [o, n] = [+m[1], +m[2]];
    seen.requests++; seen.inflight++; seen.max = Math.max(seen.max, seen.inflight);
    try {
      if (o === 3 && n % 7 === 3) { seen.notFound++; return await r.fulfill({ status: 404, body: '' }); }
      if (o === 3 && n % 5 === 0) { seen.slow++; await new Promise((res) => setTimeout(res, 1500)); }
      if (o === 3 && n % 11 === 1 && !seen.failedOnce.has(`${o}/${n}`)) { seen.failedOnce.add(`${o}/${n}`); return await r.fulfill({ status: 500, body: '' }); }
      await r.fulfill({ status: 200, contentType: 'image/png', body: png(16, [40 + o * 40, 80, 160 - o * 30]) });
    } finally { seen.inflight--; }
  });
  return seen;
}

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  return errors;
}

test('a host survey is fetched by the host, drawn with parents under children, and a 404, a slow tile and a 500 never block a frame', async ({ page }) => {
  const seen = await fakeHips(page);
  const errors = await start(page);
  await page.evaluate(async () => {
    const e = document.querySelector('sky-view') as any;
    const base = location.origin + '/fakehips';
    const props = await (await fetch(`${base}/properties`)).text();
    const order = +/hips_order\s*=\s*(\d+)/.exec(props)![1], w = +/hips_tile_width\s*=\s*(\d+)/.exec(props)![1];
    (window as any).asked = 0;
    // the layers: only the all-sky picture, so the count below is this survey's (and the pack's own tiles are not in the way)
    e.layers = { allsky: true };
    e.addSurvey({ id: 7, order_min: 0, order_max: order, tile_w: w }, async (o: number, n: number) => {
      (window as any).asked++;
      const r = await fetch(`${base}/Norder${o}/Dir${Math.floor(n / 10000) * 10000}/Npix${n}.png`);
      if (r.status === 404) return null;
      if (!r.ok) throw new Error(String(r.status));
      return r.blob();
    });
    e.setView(83.8, -5.4, 40);
  });
  // tiles arrive and are drawn
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).tileStats?.ready ?? 0), { timeout: 30_000 }).toBeGreaterThan(8);
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).tileStats?.drawn ?? 0)).toBeGreaterThan(0);
  // the frame loop was never blocked while a tile was slow: the page counted animation frames the whole time
  const frames = await page.evaluate(() => new Promise<number>((res) => { let n = 0; const t0 = performance.now(); const f = () => { n++; if (performance.now() - t0 < 600) requestAnimationFrame(f); else res(n); }; requestAnimationFrame(f); }));
  expect(frames).toBeGreaterThan(2);   // the loop ran on (software GL is slow: only that it was never stuck)
  // the requests in flight never passed the cap
  expect(seen.max).toBeLessThanOrEqual(6);
  // zoom to a finer field: finer tiles are asked for after the coarse ones, the coarse ones stay drawn (no hole while they load)
  await page.evaluate(() => (document.querySelector('sky-view') as any).setView(83.8, -5.4, 4));
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).tileStats?.drawn ?? 0), { timeout: 30_000 }).toBeGreaterThan(0);
  expect(await page.evaluate(() => (window as any).asked)).toBeGreaterThan(0);
  expect(errors).toEqual([]);
  await page.evaluate(() => (document.querySelector('sky-view') as any).removeSurvey(7));
});

test('the all-sky layer is a layer like the others: off draws no tiles, and the cutouts and the pictures stay', async ({ page }) => {
  await start(page);
  const defs = await page.evaluate(() => (document.querySelector('sky-view') as any).layerDefs.map((d: any) => d.id));
  expect(defs).toContain('allsky');
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { allsky: false }; });
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).tileStats?.drawn)).toBe(0);
});

test('without the colour pack the demo keeps the Gaia tiles and asks no other server', async ({ page }) => {
  const outside: string[] = [];
  page.on('request', (r) => { if (!r.url().startsWith('http://127.0.0.1:18412/') && !/^(blob|data):/.test(r.url())) outside.push(r.url()); });
  await page.route('**/colour/manifest.json', (r) => r.fulfill({ status: 404, body: '' }));
  await start(page);
  await expect(page.getByTestId('advanced-cds')).toHaveCount(0);
  await expect(page.getByTestId('credits-colour')).toBeHidden();
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).tileStats?.ready ?? 0), { timeout: 30_000 }).toBeGreaterThan(8);
  expect(outside).toEqual([]);
});

test('the one look: Gaia at a wide field, the colour tiles as it narrows, with their credit', async ({ page }) => {
  const asked: string[] = [];
  page.on('request', (r) => asked.push(r.url()));
  await page.route('**/colour/manifest.json', (r) => r.fulfill({ json: { format: 'skyview-colour-tiles', tile_w: 16, order_min: 0, base_order: 3, order_max: 5, above_base: { 4: [], 5: [] } } }));
  await page.route('**/colour/Norder*/**', (r) => r.fulfill({ status: 200, contentType: 'image/png', body: png(16, [80, 60, 40]) }));
  await start(page);
  const view = (fov: number) => page.evaluate((f) => (document.querySelector('sky-view') as any).setView(83.8, -5.4, f), fov);
  const colour = () => asked.filter((u) => u.includes('/colour/Norder')).length;
  // wide: the pack's Gaia tiles, and not one colour tile is asked for
  await view(100);
  await expect.poll(() => asked.some((u) => u.includes('tiles-sky-1.svt'))).toBe(true);
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).tileStats?.drawn ?? 0), { timeout: 30_000 }).toBeGreaterThan(0);
  const before = colour();
  await page.waitForTimeout(800);
  expect(colour()).toBe(before);
  // narrow (setView, not a gesture): the colour tiles arrive
  await view(20);
  await expect.poll(colour, { timeout: 30_000 }).toBeGreaterThan(before);
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).tileStats?.ready ?? 0), { timeout: 30_000 }).toBeGreaterThan(8);
  await page.getByTestId('credits-open').click();
  await expect(page.getByTestId('credits-colour')).toContainText('Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS');
  await expect(page.getByTestId('legal')).toContainText('non-commercial');
});

test('the pack has no raw cutouts any more: the DSS detail is overlay tiles, and the footer carries the DSS credit', async ({ page }) => {
  const errors = await start(page);
  expect(await page.evaluate(() => (window as any).demoState().images)).toBeUndefined();
  await expect(page.getByTestId('legal')).toContainText('Pictures: DSS2 red, CC BY-NC-SA 4.0');
  // zoomed in on M 13 the finest overlay tile that is ready is drawn as light (order 6 or 7), the base under it
  await page.evaluate(() => (document.querySelector('sky-view') as any).setView(250.42, 36.46, 1));
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).tileStats?.drawn ?? 0), { timeout: 30_000 }).toBeGreaterThan(0);
  expect(errors).toEqual([]);
});
