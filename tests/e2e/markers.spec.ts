import { test } from '@playwright/test';
import { expect, open, setView, state, box, decode } from './helpers';

// Target markers (a host's night plan): rings by state, a label drawn as text, a tap that fires sky-marker (and not sky-tap), the red night
// theme, nothing built for an empty list. State and events, not pixels (the CPU raster golden is crates/skyview-render/tests/markers.rs).
const PLAN = [
  { id: 'a', ra_deg: 83.0, dec_deg: -4.0, label: '1', state: 'planned' },
  { id: 'b', ra_deg: 86.0, dec_deg: -4.0, label: '2', state: 'running', selected: true },
  { id: 'c', ra_deg: 83.0, dec_deg: -7.0, label: '3', state: 'done' },
  { id: 'd', ra_deg: 86.0, dec_deg: -7.0, label: '<b>4</b>', state: 'skipped' },
];
const el = (page: any) => page.locator('sky-view').first();

test('markers are drawn by state with a second cue, labelled as text, and an empty list costs nothing', async ({ page }) => {
  const errors = await open(page);
  await setView(page, 84.5, -5.5, 12);
  expect((await state(page)).markers).toBeUndefined();
  await page.evaluate((p) => { (document.querySelector('sky-view') as any).setMarkers(p); }, PLAN);
  await expect.poll(async () => (await state(page)).markers?.length).toBe(4);
  const s = await state(page);
  const kinds = s.marks.map((m: any) => m.kind);
  for (const k of ['target_planned', 'target_running', 'target_done', 'target_skipped', 'target_selected']) expect(kinds).toContain(k);
  // the labels are the host's text, shown as text and never interpreted
  const labels: string[] = await page.evaluate(() => JSON.parse((document.querySelector('sky-view') as any).wasm.labels_json()).map((l: any) => l.text));
  expect(labels).toEqual(expect.arrayContaining(['1', '2', '3', '<b>4</b>']));
  expect(await page.evaluate(() => document.querySelector('sky-view')!.querySelectorAll('b').length)).toBe(0);
  // an empty list takes them all away
  await page.evaluate(() => (document.querySelector('sky-view') as any).setMarkers([]));
  await expect.poll(async () => (await state(page)).markers).toBeUndefined();
  expect(errors).toEqual([]);
});

test('a tap on a marker fires sky-marker with its id and not sky-tap; a tap beside it is an ordinary tap', async ({ page }) => {
  const errors = await open(page);
  await setView(page, 84.5, -5.5, 12);
  await page.evaluate((p) => {
    const e = document.querySelector('sky-view') as any;
    (window as any).got = { marker: [], tap: [] };
    e.addEventListener('sky-marker', (ev: any) => (window as any).got.marker.push(ev.detail));
    e.addEventListener('sky-tap', (ev: any) => (window as any).got.tap.push(ev.detail));
    e.setMarkers(p);
  }, PLAN);
  await expect.poll(async () => (await state(page)).markers?.length).toBe(4);
  const m = (await state(page)).markers; // [idx, x, y, r]
  const b = await box(page);
  await page.mouse.click(b.x + m[2][1], b.y + m[2][2]);
  await expect.poll(() => page.evaluate(() => (window as any).got.marker.length)).toBe(1);
  const got = await page.evaluate(() => (window as any).got);
  expect(got.marker[0]).toMatchObject({ id: 'c', state: 'done', selected: false });
  expect(got.tap).toHaveLength(0);
  // far from every marker the tap is the usual one
  await page.mouse.click(b.x + 8, b.y + 8);
  await expect.poll(() => page.evaluate(() => (window as any).got.tap.length)).toBe(1);
  expect(await page.evaluate(() => (window as any).got.marker.length)).toBe(1);
  expect(errors).toEqual([]);
});

test('a bad list is refused with the marker named and the old one stays', async ({ page }) => {
  await open(page);
  await setView(page, 84.5, -5.5, 12);
  const msg = await page.evaluate((p) => {
    const e = document.querySelector('sky-view') as any;
    e.setMarkers(p);
    try { e.setMarkers([{ id: 'x', ra_deg: 10, dec_deg: 10, state: 'purple' }]); return 'no error'; } catch (x) { return String(x); }
  }, PLAN);
  expect(msg).toContain('marker 0');
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).markers.length)).toBe(4);
});

test('in the night theme the markers are red only (no green or blue light), and the default theme shows other colours', async ({ page }) => {
  await open(page);
  await setView(page, 84.5, -5.5, 12);
  const count = async () => {
    const img = decode(await el(page).screenshot());
    let bad = 0, red = 0;
    for (let i = 0; i < img.data.length; i += 4) { if (img.data[i + 1] !== 0 || img.data[i + 2] !== 0) bad++; if (img.data[i] > 100) red++; }
    return { bad, red };
  };
  await page.evaluate((p) => { const e = document.querySelector('sky-view') as any; e.theme = 'night'; e.setMarkers(p); e.wasm.render(); }, PLAN);
  await expect.poll(async () => (await state(page)).markers?.length).toBe(4);
  const n = await count();
  expect(n.red).toBeGreaterThan(50);
  expect(n.bad).toBe(0);
  await page.evaluate(() => { const e = document.querySelector('sky-view') as any; e.theme = 'default'; e.wasm.render(); });
  expect((await count()).bad).toBeGreaterThan(50);
});
