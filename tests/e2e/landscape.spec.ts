import { test, expect, Page } from '@playwright/test';
import { PNG } from 'pngjs';
import { readFileSync } from 'node:fs';

// The landscape layer in the demo: procedural, the two bundled panoramas, and the user's own picture (read in the browser and
// never sent). State export, never pixels; waits for conditions.
test.use({ baseURL: 'http://127.0.0.1:18412' });

const RAD = Math.PI / 180, LAT = 40, LST = 100;
type Land = { choice: string; note: string; loaded: { w: number; h: number; vspan_deg: number } | null; north_offset_deg: number; level_deg: number; opacity: number; pano: unknown };
const land = (page: Page) => page.evaluate(() => (window as any).demoState().landscape as Land);
const drawn = (page: Page) => page.evaluate(() => (document.querySelector('sky-view') as any).getState().landscape as { textured: boolean; triangles: number; ground_triangles: number } | undefined);

async function start(page: Page, on = true) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.landscape !== undefined);
  // the layer is off by default (a tap on the ground selects nothing, which would surprise a first visit): these tests switch it on
  if (on) await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { landscape: true }; });
  return errors;
}
/** look at a direction of the local sky (the site is set to latitude 40 and sidereal time 100 degrees) */
async function look(page: Page, az: number, alt: number, fov: number) {
  const a = az * RAD, h = alt * RAD, p = LAT * RAD;
  const dec = Math.asin(Math.sin(h) * Math.sin(p) + Math.cos(h) * Math.cos(p) * Math.cos(a)) / RAD;
  const H = Math.atan2(-Math.sin(a) * Math.cos(h), Math.sin(h) * Math.cos(p) - Math.cos(h) * Math.sin(p) * Math.cos(a)) / RAD;
  await page.evaluate(([la, lst, ra, de, f]) => { const el = document.querySelector('sky-view') as any; el.setSite(la, lst); el.setView(ra, de, f); }, [LAT, LST, (LST - H + 360) % 360, dec, fov] as const);
}
const openPanel = async (page: Page) => { await page.getByTestId('layers-open').click(); await expect(page.locator('#panel-layers')).toBeVisible(); };
const png = (w: number, h: number) => { const p = new PNG({ width: w, height: h }); for (let i = 0; i < w * h; i++) { p.data[i * 4] = (i * 7) & 255; p.data[i * 4 + 1] = 120; p.data[i * 4 + 2] = 60; p.data[i * 4 + 3] = 255; } return PNG.sync.write(p); };

test('the layer is off by default, and on it shows the procedural ground, which shows below the horizon and not above it', async ({ page }) => {
  const errors = await start(page, false);
  expect(await page.evaluate(() => (window as any).demoState().layers.landscape)).toBe(false);
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { landscape: true }; });
  expect(await page.evaluate(() => (window as any).demoState().layers.landscape)).toBe(true);
  expect((await land(page)).choice).toBe('procedural');
  await look(page, 180, 50, 20); // looking well above the horizon: nothing below it is in view
  await expect.poll(() => drawn(page)).toBeUndefined();
  await look(page, 180, 5, 60);
  await expect.poll(async () => (await drawn(page))?.triangles ?? 0).toBeGreaterThan(10);
  expect((await drawn(page))!.textured).toBe(false);
  expect(errors).toEqual([]);
});

test('both bundled panoramas load with their credit, and the controls turn them', async ({ page }) => {
  const errors = await start(page);
  await openPanel(page);
  const sources = JSON.parse(readFileSync('tools/landscapes/sources.json', 'utf8')).sources;
  expect(sources.length).toBe(2);
  for (const s of sources) {
    await page.getByTestId('landscape-choice').selectOption(s.id);
    await expect.poll(async () => (await land(page)).note).toContain(s.attribution);
    expect((await land(page)).pano).toEqual({ w: 4096, h: 1024, vspan_deg: 90 });
    await look(page, 180, 5, 60);
    await expect.poll(async () => (await drawn(page))?.textured).toBe(true);
  }
  await page.getByTestId('landscape-north').fill('123');
  await expect.poll(async () => (await land(page)).north_offset_deg).toBe(123);
  await page.getByTestId('landscape-level').fill('4.5');
  await expect.poll(async () => (await land(page)).level_deg).toBe(4.5);
  await page.getByTestId('landscape-opacity').fill('0.5');
  await expect.poll(async () => (await land(page)).opacity).toBe(0.5);
  await page.getByTestId('landscape-choice').selectOption('procedural');
  await expect.poll(async () => (await land(page)).pano).toBeNull();
  expect(errors).toEqual([]);
});

