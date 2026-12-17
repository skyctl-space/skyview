import { test, expect, Page } from '@playwright/test';

// The demo opens with a fuller sky (ground, meridian, RA/Dec grid on) and "Reset to defaults" brings that back; "Use my location" asks
// once, on a press, handles every refusal with the manual fallback, and keeps nothing unless the box is ticked.
test.use({ baseURL: 'http://127.0.0.1:18412', storageState: { cookies: [], origins: [] } });

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  return errors;
}
const layers = (page: Page) => page.evaluate(() => (window as any).demoState().layers as Record<string, boolean>);

test('the demo opens with the all-sky picture, the ground, the meridian and the RA/Dec grid on, and Reset to defaults restores them', async ({ page }) => {
  const errors = await start(page);
  let l = await layers(page);
  for (const k of ['allsky', 'landscape', 'meridian', 'grid_equatorial']) expect(l[k], k).toBe(true);
  await page.getByTestId('layers-open').click();
  await page.locator('#l-groups input[data-layer="landscape"]').uncheck();
  await page.locator('#l-groups input[data-layer="grid_equatorial"]').uncheck();
  expect((await layers(page)).landscape).toBe(false);
  await page.getByTestId('layers-defaults').click();
  l = await layers(page);
  for (const k of ['allsky', 'landscape', 'meridian', 'grid_equatorial']) expect(l[k], k).toBe(true);
  expect(l.constellation_boundaries).toBe(false);
  expect(errors).toEqual([]);
});

test.describe('Use my location', () => {
  test.use({ permissions: ['geolocation'], geolocation: { latitude: 48.8566, longitude: 2.3522 } });
  test('fills the place rounded to about a kilometre, stores nothing unless the box is ticked', async ({ page }) => {
    await start(page);
    await page.getByRole('tab', { name: 'Site' }).click();
    await page.getByTestId('geo-button').click();
    await expect(page.locator('#s-lat')).toHaveValue('48.86');
    await expect(page.locator('#s-lon')).toHaveValue('2.35');
    await expect(page.getByTestId('geo-msg')).toContainText('Not stored');
    expect(await page.evaluate(() => localStorage.getItem('skyview-demo-site'))).toBeNull();
    await page.reload();
    await page.waitForFunction(() => document.body.dataset.pack === 'ready');
    await expect(page.locator('#s-lat')).toHaveValue('40');
    // ticked: kept, and read back after a reload; unticked: forgotten
    await page.getByRole('tab', { name: 'Site' }).click();
    await page.getByTestId('site-remember').check();
    await page.getByTestId('geo-button').click();
    await expect(page.locator('#s-lat')).toHaveValue('48.86');
    await expect(page.getByTestId('geo-msg')).toContainText('Remembered');
    await page.reload();
    await page.waitForFunction(() => document.body.dataset.pack === 'ready');
    await expect(page.locator('#s-lat')).toHaveValue('48.86');
    await page.getByRole('tab', { name: 'Site' }).click();
    await expect(page.getByTestId('site-remember')).toBeChecked();
    await page.getByTestId('site-remember').uncheck();
    expect(await page.evaluate(() => localStorage.getItem('skyview-demo-site'))).toBeNull();
  });
});

test.describe('Use my location, refused', () => {
  test('a refusal says so, keeps the typed place and offers the manual way', async ({ page }) => {
    await start(page);
    await page.evaluate(() => {
      const fail = (code: number) => (_ok: unknown, err: (e: unknown) => void) => err({ code });
      (window as any).__geo = fail;
      Object.defineProperty(navigator, 'geolocation', { configurable: true, value: { getCurrentPosition: (ok: unknown, err: (e: unknown) => void) => (window as any).__next(ok, err) } });
    });
    await page.getByRole('tab', { name: 'Site' }).click();
    for (const [code, text] of [[1, 'permission denied'], [3, 'took too long'], [2, 'not available']] as const) {
      await page.evaluate((c) => { (window as any).__next = (_o: unknown, e: (x: unknown) => void) => e({ code: c }); }, code);
      await page.getByTestId('geo-button').click();
      await expect(page.getByTestId('geo-msg')).toContainText(text);
      await expect(page.getByTestId('geo-msg')).toContainText('type your latitude and longitude');
      await expect(page.getByTestId('geo-button')).toBeEnabled();
      await expect(page.locator('#s-lat')).toHaveValue('40');
    }
    // a browser that answers with nonsense is not believed
    await page.evaluate(() => { (window as any).__next = (ok: (p: unknown) => void) => ok({ coords: { latitude: 999, longitude: 0 } }); });
    await page.getByTestId('geo-button').click();
    await expect(page.getByTestId('geo-msg')).toContainText('makes no sense');
    await expect(page.locator('#s-lat')).toHaveValue('40');
  });
});
