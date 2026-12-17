import { test, expect } from '@playwright/test';

// A host survey whose source fails (offline, an error): one quiet `sky-survey-state` event per change, nothing on the console or in
// `sky-error`, the offline base stays drawn; when the source works again the state is `ok`.
test.use({ baseURL: 'http://127.0.0.1:18412' });

test('an unavailable host source gives one quiet state event, keeps the picture and recovers', async ({ page }) => {
  const errors: string[] = [], consoleErrors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(m.text()); });
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready');
  await page.evaluate(async () => {
    const w = window as any;
    w.states = []; w.skyErrors = 0; w.mode = 'fail';
    const c = new OffscreenCanvas(64, 64); c.getContext('2d')!.fillRect(0, 0, 64, 64);
    const blob = await c.convertToBlob({ type: 'image/png' });
    const el = document.querySelector('sky-view') as any;
    el.addEventListener('sky-survey-state', (e: CustomEvent) => w.states.push(e.detail));
    el.addEventListener('sky-error', () => w.skyErrors++);
    el.addSurvey({ id: 9, order_min: 2, order_max: 6, tile_w: 64 }, async () => { if (w.mode === 'fail') throw new Error('offline'); return blob; });
    el.setView(83.8, -5.4, 30);
  });
  await expect.poll(() => page.evaluate(() => (window as any).states.length)).toBe(1);
  await page.waitForTimeout(1500);   // many tiles failed meanwhile: still one event
  expect(await page.evaluate(() => (window as any).states)).toEqual([{ survey: 9, state: 'unavailable', message: 'offline' }]);
  expect(await page.evaluate(() => (window as any).skyErrors)).toBe(0);
  // the offline base is still drawn
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).tileStats.drawn)).toBeGreaterThan(0);
  // the source recovers (the failed tiles are asked again after 30 s: a new view asks for tiles that were not tried)
  await page.evaluate(() => { (window as any).mode = 'ok'; (document.querySelector('sky-view') as any).setView(250, 36, 20); });
  await expect.poll(() => page.evaluate(() => (window as any).states.map((s: any) => s.state)), { timeout: 30_000 }).toEqual(['unavailable', 'ok']);
  expect(errors).toEqual([]);
  expect(consoleErrors.filter((t) => !/GL Driver|WebGL/.test(t))).toEqual([]);
});
