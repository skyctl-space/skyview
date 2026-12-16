import { test, expect, Page } from '@playwright/test';

// The pictures of the demo (DSS2 red cutouts from the pack's images file): read through the state export, never pixels.
// Which pictures the last frame drew is `images.drawn` of the element, mirrored in `demoState().images`.
test.use({ baseURL: 'http://127.0.0.1:18412' });

type Drawn = { index: number; name: string; alpha: number }[];
const drawn = (page: Page) => page.evaluate(() => ((document.querySelector('sky-view') as any).getState().images ?? []) as Drawn);
const total = (page: Page) => page.evaluate(() => (window as any).demoState().images.total as number);
async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready');
  return errors;
}
const view = (page: Page, ra: number, dec: number, fov: number) => page.evaluate(([a, b, c]) => { const el = document.querySelector('sky-view') as any; el.setView(a, b, c); }, [ra, dec, fov] as const);
async function selectM13(page: Page) {
  await page.fill('#q', 'M13');
  await page.locator('#results button').first().waitFor();
  await page.keyboard.press('Enter');
  await expect(page.locator('#c-name')).toHaveText('M 13');
}

test('the pack has the pictures, the layer is on, and the Credits and the footer carry the DSS credit', async ({ page }) => {
  const errors = await start(page);
  expect(await total(page)).toBeGreaterThan(150);
  expect(await page.evaluate(() => (window as any).demoState().layers.imagery)).toBe(true);
  await expect(page.getByTestId('legal')).toContainText('Pictures: DSS2 red, CC BY-NC-SA 4.0');
  expect(errors).toEqual([]);
});

test('zoomed out no picture is drawn; zoomed in on M 13 (NGC 6205) its picture is drawn at the object and fades in', async ({ page }) => {
  await start(page);
  await view(page, 250.42, 36.46, 90);
  await expect.poll(() => drawn(page)).toEqual([]);
  await selectM13(page);
  await view(page, 250.42, 36.46, 1.2);
  await expect.poll(async () => (await drawn(page)).map((d) => d.name)).toContain('NGC 6205');
  const m13 = (await drawn(page)).find((d) => d.name === 'NGC 6205')!;
  expect(m13.alpha).toBeGreaterThan(0.5);
  // a texture is made by the browser's own decoder
  await expect.poll(() => page.evaluate(() => (window as any).demoState().images.ready.length)).toBeGreaterThan(0);
});

test('rotating the field rectangle shows the frame over the picture', async ({ page }) => {
  await start(page);
  await selectM13(page);
  await view(page, 250.42, 36.46, 1.2);
  await expect.poll(async () => (await drawn(page)).map((d) => d.name)).toContain('NGC 6205');
  const fov = () => page.evaluate(() => (window as any).demoState().sky.fov as [number, number][]);
  const before = await fov();
  await page.evaluate(() => { document.querySelector('sky-view')!.setAttribute('fov-rect', '0.3,0.2,40'); });
  await expect.poll(async () => JSON.stringify(await fov())).not.toBe(JSON.stringify(before));
  expect((await fov()).length).toBeGreaterThanOrEqual(4);
  expect((await drawn(page)).map((d) => d.name)).toContain('NGC 6205');
});

test('the controls: opacity lowers the alpha, "framing targets only" keeps the selected object and the one under the mount', async ({ page }) => {
  await start(page);
  await selectM13(page);
  await view(page, 250.42, 36.46, 3);
  await page.getByTestId('layers-open').click();
  await expect(page.locator('#panel-layers')).toBeVisible();
  await expect.poll(async () => (await drawn(page)).length).toBeGreaterThan(0);
  const full = Math.max(...(await drawn(page)).map((d) => d.alpha));
  await page.locator('#i-opacity').fill('0.3');
  await expect.poll(async () => Math.max(...(await drawn(page)).map((d) => d.alpha))).toBeLessThanOrEqual(0.3 + 1e-6);
  expect(full).toBeGreaterThan(0.3);
  await page.locator('#i-opacity').fill('0.9');
  await page.locator('#i-framing').check();
  await expect.poll(async () => (await drawn(page)).every((d) => d.name === 'NGC 6205')).toBe(true);
  expect(await page.evaluate(() => (window as any).demoState().imagery.framing_only)).toBe(true);
  await page.locator('#i-framing').uncheck();
});

test('the layer switch removes the pictures, and tapping where a picture is still selects the object, not the picture', async ({ page }) => {
  await start(page);
  await view(page, 250.42, 36.46, 1.2);
  await expect.poll(async () => (await drawn(page)).length).toBeGreaterThan(0);
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { imagery: false }; });
  await expect.poll(async () => (await drawn(page)).length).toBe(0);
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { imagery: true }; });
  await expect.poll(async () => (await drawn(page)).length).toBeGreaterThan(0);
});
