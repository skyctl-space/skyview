import { test, expect, Page } from '@playwright/test';
import { open, decode } from './helpers';

// The satellites and comets layers (docs/layers.md, docs/api.md): the host feeds elements, the component places them at its own time.
// The maths is tested in Rust against the published verification set (crates/skyview-core/tests/sgp4.rs); here only the wiring: the
// feeding API and its refusals, the layers' defaults, what is drawn, the labels, the tap, the stale mark and the strict red night.
// The element sets below are synthetic (an ISS-like orbit, an invented comet), never real data.
const SAT = (id: number, name: string, extra: Record<string, unknown> = {}) => ({ OBJECT_NAME: name, NORAD_CAT_ID: id, EPOCH: '2026-12-21T00:00:00.000', MEAN_MOTION: 15.5, ECCENTRICITY: 0.0005, INCLINATION: 51.64, RA_OF_ASC_NODE: 120, ARG_OF_PERICENTER: 60, MEAN_ANOMALY: 10, BSTAR: 0.0001, ...extra });
const COMET = (d: string, name: string, h: number, extra: Record<string, unknown> = {}) => ({ designation: d, name, epoch_jd: 2461395.5, perihelion_jd: 2461400.5, q_au: 1.1, e: 0.98, incl_deg: 40, node_deg: 10, peri_deg: 20, h_mag: h, ...extra });
const SAT_ID = 5_000_000, COMET_ID = 5_100_000;
const T0 = '2026-12-21T04:00:00Z';

async function setup(page: Page) {
  const errors = await open(page);
  await page.evaluate((t0) => { const el = document.querySelector('sky-view') as any; el.setPlace(40, -100); el.setTime(t0); }, T0);
  return errors;
}
/** step the time (a minute at a time) until the first satellite's altitude passes `test`; returns the altitude */
const scan = (page: Page, want: 'above' | 'below') => page.evaluate(async (w) => {
  const el = document.querySelector('sky-view') as any;
  for (let i = 0; i < 3000; i++) {
    const info = el.info(5000000);
    if (info && info.alt_deg !== null && (w === 'above' ? info.alt_deg > 20 : info.alt_deg < -20)) return info.alt_deg;
    el.stepTime(60);
  }
  return null;
}, want);
const drawn = (page: Page) => page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.wasm.render(); return el.getState(); });

test('both layers are off by default and nothing is drawn or known until the host feeds elements', async ({ page }) => {
  const errors = await setup(page);
  const r = await page.evaluate(() => { const el = document.querySelector('sky-view') as any; return { layers: el.layers, defs: el.layerDefs.filter((d: any) => ['satellites', 'comets'].includes(d.id)), info: el.info(5000000), hits: el.search('zarya') }; });
  expect(r.layers.satellites).toBe(false);
  expect(r.layers.comets).toBe(false);
  expect(r.defs.map((d: any) => [d.id, d.default, d.later])).toEqual([['satellites', false, false], ['comets', false, false]]);
  expect(r.info).toBeNull();
  expect(r.hits).toEqual([]);
  const st = await drawn(page);
  expect(st.satellites).toBeUndefined();
  expect(st.comets).toBeUndefined();
  expect(errors).toEqual([]);
});

test('satellites: fed as OMM JSON, placed at the component time, above the horizon by default, named, tappable, with an epoch and a stale mark', async ({ page }) => {
  const errors = await setup(page);
  const report = await page.evaluate((list) => { const el = document.querySelector('sky-view') as any; const r = el.setSatellites(list); el.layers = { satellites: true }; return r; }, [SAT(25544, 'ISS (ZARYA)'), SAT(99001, 'ANON 1', { MEAN_ANOMALY: 200 }), SAT(24208, 'GEO', { MEAN_MOTION: 1.0027, INCLINATION: 0.05 })]);
  expect(report).toEqual({ accepted: 2, skipped_deep_space: 1 });
  // the ISS found above the horizon, then looked at
  const alt = await scan(page, 'above');
  expect(alt).not.toBeNull();
  const info = await page.evaluate(() => { const el = document.querySelector('sky-view') as any; const i = el.info(5000000); el.setView(i.ra_deg, i.dec_deg, 20); return i; });
  expect(info).toMatchObject({ kind: 'satellite', host_id: 'sat:25544', norad_id: 25544, epoch: '2026-12-21T00:00:00Z', stale: false });
  expect(info.range_km).toBeGreaterThan(300);
  expect(info.range_km).toBeLessThan(3500);
  const st = await drawn(page);
  const mine = st.satellites.find((s: number[]) => s[0] === SAT_ID);
  expect(mine, 'the ISS is drawn').toBeTruthy();
  expect(st.labels.some((l: any) => l.id === SAT_ID && l.text === 'ISS (ZARYA)'), 'named stations are labelled').toBe(true);
  // a tap on the marker answers with the host id
  const tapped = await page.evaluate(([x, y]) => new Promise<any>((res) => { const el = document.querySelector('sky-view') as any; el.addEventListener('sky-tap', (e: CustomEvent) => res(e.detail), { once: true }); el.wasm.tap_at(x, y); }), [mine[1], mine[2]]);
  expect(tapped).toMatchObject({ host_id: 'sat:25544', id: SAT_ID });
  // search by name
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).search('zarya', 3).map((h: any) => [h.kind, h.id]))).toEqual([['satellite', SAT_ID]]);
  // only those above the horizon unless asked: the second satellite is on the other side of its orbit at some time
  const both = await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.wasm.render(); const above = el.getState().satellites.length; el.showAllSatellites = true; el.setView(el.info(5000000).ra_deg, el.info(5000000).dec_deg, 170); el.wasm.render(); return { above, flag: el.showAllSatellites, all: el.getState().satellites.length }; });
  expect(both.flag).toBe(true);
  expect(both.all).toBeGreaterThanOrEqual(both.above);
  // stale: 15 days after the epoch the element set is marked; at 3 days it is not
  const stale = await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.setTime('2026-12-24T00:00:00Z'); const a = el.info(5000000); el.setTime('2027-01-05T00:00:00Z'); const b = el.info(5000000); return [a.stale, a.age_days, b.stale]; });
  expect(stale[0]).toBe(false);
  expect(stale[1]).toBeCloseTo(3, 3);
  expect(stale[2]).toBe(true);
  // without a time nothing is placed
  expect(await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.clearTime(); el.wasm.render(); return [el.getState().satellites, el.info(5000000).alt_deg]; })).toEqual([undefined, null]);
  expect(errors).toEqual([]);
});

