import { test, expect } from '@playwright/test';

// The optional deep star pack (docs/deep-stars.md, issue 68): the page names it with `pack-deep`, the component reads it once, the
// first time the field is under 3 degrees, and the scene then holds many more stars. State and counts, never pixels.
test.use({ baseURL: 'http://127.0.0.1:18412', storageState: { cookies: [], origins: [] } });

test('the deep stars are read when the field gets narrow, not before, and only once', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  const asked: string[] = [];
  page.on('request', (r) => { if (r.url().includes('/pack-deep/')) asked.push(new URL(r.url()).pathname); });
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready');
  const stars = () => page.evaluate(() => (document.querySelector('sky-view') as any).packInfo.stars as number);
  const before = await stars();
  await page.evaluate(() => (document.querySelector('sky-view') as any).setView(83.82, -5.39, 20));
  await page.waitForTimeout(500);
  expect(asked, 'a wide field asks for nothing').toEqual([]);
  expect(await stars()).toBe(before);
  // the Orion Nebula is a framing target: its 2 degree disc is in the deep pack
  await page.evaluate(() => (document.querySelector('sky-view') as any).setView(83.82, -5.39, 0.8));
  // (expect.poll gives up after 5 s by default; the deep pack is several MB read and checked while the runner is busy, so wait for the condition with a deadline)
  await expect.poll(() => page.evaluate(() => document.body.dataset.deep), { timeout: 90_000 }).toBe('ready');
  expect(await stars()).toBeGreaterThan(before + 100_000);
  const info = await page.evaluate(() => (document.querySelector('sky-view') as any).packInfo);
  expect(info.files.some((f: any) => f.path === 'stars-L4.svs')).toBe(true);
  const n = asked.length;
  expect(asked).toContain('/pack-deep/manifest.json');
  await page.evaluate(() => (document.querySelector('sky-view') as any).setView(10.68, 41.27, 0.5));
  await page.waitForTimeout(500);
  expect(asked.length, 'read once').toBe(n);
  expect(errors).toEqual([]);
});
