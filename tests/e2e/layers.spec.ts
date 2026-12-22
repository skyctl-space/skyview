import { test, expect, Page } from '@playwright/test';

// The layer switches of the demo: the state export (`window.demoState().layers`, the element's `layers` and its draw-list JSON),
// not pixels. Layer ids are a contract (docs/layers.md).
test.use({ baseURL: 'http://127.0.0.1:18412' });

type Defs = { id: string; default: boolean; group: string; later: boolean }[];
const layers = (page: Page) => page.evaluate(() => (window as any).demoState().layers as Record<string, boolean | number | null>);
const drawn = (page: Page) => page.evaluate(() => (document.querySelector('sky-view') as any).getState());
const defs = (page: Page) => page.evaluate(() => (document.querySelector('sky-view') as any).layerDefs as Defs);
const sw = (page: Page, id: string) => page.locator(`#l-groups input[data-layer="${id}"]`);

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  return errors;
}
async function openPanel(page: Page) {
  await page.getByTestId('layers-open').click();
  await expect(page.locator('#panel-layers')).toBeVisible();
}
/** a wide view, so lines that are far from Orion are in it; waits for the draw list to follow */
async function wide(page: Page) {
  // the meridian needs a site (it draws nothing until the host gives one: docs/layers.md)
  await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.setSite(40, 100); el.setView(84, 0, 120); });
}

test('the catalogue: every layer has a stable id, a default and a group, and the state holds all of them', async ({ page }) => {
  const errors = await start(page);
  const d = await defs(page);
  const st = await layers(page);
  for (const x of d) expect(st, x.id).toHaveProperty(x.id);
  expect(d.map((x) => x.id)).toEqual(expect.arrayContaining(['allsky', 'stars', 'star_labels', 'constellation_lines', 'constellation_names', 'constellation_boundaries', 'deep_sky_objects', 'deep_sky_labels', 'planets', 'satellites', 'comets', 'milky_way', 'meridian', 'equator', 'ecliptic', 'grid_equatorial', 'grid_altaz', 'horizon', 'horizon_fill', 'cardinals', 'fov', 'fov_compass', 'mount_crosshair', 'selection']));
  expect(st.mag_limit).toBeNull();
  expect(errors).toEqual([]);
});

test('the panel: opens from the header button, groups the switches, every switch has a name, targets are 44 px, the page does not scroll', async ({ page }) => {
  await start(page);
  await openPanel(page);
  await expect(page.getByTestId('layers-open')).toHaveAttribute('aria-expanded', 'true');
  for (const g of ['Sky', 'Lines', 'Overlays']) await expect(page.locator(`#l-groups [role=group][aria-label="${g}"]`)).toBeVisible();
  const boxes = page.locator('#l-groups label.sw');
  const n = await boxes.count();
  expect(n).toBe((await defs(page)).filter((d) => !(d as any).deprecated).length);   // a deprecated id (milky_way) has no switch
  for (let i = 0; i < n; i++) {
    const b = (await boxes.nth(i).boundingBox())!;
    expect(b.height, `switch ${i} is a 44 px target`).toBeGreaterThanOrEqual(43.5);
  }
  for (const c of await page.locator('#l-groups input[data-layer]').all()) expect(await c.getAttribute('aria-label')).toBeTruthy();
  const over = await page.evaluate(() => ({ h: document.documentElement.scrollHeight - innerHeight, w: document.documentElement.scrollWidth - innerWidth }));
  expect(over.h).toBeLessThanOrEqual(0); expect(over.w).toBeLessThanOrEqual(0);
  await page.keyboard.press('Escape');
  await expect(page.locator('#panel-layers')).toBeHidden();
});

test('Sky group: stars, constellations, objects, labels switch the drawing and the state', async ({ page }) => {
  await start(page);
  await openPanel(page);
  const n = async (k: string) => ((await drawn(page))[k] as unknown[]).length;
  expect(await n('stars')).toBeGreaterThan(0);
  await sw(page, 'stars').uncheck();
  expect((await layers(page)).stars).toBe(false);
  await expect.poll(() => n('stars')).toBe(0);
  await sw(page, 'stars').check();
  await expect.poll(() => n('stars')).toBeGreaterThan(0);
  expect(await n('lines')).toBeGreaterThan(0);
  await sw(page, 'constellation_lines').uncheck();
  await expect.poll(() => n('lines')).toBe(0);
  await sw(page, 'star_labels').uncheck();
  await sw(page, 'deep_sky_labels').uncheck();
  await sw(page, 'constellation_names').uncheck();
  await expect.poll(() => n('labels')).toBe(0);
  await sw(page, 'planets').uncheck();
  expect((await layers(page)).planets).toBe(false);
  // satellites and comets draw what the host feeds (tests/e2e/moving.spec.ts); they are off by default and no longer "later"
  for (const id of ['satellites', 'comets']) { await expect(sw(page, id)).toBeEnabled(); expect((await defs(page)).find((x) => x.id === id)!.later).toBe(false); }
  // `milky_way` is deprecated: not offered to a person, but still an id that follows allsky (ADR 0010)
  await expect(sw(page, 'milky_way')).toHaveCount(0);
  // the all-sky pictures are in the pack: the switch works and is on (the raw cutouts layer is gone from the demo, ADR 0016)
  await expect(sw(page, 'allsky')).toBeEnabled();
  await expect(sw(page, 'allsky')).toBeChecked();
});

