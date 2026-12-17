import { test, expect, Page } from '@playwright/test';

// The level ground (ADR 0020, which replaces the mode switch of ADR 0013): the view is ALWAYS a horizon view, zenith up, with or
// without the landscape; time moves the sky, never the ground; the camera may look below the horizon. State export, never pixels;
// waits for conditions.
test.use({ baseURL: 'http://127.0.0.1:18412' });

type V = { mode: string; az_deg: number; alt_deg: number; roll_deg: number; fov_deg: number };
const view = (page: Page) => page.evaluate(() => (document.querySelector('sky-view') as any).getView() as V);

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  return errors;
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

test('the view is level from the start, with no landscape and no switch to choose otherwise', async ({ page }) => {
  const errors = await start(page);
  const v = await view(page);
  expect(v.mode).toBe('horizon');
  expect(Math.abs(v.roll_deg)).toBeLessThan(1e-6);
  expect(await page.evaluate(() => (window as any).demoState().layers.landscape)).toBeFalsy();
  await page.getByTestId('layers-open').click();
  await expect(page.locator('#panel-layers')).toBeVisible();
  await expect(page.getByTestId('view-skyfixed')).toHaveCount(0);
  await expect(page.getByTestId('view-controls')).toHaveCount(0);
  // the deprecated property is accepted and ignored: the ground stays level
  await page.evaluate(() => { (document.querySelector('sky-view') as any).viewMode = 'sky'; });
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).viewMode)).toBe('horizon');
  await look(page, 30, 60, 60);
  expect(Math.abs((await view(page)).roll_deg)).toBeLessThan(1e-6);
  expect(errors).toEqual([]);
});

test('a horizontal drag turns the azimuth, a vertical drag changes the altitude, and the horizon never rolls', async ({ page }) => {
  await start(page);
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
  // a long diagonal wandering: still level
  for (const [dx, dy] of [[150, 150], [-200, 120], [90, -260], [0, 300], [0, 300], [200, 0], [-300, -300]]) await drag(page, dx, dy);
  const d = await view(page);
  expect(Math.abs(d.roll_deg)).toBeLessThan(1e-6);
  expect(d.alt_deg).toBeLessThanOrEqual(90);
});

test('looking below the horizon keeps the zenith up: the camera may look down, the ground does not roll', async ({ page }) => {
  await start(page);
  await look(page, -50, 120, 70);
  const a = await view(page);
  expect(a.alt_deg).toBeCloseTo(-50, 3);
  expect(Math.abs(a.roll_deg)).toBeLessThan(1e-6);
  // drag around below the horizon, down to the nadir and sideways there
  for (const [dx, dy] of [[100, 0], [0, -120], [0, -300], [-250, 0], [0, 200], [160, -160]]) {
    await drag(page, dx, dy);
    const v = await view(page);
    expect(Math.abs(v.roll_deg)).toBeLessThan(1e-6);
    expect(v.alt_deg).toBeGreaterThanOrEqual(-90);
  }
  await look(page, -30, 200, 80);
  expect(Math.abs((await view(page)).roll_deg)).toBeLessThan(1e-6);
});

