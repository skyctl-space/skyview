import { test, expect, Page } from '@playwright/test';
import { open, decode } from './helpers';

// The layer `planet_moons` (docs/layers.md): the moons of the planets around the planet, at their true places for the component's time.
// 2026-12-18T12:00:00Z: Jupiter in Gemini, its four big moons all clear of the disc at a 0.3 degree field (the numbers against NASA/JPL
// Horizons are in crates/skyview-core/tests/moons.rs). The page is examples/index.html, served by scripts/serve.py.
const WHEN = '2026-12-18T12:00:00Z';

async function jupiter(page: Page, fov = 0.3, layers: Record<string, boolean> = { planet_moons: true }) {
  return page.evaluate(async ([when, f, l]) => {
    const el = document.querySelector('sky-view') as any;
    await (customElements.get('sky-view') as any).coordsReady();
    el.removeAttribute('mount'); el.removeAttribute('fov-rect');
    el.layers = { constellation_lines: false, constellation_boundaries: false, constellation_names: false, planets: true, star_labels: false, ...l };
    el.setTime(when);
    const j = el.bodies.find((b: any) => b.name === 'Jupiter');
    el.setView(j.ra_deg, j.dec_deg, f);
    el.wasm.render();
    return { ra: j.ra_deg, dec: j.dec_deg };
  }, [WHEN, fov, layers] as const);
}
const moons = (page: Page) => page.evaluate(() => ((document.querySelector('sky-view') as any).getState().planet_moons ?? []) as number[][]);

test('the layer is on by default, off when switched off, then four moons stand around Jupiter, named, and none at a wide field', async ({ page }) => {
  const errors = await open(page);
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).layers.planet_moons)).toBe(true);
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).layerDefs.find((d: any) => d.id === 'planet_moons').default)).toBe(true);
  await jupiter(page, 0.3, { planet_moons: false });
  expect(await moons(page)).toEqual([]);
  await jupiter(page, 0.3);
  await expect.poll(() => moons(page).then((m) => m.length)).toBe(4);
  const labels = await page.evaluate(() => (document.querySelector('sky-view') as any).getState().labels.map((l: any) => l.text ?? l[0]));
  expect(JSON.stringify(labels)).toContain('Io');
  await jupiter(page, 20);
  expect(await moons(page)).toEqual([]);
  await jupiter(page, 5);
  expect((await moons(page)).length).toBeLessThanOrEqual(1); // the three inner moons are inside the planet's stand-in disc: the layer is nearly silent until they separate
  expect(errors).toEqual([]);
});

test('a tap on a moon selects it: sky-tap carries moon:<key>, info says which planet and how far', async ({ page }) => {
  const errors = await open(page);
  await jupiter(page);
  await expect.poll(() => moons(page).then((m) => m.length)).toBe(4);
  const ganymede = (await moons(page)).find((m) => m[0] === 5_200_004)!;
  const el = page.locator('sky-view');
  await el.evaluate((e) => { (e as any).__taps = []; e.addEventListener('sky-tap', (ev: any) => (e as any).__taps.push(ev.detail)); });
  const b = (await el.boundingBox())!;
  await page.touchscreen.tap(b.x + ganymede[1], b.y + ganymede[2]);
  await expect.poll(() => el.evaluate((e) => (e as any).__taps.length)).toBe(1);
  const tap = await el.evaluate((e) => (e as any).__taps[0]);
  expect(tap.host_id).toBe('moon:ganymede');
  expect(tap.is_body).toBe(false);
  const info = await el.evaluate((e, id) => (e as any).info(id), tap.id);
  expect(info.kind).toBe('moon');
  expect(info.planet).toBe('jupiter');
  expect(info.names).toEqual(['Ganymede']);
  expect(info.separation_arcsec).toBeGreaterThan(100);
  expect(info.separation_arcsec).toBeLessThan(400);
  // the host can ask for it by id, and replace the name
  await el.evaluate((e) => { (e as any).moonNames = { ganymede: 'Ганимед' }; (e as any).selectHostId('moon:ganymede'); (e as any).wasm.render(); });
  expect(await el.evaluate((e) => (e as any).info(5_200_004).names)).toEqual(['Ганимед']);
  expect(errors).toEqual([]);
});

test('the night theme draws the moons in red only', async ({ page }) => {
  const errors = await open(page);
  await jupiter(page);
  await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.theme = 'night'; el.wasm.render(); });
  await expect.poll(() => moons(page).then((m) => m.length)).toBe(4);
  const png = decode(await page.locator('sky-view').screenshot());
  const scale = png.width / (await page.locator('sky-view').boundingBox())!.width;
  let lit = 0, notRed = 0;
  for (const m of await moons(page)) {
    for (let dy = -3; dy <= 3; dy++) for (let dx = -3; dx <= 3; dx++) {
      const i = (Math.round((m[2] + dy) * scale) * png.width + Math.round((m[1] + dx) * scale)) * 4;
      if (png.data[i] > 100) lit++;
      if (png.data[i + 1] > 0 || png.data[i + 2] > 0) notRed++;
    }
  }
  expect(lit).toBeGreaterThan(20);
  expect(notRed).toBe(0);
  expect(errors).toEqual([]);
});

test.describe('the demo preset', () => {
  test.use({ baseURL: 'http://127.0.0.1:18412' });
  test('Layers > Jupiter and its moons: the sky goes quiet, Jupiter is in the middle with four moons, a tap fills the card', async ({ page }, info) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    await page.goto('/index.html');
    await page.waitForFunction(() => document.body.dataset.pack === 'ready');
    await page.evaluate((when) => (document.querySelector('sky-view') as any).setTime(when), WHEN);
    await page.getByTestId('layers-open').click();
    await page.getByTestId('layers-jupiter').click();
    await page.getByRole('button', { name: 'Close' }).click();
    await expect.poll(() => moons(page).then((m) => m.length)).toBe(4);
    // the map grows back when the panel closes: wait until its size is stable and a frame has been drawn at it
    await expect.poll(() => page.evaluate(async () => { const sv = document.querySelector('sky-view')!; const h = sv.getBoundingClientRect().height; for (let i = 0; i < 3; i++) await new Promise((r) => requestAnimationFrame(r)); return sv.getBoundingClientRect().height === h; })).toBe(true);
    const layers = await page.evaluate(() => (document.querySelector('sky-view') as any).layers);
    expect(layers.planet_moons).toBe(true);
    expect(layers.planets).toBe(true);
    expect(layers.constellation_lines).toBe(false);
    expect(layers.grid_equatorial).toBe(false);
    // a tap on Callisto (touch, as on a phone) fills the card with the planet and the distance
    const callisto = (await moons(page)).find((m) => m[0] === 5_200_005)!;
    const b = (await page.locator('sky-view').boundingBox())!;
    await page.touchscreen.tap(b.x + callisto[1], b.y + callisto[2]);
    await expect(page.locator('#c-facts')).toContainText('Moon of a planet');
    await expect(page.locator('#c-facts')).toContainText('Jupiter');
    await expect(page.locator('#c-facts')).toContainText('From the planet');
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/demo-jupiter-${info.project.name}.png` });
    expect(errors).toEqual([]);
  });
});