test('Lines group: equator, ecliptic, meridian, grids, horizon and ground draw when switched on', async ({ page }) => {
  await start(page);
  await wide(page);
  await openPanel(page);
  const pieces = async (k: string) => ((await drawn(page))[k] as number | undefined) ?? 0;
  for (const [id, key] of [['equator', 'equator_pieces'], ['ecliptic', 'ecliptic_pieces'], ['meridian', 'meridian_pieces'], ['grid_altaz', 'altaz_pieces'], ['grid_equatorial', 'grid_pieces']] as const) {
    // ecliptic and meridian are on by default (since 2026-12-18): switch them off first, so each is seen going from off to on
    if (await sw(page, id).isChecked()) await sw(page, id).uncheck();
    await expect.poll(() => pieces(key), { message: `${id} is off` }).toBe(0);
    await sw(page, id).check();
    expect((await layers(page))[id]).toBe(true);
    await expect.poll(() => pieces(key), { message: id }).toBeGreaterThan(0);
    await sw(page, id).uncheck();
    await expect.poll(() => pieces(key), { message: `${id} off again` }).toBe(0);
  }
  await expect.poll(() => pieces('horizon_pieces')).toBeGreaterThan(0);
  await sw(page, 'horizon').uncheck();
  await expect.poll(() => pieces('horizon_pieces')).toBe(0);
  await sw(page, 'cardinals').check();
  await sw(page, 'horizon_fill').check();
  expect(await layers(page)).toMatchObject({ cardinals: true, horizon_fill: true });
});

test('Overlays group: field of view, compass, crosshair and selection', async ({ page }) => {
  await start(page);
  await openPanel(page);
  expect((await drawn(page)).fov.length).toBeGreaterThan(0);
  expect((await drawn(page)).crosshair).not.toBeNull();
  await sw(page, 'fov').uncheck();
  await sw(page, 'mount_crosshair').uncheck();
  await expect.poll(async () => (await drawn(page)).fov.length).toBe(0);
  await expect.poll(async () => (await drawn(page)).crosshair).toBeNull();
  await sw(page, 'fov').check();
  await sw(page, 'fov_compass').check();
  await expect.poll(async () => (await drawn(page)).compass).not.toBeUndefined();
  await sw(page, 'fov_compass').uncheck();
  await expect.poll(async () => (await drawn(page)).compass).toBeUndefined();
  // selection: select an object, then hide the ring
  await page.evaluate(() => { const s = document.querySelector('sky-view') as any; const h = s.search('M42', 1)[0]; s.setView(h.ra_deg, h.dec_deg, 3); s.setAttribute('selected', String(h.id)); });
  await expect.poll(async () => (await drawn(page)).selection).not.toBeNull();
  await sw(page, 'selection').uncheck();
  await expect.poll(async () => (await drawn(page)).selection).toBeNull();
});

test('presets: All on switches every available layer on, Defaults restores the defaults', async ({ page }) => {
  await start(page);
  await openPanel(page);
  const d = await defs(page);
  await page.getByTestId('layers-all').click();
  const all = await layers(page);
  for (const x of d.filter((y) => !y.later)) expect(all[x.id], x.id).toBe(true);
  for (const x of d.filter((y) => y.later)) expect(all[x.id], `${x.id} has nothing to draw`).toBe(x.default);
  await page.getByTestId('layers-defaults').click();
  const back = await layers(page);
  // Reset to defaults is the demo's defaults: the component's, plus the ground, the meridian and the RA/Dec grid
  for (const x of d) expect(back[x.id], x.id).toBe(['landscape', 'meridian', 'grid_equatorial'].includes(x.id) ? true : x.default);
});

test('the star limit: automatic by default, a level when set, null again with the checkbox', async ({ page }) => {
  await start(page);
  await openPanel(page);
  expect((await layers(page)).mag_limit).toBeNull();
  const n = async () => ((await drawn(page)).stars as unknown[]).length;
  const auto = await n();
  await page.getByTestId('mag-auto').uncheck();
  await page.getByTestId('mag-limit').fill('4');
  await expect.poll(async () => (await layers(page)).mag_limit).toBe(4);
  await expect.poll(n).toBeLessThan(auto);
  await page.getByTestId('mag-auto').check();
  await expect.poll(async () => (await layers(page)).mag_limit).toBeNull();
});

