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

// Zooming out of a detail view keeps the finest tiles that are loaded (the owner zoomed out of M31 and the sharp tiles fell back to the soft base).
for (const online of [false, true]) {
  test(`zooming out of M31 in steps keeps the finest drawn order while the tiles are loaded (online ${online ? 'on' : 'off'})`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/index.html');
    await page.waitForFunction(() => document.body.dataset.pack === 'ready');
    if (online) {
      // a host survey that answers from memory with a plain colour tile (never the network): detail at orders 7 to 11
      await page.evaluate(async () => {
        const c = new OffscreenCanvas(64, 64); const g = c.getContext('2d')!; g.fillStyle = '#304060'; g.fillRect(0, 0, 64, 64);
        const blob = await c.convertToBlob({ type: 'image/png' });
        (document.querySelector('sky-view') as any).addSurvey({ id: 9, order_min: 7, order_max: 11, tile_w: 64 }, async () => blob);
      });
    }
    const stats = () => page.evaluate(() => (document.querySelector('sky-view') as any).tileStats as { ready: number; drawn: number; finest_drawn: number });
    await page.evaluate(() => (document.querySelector('sky-view') as any).setView(10.68, 41.27, 0.6));
    // zoomed in until the finest tiles the pack (or the host) has are ready and drawn. The finer pack files load lazily, after the first frame, so
    // the finest order is read only once it has not changed for 3 s (not a fixed order: the pack's finest tiles near M31 are what they are).
    let top = 0; let since = Date.now();
    await expect.poll(async () => { const s = await stats(); if (s.finest_drawn !== top) { top = s.finest_drawn; since = Date.now(); } return top >= 6 && Date.now() - since >= 3000; }, { timeout: 90_000, intervals: [500] }).toBe(true);
    const zoomedIn = (await stats()).finest_drawn;
    expect(zoomedIn).toBeGreaterThanOrEqual(6);
    for (const fov of [1.2, 2.4]) {
      await page.evaluate((f) => (document.querySelector('sky-view') as any).setView(10.68, 41.27, f), fov);
      await page.waitForTimeout(700);
      const s = await stats();
      // zooming out never lowers the finest drawn order below the settled one while the tiles are loaded (a finer one may still arrive)
      expect(s.finest_drawn, `finest drawn order at fov ${fov} (zoomed in: ${zoomedIn})`).toBeGreaterThanOrEqual(zoomedIn);
    }
  });
}
