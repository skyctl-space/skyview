import { test, expect } from '@playwright/test';

// The owner saw, at about 2000 x 1100 zoomed out, a blob of imagery around the middle cut in tile-shaped steps, and tiles that vanished
// while panning. The geometry is pinned in crates/skyview-core/tests/hips.rs (every screen point has a tile); here the real pack runs in a
// real browser at the same sizes: the tiles that are ready never go away while the view moves, and each step draws a tile set.
test.use({ baseURL: 'http://127.0.0.1:18412' });

for (const [w, h] of [[2000, 1100], [1440, 900]] as const) {
  test(`${w}x${h}: panning and zooming a wide field keeps the tiles and draws a full set each step`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await page.goto('/index.html');
    await page.waitForFunction(() => document.body.dataset.pack === 'ready');
    const stats = () => page.evaluate(() => (document.querySelector('sky-view') as any).tileStats as { ready: number; drawn: number });
    await expect.poll(async () => (await stats())?.ready ?? 0, { timeout: 60_000 }).toBeGreaterThan(20);
    let ready = 0;
    for (const [ra, dec, fov] of [[340, 50, 110], [20, 55, 120], [300, 40, 90], [340, 50, 50], [340, 50, 130]]) {
      await page.evaluate(([a, d, f]) => (document.querySelector('sky-view') as any).setView(a, d, f), [ra, dec, fov]);
      // the coarse cover of the whole screen comes first, then the finer tiles: wait for the cover, then check what stayed
      await expect.poll(async () => (await stats()).drawn, { timeout: 60_000 }).toBeGreaterThan(20);
      await page.waitForTimeout(600);
      const s = await stats();
      expect(s.drawn, `drawn at ${ra},${dec},${fov}`).toBeLessThanOrEqual(420);
      expect(s.ready, `ready tiles went away at ${ra},${dec},${fov}`).toBeGreaterThanOrEqual(ready);
      ready = s.ready;
    }
  });
}