test('the choice is remembered across reloads (by the demo, not the component), and an unknown id is ignored', async ({ page }) => {
  await start(page);
  await openPanel(page);
  await sw(page, 'constellation_boundaries').check();
  await sw(page, 'stars').uncheck();
  await page.reload();
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  expect(await layers(page)).toMatchObject({ constellation_boundaries: true, stars: false });
  await openPanel(page);
  await expect(sw(page, 'stars')).not.toBeChecked();
  // forward compatibility: a layer id this build does not know is ignored, not an error
  const r = await page.evaluate(() => { const s = document.querySelector('sky-view') as any; s.layers = { a_layer_from_the_future: true, meridian: true }; return s.layers; });
  expect(r).not.toHaveProperty('a_layer_from_the_future');
  expect(r.meridian).toBe(true);
  // the component itself stores nothing: only the demo's own keys exist (the layers and the picture controls)
  expect((await page.evaluate(() => Object.keys(localStorage))).sort()).toEqual(['skyview-demo-layers']);
});

test('keyboard: the switches are reachable with Tab and toggle with Space', async ({ page }) => {
  await start(page);
  await openPanel(page);
  await sw(page, 'stars').focus();
  await page.keyboard.press('Space');
  expect((await layers(page)).stars).toBe(false);
  await page.keyboard.press('Space');
  expect((await layers(page)).stars).toBe(true);
});

test('framing: four layer ids hide the selection ring and everything of the mount, in one assignment, and bring them back', async ({ page }) => {
  await start(page);
  await page.evaluate(() => { const s = document.querySelector('sky-view') as any; const h = s.search('M42', 1)[0]; s.setView(h.ra_deg, h.dec_deg, 3); s.setAttribute('selected', String(h.id)); s.layers = { fov_compass: true }; });
  await expect.poll(async () => { const d = await drawn(page); return [d.selection !== null, d.crosshair !== null, d.fov.length > 0, d.compass !== undefined]; }).toEqual([true, true, true, true]);
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { selection: false, mount_crosshair: false, fov: false, fov_compass: false }; });
  await expect.poll(async () => { const d = await drawn(page); return [d.selection, d.crosshair, d.fov.length, d.compass]; }).toEqual([null, null, 0, undefined]);
  // the selection itself is untouched: only its ring is hidden
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).getAttribute('selected'))).not.toBeNull();
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { selection: true, mount_crosshair: true, fov: true }; });
  await expect.poll(async () => { const d = await drawn(page); return [d.selection !== null, d.crosshair !== null, d.fov.length > 0]; }).toEqual([true, true, true]);
});

test('milky_way is deprecated and is allsky under another name: both read and write the same', async ({ page }) => {
  await start(page);
  const both = () => page.evaluate(() => { const l = (document.querySelector('sky-view') as any).layers; return [l.milky_way, l.allsky]; });
  expect(await both()).toEqual([true, true]);
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { milky_way: false }; });
  expect(await both()).toEqual([false, false]);
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { allsky: true }; });
  expect(await both()).toEqual([true, true]);
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).layerDefs.find((d: any) => d.id === 'milky_way').deprecated)).toBe(true);
});

test('star density: star_offset shifts the automatic limit, 0 by default', async ({ page }) => {
  await start(page);
  expect((await layers(page)).star_offset).toBe(0);
  const n = async () => ((await drawn(page)).stars as unknown[]).length;
  const standard = await n();
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { star_offset: -1 }; });
  await expect.poll(async () => (await layers(page)).star_offset).toBe(-1);
  await expect.poll(n).toBeLessThan(standard);
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { star_offset: 1 }; });
  await expect.poll(n).toBeGreaterThan(standard);
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { star_offset: 99 }; });
  await expect.poll(async () => (await layers(page)).star_offset).toBe(3);
});

test('imagery_fade: off by default, set as a field range, a bad range means none, removable with null', async ({ page }) => {
  await start(page);
  expect((await layers(page)).imagery_fade).toBeNull();
  const set = (v: unknown) => page.evaluate((v) => { (document.querySelector('sky-view') as any).layers = { imagery_fade: v }; }, v);
  await set({ from_deg: 90, to_deg: 40 });
  expect((await layers(page)).imagery_fade).toEqual({ from_deg: 90, to_deg: 40 });
  await set({ from_deg: 40, to_deg: 90 });   // backwards: no fade
  expect((await layers(page)).imagery_fade).toBeNull();
  await set({ from_deg: 90, to_deg: 40 });
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { stars: true }; });   // another layer change leaves it
  expect((await layers(page)).imagery_fade).toEqual({ from_deg: 90, to_deg: 40 });
  await set(null);
  expect((await layers(page)).imagery_fade).toBeNull();
});