test('Credits name every bundled panorama with its licence', async ({ page }) => {
  await start(page);
  await page.getByTestId('credits-open').click();
  const text = (await page.locator('#panel-credits').textContent()) ?? '';
  for (const s of JSON.parse(readFileSync('tools/landscapes/sources.json', 'utf8')).sources) {
    await expect.poll(async () => (await page.locator('#panel-credits').textContent()) ?? '').toContain(s.attribution);
    expect(text.length).toBeGreaterThan(0);
  }
  const t2 = (await page.locator('#panel-credits').textContent()) ?? '';
  expect(t2).toContain('CC0-1.0');
});

test('my own picture: read in the browser, shown, and never sent anywhere', async ({ page }) => {
  await start(page);
  await openPanel(page);
  await page.getByTestId('landscape-choice').selectOption('own');
  const requests: string[] = [];
  page.on('request', (r) => requests.push(`${r.method()} ${r.url()}`));
  await page.getByTestId('landscape-file').setInputFiles({ name: 'my-garden.png', mimeType: 'image/png', buffer: png(1024, 256) });
  await expect.poll(async () => (await land(page)).loaded).toEqual({ w: 1024, h: 256, vspan_deg: 90 });
  expect((await land(page)).note).toContain('stays on this device');
  await look(page, 180, 5, 60);
  await expect.poll(async () => (await drawn(page))?.textured).toBe(true);
  // nothing went over the network because of the file: no request at all since it was chosen, and certainly no upload
  // (the pack's own tile files may still be arriving: they are loaded after the first frame, and are not caused by the file)
  expect(requests.filter((r) => !r.includes('/ping') && !r.includes('/pack/tiles-'))).toEqual([]);
  expect(requests.some((r) => r.startsWith('POST') || r.startsWith('PUT'))).toBe(false);
  // and the page forgets it on the next load
  await page.reload();
  await page.waitForFunction(() => document.body.dataset.pack === 'ready');
  expect((await land(page)).loaded).toBeNull();
});

test('my own picture: too wide, too tall, too big and not a picture are refused with a visible message and change nothing', async ({ page }) => {
  await start(page);
  await openPanel(page);
  await page.getByTestId('landscape-choice').selectOption('own');
  const file = page.getByTestId('landscape-file');
  const note = page.getByTestId('landscape-note');
  await file.setInputFiles({ name: 'wide.png', mimeType: 'image/png', buffer: png(8200, 64) });
  await expect(note).toContainText('8200 x 64');
  await file.setInputFiles({ name: 'square.png', mimeType: 'image/png', buffer: png(200, 200) });
  await expect(note).toContainText('at most as tall as half its width');
  await file.setInputFiles({ name: 'huge.bin', mimeType: 'image/png', buffer: Buffer.alloc(21 * 1024 * 1024, 1) });
  await expect(note).toContainText('20 MB');
  await file.setInputFiles({ name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('hello') });
  await expect(note).toContainText('not a picture');
  expect((await land(page)).loaded).toBeNull();
  expect((await land(page)).pano).toBeNull();
});

test('a tap on the ground selects nothing; the same tap without the landscape selects what is under it', async ({ page }) => {
  await start(page);
  await look(page, 180, -60, 20); // the whole view is far under the horizon
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { mag_limit: 9 }; });
  // the frame of the new view: the whole screen is ground (a full cover of triangles) and says where the view is
  await expect.poll(async () => (await drawn(page))?.triangles ?? 0).toBeGreaterThan(200);
  await expect.poll(async () => (await page.evaluate(() => (document.querySelector('sky-view') as any).getState().objects?.length ?? 0))).toBeGreaterThan(2);
  const target = await page.evaluate(() => { const b = document.querySelector('sky-view')!.getBoundingClientRect(); const os = ((document.querySelector('sky-view') as any).getState().objects as number[][]).filter((o) => o[1] > 20 && o[1] < b.width - 20 && o[2] > 20 && o[2] < b.height - 20); const o = os[0]; return { x: b.left + o[1], y: b.top + o[2] }; });
  await page.evaluate(() => { (window as any).__taps = 0; document.querySelector('sky-view')!.addEventListener('sky-tap', () => { (window as any).__taps++; (window as any).__tapAt = performance.now(); }); });
  await page.mouse.click(target.x, target.y);
  await page.waitForFunction(() => (window as any).__taps >= 1); // the tap was delivered; the demo selects (or not) in the same turn
  await expect.poll(async () => await page.evaluate(() => (window as any).demoState().selected)).toBeNull();
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { landscape: false }; });
  // a second tap soon after the first would be a double tap (a zoom): let the gesture's own window pass
  await page.waitForFunction(() => performance.now() - (window as any).__tapAt > 1200);
  await page.mouse.click(target.x, target.y);
  await expect.poll(async () => await page.evaluate(() => (window as any).demoState().selected)).not.toBeNull();
});
