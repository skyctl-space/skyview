import { test, expect, Page } from '@playwright/test';

// The horizon view of the demo (ADR 0013): with the landscape on, the ground stays level while you look around.
// State export, never pixels; waits for conditions.
test.use({ baseURL: 'http://127.0.0.1:18412' });

type V = { mode: string; az_deg: number; alt_deg: number; roll_deg: number; fov_deg: number };
const view = (page: Page) => page.evaluate(() => (document.querySelector('sky-view') as any).getView() as V);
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
async function landscapeOn(page: Page) {
  await openPanel(page);
  await sw(page, 'landscape').check();
  await expect.poll(async () => (await view(page)).mode).toBe('horizon');
  await page.keyboard.press('Escape');
}
async function look(page: Page, alt: number, az: number, fov: number) {
  await page.evaluate(([a, z, f]) => (document.querySelector('sky-view') as any).setViewAltAz(a, z, f), [alt, az, fov] as const);
}
/** a drag with the mouse from a point of the picture (away from the mount's crosshair), by (dx, dy) pixels */
async function drag(page: Page, dx: number, dy: number) {
  const b = (await page.locator('sky-view').boundingBox())!;
  const x = b.x + b.width * 0.3, y = b.y + b.height * 0.3;
  await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x + dx, y + dy, { steps: 8 }); await page.mouse.up();
}
const turn = (a: number, b: number) => ((b - a + 540) % 360) - 180;

test('the landscape layer puts the view in the horizon mode, and the state says so', async ({ page }) => {
  const errors = await start(page);
  expect((await view(page)).mode).toBe('sky');
  await landscapeOn(page);
  const v = await view(page);
  expect(v.mode).toBe('horizon');
  expect(Math.abs(v.roll_deg)).toBeLessThan(1e-6);
  expect(await page.evaluate(() => (window as any).demoState().viewMode)).toMatchObject({ mode: 'horizon', skyFixed: false });
  expect(errors).toEqual([]);
});

test('a horizontal drag turns the azimuth, a vertical drag changes the altitude, and the horizon never rolls', async ({ page }) => {
  await start(page);
  await landscapeOn(page);
  await look(page, 30, 200, 60);
  const a = await view(page);
  await drag(page, 120, 0);
  await expect.poll(async () => Math.abs(turn(a.az_deg, (await view(page)).az_deg))).toBeGreaterThan(5);
  const b = await view(page);
  expect(Math.abs(b.alt_deg - a.alt_deg)).toBeLessThan(2);
  expect(Math.abs(b.roll_deg)).toBeLessThan(1e-6);
  await drag(page, 0, 80);
  await expect.poll(async () => Math.abs((await view(page)).alt_deg - b.alt_deg)).toBeGreaterThan(3);
  const c = await view(page);
  expect(Math.abs(turn(b.az_deg, c.az_deg))).toBeLessThan(1);
  // dragging down the screen shows more sky above: the altitude grows
  expect(c.alt_deg).toBeGreaterThan(b.alt_deg);
  // a long diagonal wandering: still level, and the altitude stays within the limits (-10 to 90)
  for (const [dx, dy] of [[150, 150], [-200, 120], [90, -260], [0, 300], [0, 300], [200, 0], [-300, -300]]) await drag(page, dx, dy);
  const d = await view(page);
  expect(Math.abs(d.roll_deg)).toBeLessThan(1e-6);
  expect(d.alt_deg).toBeGreaterThanOrEqual(-10 - 1e-6);
  expect(d.alt_deg).toBeLessThanOrEqual(90);
});

test('the same drag in the sky-fixed mode leaves north up and lets the horizon roll', async ({ page }) => {
  await start(page);
  await landscapeOn(page);
  await page.getByTestId('layers-open').click();
  await page.getByTestId('view-skyfixed').check();
  await expect.poll(async () => (await view(page)).mode).toBe('sky');
  await page.keyboard.press('Escape');
  await look(page, 30, 60, 60);
  await expect.poll(async () => Math.abs((await view(page)).roll_deg)).toBeGreaterThan(3);
  expect(await page.evaluate(() => (window as any).demoState().viewMode)).toMatchObject({ mode: 'sky', skyFixed: true });
});

test('the switch toggles the mode, the choice is remembered by the demo, and the component stores nothing', async ({ page }) => {
  await start(page);
  await landscapeOn(page);
  await page.getByTestId('layers-open').click();
  const box = page.getByTestId('view-skyfixed');
  await box.check();
  await expect(page.getByTestId('view-note')).toContainText('north is up');
  await box.uncheck();
  await expect.poll(async () => (await view(page)).mode).toBe('horizon');
  await box.check();
  await page.reload();
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  expect(await page.evaluate(() => (window as any).demoState().viewMode)).toMatchObject({ skyFixed: true });
  // with the layer on again the view stays sky-fixed, because the person chose it
  await page.getByTestId('layers-open').click();
  await sw(page, 'landscape').check();
  await expect.poll(async () => (await page.evaluate(() => (window as any).demoState().layers.landscape))).toBe(true);
  expect((await view(page)).mode).toBe('sky');
  const keys = await page.evaluate(() => Object.keys(localStorage));
  expect(keys.every((k) => k.startsWith('skyview-demo-'))).toBe(true);
  expect(keys).toEqual(expect.arrayContaining(['skyview-demo-layers', 'skyview-demo-view']));
});
