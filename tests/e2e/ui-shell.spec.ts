import { test, expect, Page } from '@playwright/test';

// The demo shell on small and large screens: six tabs that stay tappable and inside the screen, a Lists panel whose Add object form is reachable
// without scrolling, no layout shift when a status line changes, and a night theme that is red only (G = B = 0 in every pixel).
test.use({ baseURL: 'http://127.0.0.1:18412', storageState: { cookies: [], origins: [] } });

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  return errors;
}

for (const [w, h] of [[320, 568], [390, 844], [1280, 800]] as const) {
  test(`${w}x${h}: six tabs, each at least 44 px high and wide, none outside the screen`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await start(page);
    const boxes = await page.locator('.tabrow button').evaluateAll((bs) => bs.map((b) => { const r = b.getBoundingClientRect(); return { x: r.x, w: r.width, h: r.height, r: r.right, label: b.textContent, clipped: b.scrollWidth > b.clientWidth + 1 }; }));
    expect(boxes.length).toBe(6);
    for (const b of boxes) { expect(b.h, b.label!).toBeGreaterThanOrEqual(44); expect(b.w, b.label!).toBeGreaterThanOrEqual(44); expect(b.x).toBeGreaterThanOrEqual(0); expect(b.r).toBeLessThanOrEqual(w + 0.5); expect(b.clipped, b.label! + ' clipped').toBe(false); }
  });
  test(`${w}x${h}: the Lists panel shows the Add object button, and its form fits after opening`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await start(page);
    await page.getByTestId('tab-lists').click();
    const toggle = page.getByTestId('object-toggle');
    await expect(toggle).toBeInViewport({ ratio: 1 });
    const tb = (await toggle.boundingBox())!;
    expect(tb.height).toBeGreaterThanOrEqual(44);
    await toggle.click();
    await expect(page.getByTestId('object-name')).toBeInViewport();
    // the map keeps a usable height above the open panel
    const map = (await page.locator('sky-view').boundingBox())!;
    expect(map.height).toBeGreaterThan(h >= 700 ? 280 : 120);
    const sw = await page.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
    expect(sw[0]).toBeLessThanOrEqual(sw[1]);
  });
}

test('a status line changing does not move the panel or the map', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await start(page);
  await page.getByRole('tab', { name: 'Site' }).click();
  const geo = page.getByTestId('geo-msg');
  await page.waitForTimeout(300);
  const before = await page.evaluate(() => [document.getElementById('panel-site')!.getBoundingClientRect().top, document.querySelector('sky-view')!.getBoundingClientRect().height]);
  await page.evaluate(() => { document.getElementById('s-geo-msg')!.textContent = 'Your browser did not give the position (permission denied). You can type your latitude and longitude above instead.'; });
  await page.waitForTimeout(300);
  const after = await page.evaluate(() => [document.getElementById('panel-site')!.getBoundingClientRect().top, document.querySelector('sky-view')!.getBoundingClientRect().height]);
  expect(after).toEqual(before);
  await expect(geo).toBeVisible();
});

// every tab of the demo, at the three widths: the panel's own controls (a native slider, number field, select, checkbox) are where a grey or white pixel hides
const TABS = ['object', 'lists', 'field', 'mount', 'site', 'display'];
for (const [w, h] of [[320, 568], [390, 844], [1280, 800]] as const) {
  for (const tab of TABS) {
    test(`night theme ${w}x${h}, ${tab} tab: every pixel of the page is red (G and B at most 2 of 255: GPU rounding of the map, nothing visible)`, async ({ page }) => {
      await page.setViewportSize({ width: w, height: h });
      await start(page);
      await page.getByRole('tab', { name: 'Display' }).click();
      await page.getByTestId('theme').selectOption('night');
      if ((await page.locator(`#tab-${tab}`).getAttribute('aria-selected')) !== 'true') await page.locator(`#tab-${tab}`).click();
      await expect(page.locator(`#panel-${tab}`)).toBeVisible();
      await page.waitForTimeout(800);
      const png = await page.screenshot();
      const bad = await page.evaluate(async (b64) => {
        const img = new Image(); img.src = 'data:image/png;base64,' + b64; await img.decode();
        const c = document.createElement('canvas'); c.width = img.width; c.height = img.height;
        const g = c.getContext('2d', { willReadFrequently: true })!; g.drawImage(img, 0, 0);
        const d = g.getImageData(0, 0, c.width, c.height).data; let n = 0, first = '', x0 = 1e9, y0 = 1e9, x1 = -1, y1 = -1;
        for (let i = 0; i < d.length; i += 4) if (d[i + 1] > 2 || d[i + 2] > 2) {
          const x = (i / 4) % c.width, y = Math.floor(i / 4 / c.width); n++;
          if (!first) first = `${x},${y}: ${d[i]},${d[i + 1]},${d[i + 2]}`;
          x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y);
        }
        return { n, first, box: n ? [x0, y0, x1, y1] : null };
      }, png.toString('base64'));
      expect(bad, `off-red pixels: first at ${bad.first}, inside ${JSON.stringify(bad.box)}`).toMatchObject({ n: 0 });
    });
  }
}
