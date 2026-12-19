import { test, expect, Page } from '@playwright/test';
import { readFileSync } from 'node:fs';

// The packaged demo (real pack: figures, boundaries, names, OpenNGC; synthetic star field). Tests read the page's state export
// and the element's own state, never pixels, and wait for conditions.
test.use({ baseURL: 'http://127.0.0.1:18412' });

type DemoState = { selected: { id: number; name: string; kind: string; ra: number; dec: number } | null; mount: { ra: number; dec: number }; goto: { ra: number; dec: number } | null; tab: string | null; theme: string; online: boolean; fov: number; view: { ra_deg: number; dec_deg: number; fov_deg: number } | null; pack: { synthetic: boolean; stars: number; objects: number } | null; sky: { theme: string } };
const demo = (page: Page) => page.evaluate(() => (window as any).demoState() as DemoState);

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' || document.body.dataset.pack === 'error');
  expect(await page.evaluate(() => document.body.dataset.pack)).toBe('ready');
  return errors;
}
/** the map shrinks above an open panel: wait until its size is stable and a frame has been drawn at it. Three animation frames: the frame
 * loop renders anything changed, a ResizeObserver runs after the callbacks of its frame, and the next frame draws at the new size. Do not
 * wait for `needs_render() === false` here: the offline tiles stream in after the first frame and mark the picture dirty again and again,
 * for longer than any time limit on a slow software GPU. */
const settled = (page: Page) => expect.poll(() => page.evaluate(async () => { const sv = document.querySelector('sky-view')!; const h = sv.getBoundingClientRect().height; for (let i = 0; i < 3; i++) await new Promise((r) => requestAnimationFrame(r)); return sv.getBoundingClientRect().height === h; }), { timeout: 30_000 }).toBe(true); // a frame can take seconds on a loaded software GPU: wait for the condition, not for a time
const search = async (page: Page, q: string) => { await page.fill('#q', q); await page.locator('#results button').first().waitFor(); };

test('the pack loads (a real sky, no synthetic label), the footer says the data licence, and the page does not scroll', async ({ page }) => {
  const errors = await start(page);
  await expect(page.locator('#notice')).toBeHidden();
  const s = await demo(page);
  expect(s.pack!.synthetic).toBe(false);
  expect(s.pack!.stars).toBeGreaterThan(100000);
  expect(s.pack!.objects).toBeGreaterThan(10000);
  await expect(page.getByTestId('legal')).toHaveText('Code: MIT. Star data: ESA, CC BY-NC 3.0 IGO. Pictures: DSS2 red, CC BY-NC-SA 4.0: non-commercial use; see Credits');
  const sc = await page.evaluate(() => ({ h: document.documentElement.scrollHeight - innerHeight, w: document.documentElement.scrollWidth - innerWidth }));
  expect(sc.h).toBeLessThanOrEqual(0); expect(sc.w).toBeLessThanOrEqual(0);
  expect(errors).toEqual([]);
});

test('Credits: the panel opens from the footer and names every source of sources.json, with its licence', async ({ page }) => {
  await start(page);
  await page.getByTestId('credits-open').click();
  const panel = page.locator('#panel-credits');
  await expect(panel).toBeVisible();
  const text = (await panel.textContent()) ?? '';
  const doc = JSON.parse(readFileSync('tools/pack/sources.json', 'utf8'));
  // the synthetic placeholder is not part of the shipped pack; every other source must be named, with its credit line and licence id
  for (const src of doc.sources.filter((x: any) => !x.synthetic)) {
    expect(text, `credits name ${src.id}`).toContain(src.attribution);
    expect(text, `credits give the licence of ${src.id}`).toContain(src.spdx);
  }
  expect(text).toContain('The skyview code is MIT.');
  expect(text).toContain('ESA CC BY-NC 3.0 IGO');
  // the pictures' source is in sources.json, so it must be in the Credits with its credit line and its licence text file
  expect(doc.sources.some((x: any) => x.id === 'dss2-red')).toBe(true);
  expect(text).toContain('Digitized Sky Survey (DSS2 red), STScI/NASA');
  expect(text).toContain('LICENSE-DATA-images-DSS2.txt');
  await page.click('#cr-close');
  await expect(panel).toBeHidden();
});

test('search: M13 centres the object and shows its card; NGC 224 finds M 31; Vega is a star', async ({ page }) => {
  await start(page);
  await search(page, 'M13');
  await page.keyboard.press('Enter');
  await expect(page.locator('#c-name')).toHaveText('M 13');
  const s = await demo(page);
  expect(s.selected!.kind).toBe('object');
  expect(s.sky).toBeTruthy();
  await expect.poll(async () => { const st = (await demo(page)).view; if (!st) return false; return Math.abs(st.ra_deg - 250.42) < 0.2 && Math.abs(st.dec_deg - 36.46) < 0.2; }).toBe(true);
  await expect(page.locator('#c-facts')).toContainText('Globular cluster');
  await search(page, 'NGC 224');
  await expect(page.locator('#results button').first()).toContainText('M 31');
  await search(page, 'Vega');
  await page.locator('#results button').first().click();
  await expect(page.locator('#c-name')).toHaveText('Vega');
  expect((await demo(page)).selected!.kind).toBe('star');
});

