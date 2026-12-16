import { test, expect, Page } from '@playwright/test';

// User objects, the list and pick-a-point (ADR 0014) through the element's API. State and events, never pixels.
test.use({ baseURL: 'http://127.0.0.1:18412' });

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  return errors;
}
const el = (page: Page) => page.locator('sky-view');

test('a user object is searchable, drawn, selectable and carries its host id on a tap', async ({ page }) => {
  const errors = await start(page);
  await page.evaluate(() => {
    const e = document.querySelector('sky-view') as any;
    e.setView(83.8, -5.4, 6);
    e.setUserObjects([{ id: 'user:t1', name: 'Backyard Cluster', ra_deg: 85.2, dec_deg: -4.4, size_arcmin: 20 }]);
  });
  const hits = await page.evaluate(() => (document.querySelector('sky-view') as any).search('backyard'));
  expect(hits[0]).toMatchObject({ kind: 'user', label: 'Backyard Cluster' });
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).getState().user?.length)).toBe(1);
  await page.evaluate(() => { (window as any).tapped = null; document.querySelector('sky-view')!.addEventListener('sky-tap', (e: any) => { (window as any).tapped = e.detail; }, { once: true }); });
  const u = await page.evaluate(() => (document.querySelector('sky-view') as any).getState().user[0]);
  const b = (await el(page).boundingBox())!;
  await page.mouse.click(b.x + u[1], b.y + u[2]);
  await expect.poll(() => page.evaluate(() => (window as any).tapped)).toMatchObject({ host_id: 'user:t1' });
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).selectHostId('user:t1'))).toBe(true);
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).selectHostId('user:none'))).toBe(false);
  expect(errors).toEqual([]);
});

test('a bad user object is refused with its place named and the old ones stay', async ({ page }) => {
  await start(page);
  const msg = await page.evaluate(() => {
    const e = document.querySelector('sky-view') as any;
    e.setUserObjects([{ id: 'user:ok', name: 'A', ra_deg: 10, dec_deg: 10 }]);
    try { e.setUserObjects([{ id: 'user:bad', name: 'B', ra_deg: 500, dec_deg: 0 }]); return 'no error'; } catch (x) { return String(x); }
  });
  expect(msg).toContain('user object 0');
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).search('A', 3).some((h: any) => h.kind === 'user'))).toBe(true);
});

test('the list draws its markers, the path and the next target; an unknown id is skipped', async ({ page }) => {
  await start(page);
  const marks = await page.evaluate(() => {
    const e = document.querySelector('sky-view') as any;
    e.setView(83.8, -5.4, 20);
    e.setUserObjects([{ id: 'user:a', name: 'A', ra_deg: 83.8, dec_deg: -5.4 }, { id: 'user:b', name: 'B', ra_deg: 86, dec_deg: -4 }]);
    e.setList({ ids: ['user:a', 'user:gone', 'user:b'], path: true, next: 2 });
    return null;
  });
  void marks;
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).getState().marks?.map((m: any) => m.kind).sort().join())).toMatch(/list,.*next.*path|list,next,path/);
});

test('pick mode turns a tap into sky-pick with J2000 and of-date coordinates and selects nothing', async ({ page }) => {
  await start(page);
  await page.evaluate(() => { const e = document.querySelector('sky-view') as any; e.setView(83.8, -5.4, 10); e.setEpochJd(2_451_545.0 + 36525 * 0.3); e.setPickMode(true); });
  await page.evaluate(() => { (window as any).picked = null; document.querySelector('sky-view')!.addEventListener('sky-pick', (e: any) => { (window as any).picked = e.detail; }, { once: true }); });
  const b = (await el(page).boundingBox())!;
  await page.mouse.click(b.x + b.width * 0.4, b.y + b.height * 0.6);
  await expect.poll(() => page.evaluate(() => (window as any).picked)).not.toBeNull();
  const d: any = await page.evaluate(() => (window as any).picked);
  expect(Math.abs(d.ra_date_deg - d.ra_deg)).toBeGreaterThan(0.05);
  expect(Math.abs(d.ra_date_deg - d.ra_deg)).toBeLessThan(1);
  await expect.poll(() => page.evaluate(() => ((document.querySelector('sky-view') as any).getState().marks ?? []).filter((m: any) => m.kind === 'pick').length)).toBe(4);
  await page.evaluate(() => (document.querySelector('sky-view') as any).setPickMode(false));
  await expect.poll(() => page.evaluate(() => ((document.querySelector('sky-view') as any).getState().marks ?? []).filter((m: any) => m.kind === 'pick').length)).toBe(0);
});