test('time moves the sky and not the ground: the horizon and the alt-az grid stay put while a star moves', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await start(page);
  await page.evaluate(() => {
    const el = document.querySelector('sky-view') as any;
    el.layers = { horizon: true, grid_altaz: true, landscape: false, mag_limit: 6 };
    el.setPlace(40, -100);
    el.setTime('2026-06-01T04:00:00Z');
    el.setViewAltAz(30, 180, 90);
    el.wasm.render();
  });
  // alt/az of five fixed screen points (through unproject and the sidereal time the component announced): the GROUND under them
  await page.evaluate(() => { const el = document.querySelector('sky-view') as any; (window as any).__lst = 0; el.addEventListener('sky-time', (e: any) => { (window as any).__lst = e.detail.lst_deg; }); el.setTime(el.time); });
  const snap = () => page.evaluate(() => {
    const el = document.querySelector('sky-view') as any, r = el.getBoundingClientRect(), lst = (window as any).__lst * Math.PI / 180, lat = 40 * Math.PI / 180;
    const pts = [[0.2, 0.3], [0.5, 0.5], [0.8, 0.3], [0.3, 0.8], [0.7, 0.7]].map(([fx, fy]) => {
      const [ra, dec] = (JSON.parse(el.wasm.unproject(r.width * fx, r.height * fy)) as number[]).map((d) => d * Math.PI / 180);
      const h = lst - ra, alt = Math.asin(Math.sin(dec) * Math.sin(lat) + Math.cos(dec) * Math.cos(lat) * Math.cos(h));
      const az = Math.atan2(-Math.cos(dec) * Math.sin(h), Math.sin(dec) * Math.cos(lat) - Math.cos(dec) * Math.sin(lat) * Math.cos(h));
      return [alt * 180 / Math.PI, (az * 180 / Math.PI + 360) % 360];
    });
    const st = el.getState();
    return { lst: (window as any).__lst as number, pts, stars: st.stars as number[][], altaz: st.altaz_pieces, horizon: st.horizon_pieces };
  });
  // the Site panel shrinks the map: open it first, so the picture has the same size before and after the step
  await page.getByRole('tab', { name: 'Site' }).click();
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.setViewAltAz(30, 180, 90); });
  const a = await snap();
  expect(a.altaz).toBeGreaterThan(0);
  await page.getByTestId('step-fwd-hour').click();
  // the sky moved: the first star of the first frame is somewhere else (or gone from the screen) once the next frame is drawn
  const s0 = a.stars[0];
  await expect.poll(async () => { const s1 = (await snap()).stars.find((s) => s[0] === s0[0]); return !s1 || Math.hypot(s1[1] - s0[1], s1[2] - s0[2]) > 3; }).toBe(true);
  const b = await snap();
  expect(b.lst).not.toBeCloseTo(a.lst, 0);
  expect(b.altaz).toBeGreaterThan(0);
  // the ground did not: every fixed screen point still has the altitude and azimuth it had
  a.pts.forEach(([alt, az], i) => { expect(Math.abs(b.pts[i][0] - alt)).toBeLessThan(0.01); expect(Math.abs(turn(az, b.pts[i][1]))).toBeLessThan(0.01); });
  // and the view still looks at the same altitude and azimuth
  const v = await view(page);
  expect(v.alt_deg).toBeCloseTo(30, 3);
  expect(Math.abs(turn(v.az_deg, 180))).toBeLessThan(1e-3);
});

test('search finds the Sun, the Moon and the planets, centres them, shows their card, and they can go on the list', async ({ page }) => {
  await start(page);
  for (const [q, name, kind] of [['Moon', 'Moon', 'Moon'], ['Jupiter', 'Jupiter', 'Planet'], ['Sun', 'Sun', 'Sun'], ['luna', 'Moon', 'Moon']] as const) {
    await page.fill('#q', q);
    await page.locator('#results button').first().waitFor();
    await expect(page.locator('#results button').first()).toContainText(name);
    await page.keyboard.press('Enter');
    await expect(page.locator('#c-name')).toHaveText(name);
    await expect(page.locator('#c-facts')).toContainText(kind);
    const r = await page.evaluate((n) => {
      const el = document.querySelector('sky-view') as any;
      const b = el.bodies.find((x: any) => x.name === n), v = el.getView();
      return { dra: Math.abs(((v.ra_deg - b.ra_deg + 540) % 360) - 180), ddec: Math.abs(v.dec_deg - b.dec_deg), sel: (window as any).demoState().selected };
    }, name);
    expect(r.dra).toBeLessThan(0.3);
    expect(r.ddec).toBeLessThan(0.3);
    expect(r.sel.kind).toBe('body');
  }
  // the body follows the component's time: a day later the Moon is somewhere else and search says so
  const m0 = await page.evaluate(() => (document.querySelector('sky-view') as any).search('Moon', 1)[0].ra_deg);
  await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.stepTime(86400); });
  await expect.poll(async () => page.evaluate(() => (document.querySelector('sky-view') as any).search('Moon', 1)[0].ra_deg)).not.toBeCloseTo(m0, 0);
  // a host's own bodies win
  const own = await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.bodies = [{ id: 2, name: 'Moon', kind: 'moon', ra_deg: 10, dec_deg: 5, size_deg: 0.5 }]; return el.search('Moon', 1)[0].ra_deg; });
  expect(own).toBe(10);
  await page.evaluate(() => { (document.querySelector('sky-view') as any).bodies = null; });
  // the list takes a body
  await page.fill('#q', 'Moon'); await page.locator('#results button').first().waitFor(); await page.keyboard.press('Enter');
  await page.locator('#c-addlist').click();
  await expect.poll(async () => (await page.evaluate(() => (window as any).demoState().lists.list as string[]))).toContain('body:Moon');
});