test('tap selects: tapping at the centre of a searched object selects it', async ({ page }) => {
  await start(page);
  await search(page, 'M13'); await page.keyboard.press('Enter');
  await expect(page.locator('#c-name')).toHaveText('M 13');
  // clear the card, so the next text can only come from the tap
  await page.evaluate(() => { (document.querySelector('sky-view') as any).removeAttribute('selected'); document.getElementById('c-name')!.textContent = ''; });
  await settled(page);
  const pos = await page.evaluate(() => { const sv = document.querySelector('sky-view') as any; const r = sv.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; });
  // The tap is given to the gesture machine with the host clock (down at 1000 ms, up at 1050 ms), the way the long-press test does: a real click is a tap only
  // if the page handles its down and up quickly, and on a loaded machine (CI's software WebKit, tiles streaming in) the up waits behind a frame, the tap becomes
  // a long press and selects nothing. The pointer path itself is covered by gestures.spec.ts.
  await page.evaluate(({ x, y }) => { const sv = document.querySelector('sky-view') as any; const r = sv.getBoundingClientRect(); sv.wasm.pointer_down(77, x - r.left, y - r.top, 1000); sv.wasm.pointer_up(77, 1050); }, pos);
  await expect(page.locator('#c-name')).toHaveText('M 13');
});

test('the theme switches at runtime on the same element', async ({ page }) => {
  await start(page);
  await page.click('#tab-display');
  for (const [v, want] of [['night', 'night'], ['contrast', 'high-contrast'], ['day', 'light'], ['dark', 'default']] as const) {
    await page.selectOption('#d-theme', v);
    await expect.poll(async () => (await demo(page)).sky.theme).toBe(want);
    expect(await page.evaluate(() => document.body.dataset.theme)).toBe(v);
  }
});

test('the mount crosshair is draggable and "Go to here" shows the RA and Dec', async ({ page }) => {
  await start(page);
  await page.click('#tab-mount');
  await settled(page);
  const before = (await demo(page)).mount;
  // the mount is wherever the clock puts it: bring it to the middle, so the crosshair is on the map at any hour
  await page.evaluate(([ra, dec]) => (document.querySelector('sky-view') as any).setView(ra, dec, 60), [before.ra, before.dec]);
  // the crosshair comes from the last drawn frame: wait until that frame has it in the middle of the map as it is now
  await expect.poll(() => page.evaluate(() => { const sv = document.querySelector('sky-view') as any, r = sv.getBoundingClientRect(), c = sv.getState().crosshair; return c ? Math.hypot(c[0] - r.width / 2, c[1] - r.height / 2) : Infinity; })).toBeLessThan(2);
  const xy = await page.evaluate(() => { const sv = document.querySelector('sky-view') as any, r = sv.getBoundingClientRect(), c = sv.getState().crosshair; return { x: r.left + c[0], y: r.top + c[1] }; });
  await page.mouse.move(xy.x, xy.y); await page.mouse.down(); await page.mouse.move(xy.x + 60, xy.y + 40, { steps: 6 }); await page.mouse.up();
  await expect.poll(async () => Math.hypot((await demo(page)).mount.ra - before.ra, (await demo(page)).mount.dec - before.dec)).toBeGreaterThan(0.1);
  const m = (await demo(page)).mount;
  await page.click('#m-goto');
  const out = page.locator('#m-out');
  await expect(out).toContainText('Go to RA');
  expect(parseFloat((await out.getAttribute('data-ra'))!)).toBeCloseTo(m.ra, 3);
  expect(parseFloat((await out.getAttribute('data-dec'))!)).toBeCloseTo(m.dec, 3);
});

test('the field of view rectangle: a preset sets the size, the rotation slider turns it', async ({ page }) => {
  await start(page);
  await page.click('#tab-field');
  await page.selectOption('#f-preset', '2');
  await expect.poll(async () => page.locator('sky-view').getAttribute('fov-rect')).toMatch(/^0\.8\d+,0\.8\d+,0$/);
  await page.locator('#f-rot').fill('45');
  await expect.poll(async () => page.locator('sky-view').getAttribute('fov-rect')).toMatch(/,45$/);
});

test('site and time: the altitude curve and alt/az follow the inputs', async ({ page }) => {
  await start(page);
  await search(page, 'M13'); await page.keyboard.press('Enter');
  await expect(page.locator('#c-altaz')).toContainText('Altitude');
  const a = await page.locator('#c-altaz').textContent();
  await page.click('#tab-site');
  await page.fill('#s-lat', '-40');
  await page.click('#tab-object');
  await expect.poll(async () => page.locator('#c-altaz').textContent()).not.toBe(a);
});

test.describe('Search on AstroBin (a plain link: no API, nothing sent by us)', () => {
  test('the href for M13 and for a named star', async ({ page }) => {
    await start(page);
    await search(page, 'M13'); await page.keyboard.press('Enter');
    const a = page.locator('#c-astrobin');
    await expect(a).toHaveAttribute('href', 'https://www.astrobin.com/search/?q=M%2013');
    await expect(a).toHaveAttribute('target', '_blank');
    await expect(a).toHaveAttribute('rel', /noopener/);
    await search(page, 'Vega'); await page.locator('#results button').first().click();
    await expect(a).toHaveAttribute('href', 'https://www.astrobin.com/search/?q=Vega');
  });
  test('it is disabled with a reason while offline', async ({ page, context }) => {
    await start(page);
    await search(page, 'M13'); await page.keyboard.press('Enter');
    const a = page.locator('#c-astrobin');
    await expect(a).toHaveAttribute('aria-disabled', 'false');
    await context.setOffline(true);
    await expect(a).toHaveAttribute('aria-disabled', 'true');
    await expect(page.locator('#c-astrobin-why')).toContainText('offline');
    await context.setOffline(false);
    await expect(a).toHaveAttribute('aria-disabled', 'false');
  });
});