test('satellites with no place are not placed (they are close: the direction depends on where you stand)', async ({ page }) => {
  await open(page);
  const r = await page.evaluate((list) => { const el = document.querySelector('sky-view') as any; el.setSatellites(list); el.layers = { satellites: true }; el.setTime('2026-12-21T04:00:00Z'); return el.info(5000000); }, [SAT(25544, 'ISS (ZARYA)')]);
  expect(r.alt_deg).toBeNull();
  expect(r.ra_deg).toBeNull();
});

test('comets: elements in, a position, a magnitude estimate and a tail marker out; hyperbolic orbits are skipped and counted', async ({ page }) => {
  const errors = await setup(page);
  const report = await page.evaluate((list) => { const el = document.querySelector('sky-view') as any; const r = el.setComets(list); el.layers = { comets: true }; return r; }, [COMET('C/2026 A1', 'Bright One', 6), COMET('C/2026 B2', 'Faint One', 16), COMET('C/2026 H1', 'Hyperbolic', 6, { e: 1.2 })]);
  expect(report).toEqual({ accepted: 2, skipped_hyperbolic: 1 });
  const info = await page.evaluate(() => { const el = document.querySelector('sky-view') as any; const i = el.info(5100000); el.setView(i.ra_deg, i.dec_deg, 20); return i; });
  expect(info).toMatchObject({ kind: 'comet', host_id: 'comet:C/2026 A1', names: ['Bright One', 'C/2026 A1'], epoch: '2026-12-21T00:00:00Z', stale: false });
  // m = H + 5 log10(delta) + K log10(r), K = 10 by default
  expect(info.mag).toBeCloseTo(6 + 5 * Math.log10(info.delta_au) + 10 * Math.log10(info.r_au), 6);
  const st = await drawn(page);
  expect(st.comets.map((c: number[]) => c[0])).toContain(COMET_ID);
  expect(st.marks.filter((m: any) => m.kind === 'comet').length).toBeGreaterThanOrEqual(2); // the ring and the tail
  expect(st.labels.some((l: any) => l.id === COMET_ID && l.text === 'Bright One')).toBe(true);
  expect(st.labels.some((l: any) => l.id === COMET_ID + 1), 'a magnitude 16 comet is labelled only when selected').toBe(false);
  expect(errors).toEqual([]);
});

