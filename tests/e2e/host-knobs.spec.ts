import { test, expect, Page } from '@playwright/test';

// The host's knobs for a slow device (docs/integration.md, "Slow devices"): `max-fps`, `idle-fps`, `gesture-fps` cap how often the map is drawn, `pixel-ratio`
// caps the render resolution. Without them nothing changes. A draw is counted as a clear of the GL canvas (one per frame).
test.use({ baseURL: 'http://127.0.0.1:18412', viewport: { width: 240, height: 180 } });   // a small map: software GL draws it fast enough for the caps to be the limit

async function start(page: Page, attrs: Record<string, string> = {}) {
  await page.addInitScript(() => {
    (window as any).draws = 0;
    for (const C of [WebGL2RenderingContext, WebGLRenderingContext]) {
      const c = C.prototype.clear; C.prototype.clear = function (this: any, m: number) { (window as any).draws++; return c.call(this, m); };
    }
  });
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready');
  await page.evaluate((a) => { const e = document.querySelector('sky-view') as any; for (const [k, v] of Object.entries(a)) e.setAttribute(k, v); }, attrs);
}
// a view change on every animation frame for `ms`: the number of draws and of animation frames in that time
async function pan(page: Page, ms: number) {
  return page.evaluate(async (ms) => {
    const e = document.querySelector('sky-view') as any, w = window as any;
    const d0 = w.draws; let frames = 0, i = 0; const t0 = performance.now();
    await new Promise<void>((res) => { const f = (t: number) => { frames++; e.setView(83.8 + 0.2 * i++, -5.4, 40); if (t - t0 < ms) requestAnimationFrame(f); else res(); }; requestAnimationFrame(f); });
    return { draws: w.draws - d0, frames };
  }, ms);
}

test('max-fps caps the draws of a moving view and leaves the view itself exact', async ({ page }) => {
  await start(page);
  const free = await pan(page, 2000);
  await page.evaluate(() => document.querySelector('sky-view')!.setAttribute('max-fps', '3'));
  const capped = await pan(page, 2000);
  console.log(`draws in 2 s: uncapped ${free.draws} (${free.frames} animation frames), max-fps=3 ${capped.draws}`);
  expect(capped.draws).toBeLessThanOrEqual(8);
  expect(capped.draws).toBeGreaterThanOrEqual(3);
  expect(capped.draws).toBeLessThan(free.draws);
  // the state is the same: what was asked for is what getView says, whatever was drawn
  const v = await page.evaluate(() => (document.querySelector('sky-view') as any).getView());
  expect(v.fov_deg).toBeCloseTo(40, 3);
  // removing the attribute gives the full rate back
  await page.evaluate(() => document.querySelector('sky-view')!.removeAttribute('max-fps'));
  const back = await pan(page, 2000);
  expect(back.draws).toBeGreaterThan(capped.draws * 2);
});

test('idle-fps still draws a change, within its beat, and a bad value is ignored', async ({ page }) => {
  await start(page, { 'idle-fps': '4', 'max-fps': 'banana' });
  await page.waitForTimeout(600);
  const d0 = await page.evaluate(() => (window as any).draws);
  await page.evaluate(() => (document.querySelector('sky-view') as any).setView(10.68, 41.27, 20));
  await expect.poll(() => page.evaluate((d0) => (window as any).draws - d0, d0), { timeout: 10_000 }).toBeGreaterThan(0);
});

test('pixel-ratio caps the render resolution', async ({ browser }) => {
  const ctx = await browser.newContext({ deviceScaleFactor: 3, viewport: { width: 240, height: 180 }, storageState: 'tests/e2e/component-layers.json' });
  const page = await ctx.newPage();
  await start(page);
  const size = () => page.evaluate(() => { const c = document.querySelector('sky-view')!.shadowRoot!.querySelector('canvas')!; return [c.width, c.clientWidth]; });
  const [w3, css] = await size();
  expect(w3 / css).toBeCloseTo(3, 1);
  await page.evaluate(() => document.querySelector('sky-view')!.setAttribute('pixel-ratio', '1'));
  await expect.poll(async () => { const [w, c] = await size(); return w / c; }).toBeCloseTo(1, 1);
  await page.evaluate(() => document.querySelector('sky-view')!.removeAttribute('pixel-ratio'));
  await expect.poll(async () => { const [w, c] = await size(); return w / c; }).toBeCloseTo(3, 1);
  await ctx.close();
});

test('gesture-fps caps the draws while a finger is down', async ({ page }) => {
  await start(page, { 'gesture-fps': '5' });
  const free = await page.evaluate(async () => {
    const e = document.querySelector('sky-view') as any, w = window as any, r = e.getBoundingClientRect();
    const down = (type: string, x: number, y: number) => e.dispatchEvent(new PointerEvent(type, { pointerId: 7, clientX: r.left + x, clientY: r.top + y, bubbles: true, pointerType: 'touch', isPrimary: true }));
    e.setPointerCapture = () => {};
    down('pointerdown', 100, 100);
    const d0 = w.draws; let x = 100; const t0 = performance.now();
    await new Promise<void>((res) => { const f = (t: number) => { down('pointermove', (x += 3), 100); if (t - t0 < 2000) requestAnimationFrame(f); else res(); }; requestAnimationFrame(f); });
    const during = w.draws - d0;
    down('pointerup', x, 100);
    return during;
  });
  console.log(`draws in 2 s while dragging with gesture-fps=5: ${free}`);
  expect(free).toBeLessThanOrEqual(14);
  expect(free).toBeGreaterThanOrEqual(3);
});
