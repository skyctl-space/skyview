import { test, expect, Page } from '@playwright/test';

// The detail watchdog (issue #87, docs/integration.md "Slow devices"): 40 beats in a row that drew and took more than 45 ms lower the render resolution
// and tell the host (`sky-detail`); 5 s without a slow beat bring it back; `detail="off"` never adapts, `detail="low"` starts lowered.
// A slow device is made here by making every draw (a `clear` of the GL canvas) take 55 ms, switched on and off by `window.slowMs`.
test.use({ baseURL: 'http://127.0.0.1:18412', viewport: { width: 240, height: 180 }, deviceScaleFactor: 3 });

async function start(page: Page, attrs: Record<string, string> = {}) {
  await page.addInitScript(() => {
    (window as any).slowMs = 0; (window as any).details = [];
    for (const C of [WebGL2RenderingContext, WebGLRenderingContext]) {
      const c = C.prototype.clear;
      C.prototype.clear = function (this: any, m: number) { const ms = (window as any).slowMs; if (ms) { const t0 = performance.now(); while (performance.now() - t0 < ms); } return c.call(this, m); };
    }
  });
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready');
  await page.evaluate((a) => {
    const e = document.querySelector('sky-view') as any;
    e.addEventListener('sky-detail', (ev: any) => (window as any).details.push(ev.detail));
    for (const [k, v] of Object.entries(a)) e.setAttribute(k, v);
  }, attrs);
}
const ratio = (page: Page) => page.evaluate(() => { const c = document.querySelector('sky-view')!.shadowRoot!.querySelector('canvas')!; return c.width / c.clientWidth; });
// a view change on every animation frame for `ms`
async function pan(page: Page, ms: number) {
  await page.evaluate(async (ms) => {
    const e = document.querySelector('sky-view') as any; let i = 0; const t0 = performance.now();
    await new Promise<void>((res) => { const f = (t: number) => { e.setView(83.8 + 0.2 * i++, -5.4, 40); if (t - t0 < ms) requestAnimationFrame(f); else res(); }; requestAnimationFrame(f); });
  }, ms);
}

test('a sustained slow stretch lowers the resolution and says so, and it steps back up at rest', async ({ page }) => {
  await start(page);
  expect(await ratio(page)).toBeCloseTo(3, 1);
  await page.evaluate(() => { (window as any).slowMs = 55; });
  await pan(page, 6000);
  const lowered = await page.evaluate(() => (window as any).details);
  expect(lowered.length).toBeGreaterThanOrEqual(1);
  expect(lowered[0]).toMatchObject({ lowered: true, reason: 'slow', mode: 'auto' });
  expect(lowered[0].level).toBeGreaterThan(0);
  expect(lowered[0].pixel_ratio).toBeLessThan(3);
  expect(await ratio(page)).toBeLessThan(3);
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).detailState().effects_off)).toBe(true);
  // what is shown is the same: the view is exactly what was asked
  expect((await page.evaluate(() => (document.querySelector('sky-view') as any).getView())).fov_deg).toBeCloseTo(40, 3);
  // fast again and at rest: back up, one step at a time, with its event
  await page.evaluate(() => { (window as any).slowMs = 0; });
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).detailState().level), { timeout: 60_000 }).toBe(0);
  expect(await ratio(page)).toBeCloseTo(3, 1);
  expect((await page.evaluate(() => (window as any).details)).some((d: any) => d.reason === 'recovered')).toBe(true);
});

// (no assertion that an unthrottled map stays at full detail: a CI runner's software GL may really be slow, and then lowering is the right answer)
test('a map told detail="off" never adapts, and detail="low" starts lowered', async ({ page }) => {
  await start(page);
  await page.evaluate(() => { document.querySelector('sky-view')!.setAttribute('detail', 'off'); (window as any).slowMs = 55; (window as any).details = []; });
  await pan(page, 5000);
  expect(await ratio(page)).toBeCloseTo(3, 1);
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).detailState().lowered)).toBe(false);
  await page.evaluate(() => { (window as any).slowMs = 0; document.querySelector('sky-view')!.setAttribute('detail', 'low'); });
  const s = await page.evaluate(() => (document.querySelector('sky-view') as any).detailState());
  expect(s).toMatchObject({ lowered: true, mode: 'low', pixel_ratio: 1 });
  expect(await ratio(page)).toBeCloseTo(1, 1);
  await page.evaluate(() => document.querySelector('sky-view')!.removeAttribute('detail'));
  expect(await ratio(page)).toBeCloseTo(3, 1);
});

test('a host cap on the beats is not read as a slow device', async ({ page }) => {
  await start(page, { 'max-fps': '10' });
  await pan(page, 6000);
  expect(await page.evaluate(() => (window as any).details)).toEqual([]);
});