test('bad input throws a readable error and the previous elements stay; limits are the documented ones', async ({ page }) => {
  await setup(page);
  const r = await page.evaluate((good) => {
    const el = document.querySelector('sky-view') as any;
    el.setSatellites(good.sats); el.setComets(good.comets);
    const out: Record<string, string> = {};
    const tryIt = (k: string, f: () => void) => { try { f(); out[k] = 'accepted'; } catch (e: any) { out[k] = String(e?.message ?? e); } };
    tryIt('syntax', () => el.setSatellites('{'));
    tryIt('object', () => el.setSatellites({ not: 'an array' }));
    tryIt('missing', () => el.setSatellites([{ NORAD_CAT_ID: 1 }]));
    tryIt('range', () => el.setSatellites([{ ...good.sats[0], ECCENTRICITY: 1.5 }]));
    tryIt('epoch', () => el.setSatellites([{ ...good.sats[0], EPOCH: 'yesterday' }]));
    tryIt('big', () => el.setSatellites('x'.repeat((2 << 20) + 1)));
    tryIt('duplicate', () => el.setSatellites([good.sats[0], good.sats[0]]));
    tryIt('comet range', () => el.setComets([{ ...good.comets[0], q_au: -1 }]));
    tryIt('comet big', () => el.setComets('x'.repeat((1 << 20) + 1)));
    return { out, still: [el.info(5000000)?.host_id, el.info(5100000)?.host_id] };
  }, { sats: [SAT(25544, 'ISS (ZARYA)')], comets: [COMET('C/2026 A1', 'Bright One', 6)] });
  for (const [k, v] of Object.entries(r.out)) expect(v, k).not.toBe('accepted');
  expect(r.out.big).toContain('2097152');
  expect(r.out['comet big']).toContain('1048576');
  expect(r.out.duplicate).toContain('duplicate');
  expect(r.still).toEqual(['sat:25544', 'comet:C/2026 A1']);
});

test('the night theme stays strictly red with satellites and comets drawn', async ({ page }) => {
  await open(page, '/themes.html');
  await page.waitForFunction(() => [...document.querySelectorAll('sky-view')].every((e: any) => e.wasm && e.wasm.star_count() > 0));
  const tile = page.locator('sky-view[data-theme-name="night"]');
  await tile.scrollIntoViewIfNeeded();
  const n = await tile.evaluate(async (el: any, [sat, comet]) => {
    el.setPlace(40, -100); el.setTime('2026-12-21T04:00:00Z');
    el.setSatellites([sat]); el.setComets([comet]);
    el.showAllSatellites = true;
    el.layers = { satellites: true, comets: true, selection: true };
    const c = el.info(5100000); el.setView(c.ra_deg, c.dec_deg, 20);
    el.selectHostId('comet:C/2026 A1');
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    el.wasm.render();
    return el.getState().comets.length;
  }, [SAT(25544, 'ISS (ZARYA)'), COMET('C/2026 A1', 'Bright One', 6)] as const);
  expect(n).toBe(1);
  const img = decode(await tile.screenshot());
  const m = Math.ceil(3 * (img.width / (await tile.boundingBox())!.width));
  let bad = 0, red = 0;
  for (let y = m; y < img.height - m; y++) for (let x = m; x < img.width - m; x++) { const i = (y * img.width + x) * 4; if (img.data[i + 1] !== 0 || img.data[i + 2] !== 0) bad++; if (img.data[i] > 100) red++; }
  expect(red).toBeGreaterThan(20);
  expect(bad).toBe(0);
});

test.describe('the demo', () => {
  test.use({ baseURL: 'http://127.0.0.1:18412' });
  test('loads the person\'s own element files, shows the epoch on the object card and refuses a bad file with a message', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    await page.goto('/index.html');
    await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
    await page.getByRole('tab', { name: 'Display' }).click();
    await expect(page.getByTestId('moving-box')).toBeVisible();
    // no element data is bundled or fetched: the layers have nothing until a file is chosen
    expect(await page.evaluate(() => (document.querySelector('sky-view') as any).info(5000000))).toBeNull();
    await page.getByTestId('sat-file').setInputFiles({ name: 'sats.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify([SAT(25544, 'ISS (ZARYA)'), SAT(24208, 'GEO', { MEAN_MOTION: 1.0027, INCLINATION: 0.05 })])) });
    await expect(page.getByTestId('mv-msg')).toContainText('Loaded 1 satellites');
    await expect(page.getByTestId('mv-msg')).toContainText('1 deep-space orbits');
    expect((await page.evaluate(() => (window as any).demoState().layers)).satellites).toBe(true);
    await page.getByTestId('com-file').setInputFiles({ name: 'comets.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify([COMET('C/2026 A1', 'Bright One', 6)])) });
    await expect(page.getByTestId('mv-msg')).toContainText('Loaded 1 comets');
    // the object card shows the epoch and its age
    await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.setTime('2026-12-21T04:00:00Z'); const i = el.info(5100000); el.setView(i.ra_deg, i.dec_deg, 20); el.wasm.render(); el.wasm.pick_id(5100000); });
    await expect(page.getByTestId('info-card')).toContainText('Elements epoch');
    await expect(page.getByTestId('info-card')).toContainText('2026-12-21T00:00:00Z');
    await expect(page.getByTestId('info-card')).toContainText('Magnitude (estimate)');
    // a bad file: a message, the old data stays
    await page.getByTestId('sat-file').setInputFiles({ name: 'bad.json', mimeType: 'application/json', buffer: Buffer.from('{"nope":1}') });
    await expect(page.getByTestId('mv-msg')).toContainText('Not loaded');
    expect(await page.evaluate(() => (document.querySelector('sky-view') as any).info(5000000)?.host_id)).toBe('sat:25544');
    expect(errors).toEqual([]);
  });
});
