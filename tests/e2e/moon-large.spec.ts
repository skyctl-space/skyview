import { test, expect, Page } from '@playwright/test';

// The big Moon of the demo's Solar system view: the `moon_large` layer draws the Moon at a readable size at every zoom, with its lit share
// and apparent size, the host's caption that says it is drawn enlarged, and a tap on its disc selects it. The state export, not pixels.
test.use({ baseURL: 'http://127.0.0.1:18412' });

const FIRST_QUARTER = '2000-01-14T13:34:00Z';
type Body = { id: number; name: string; x: number; y: number; r: number; enlarged?: boolean };
const state = (page: Page) => page.evaluate(() => (document.querySelector('sky-view') as any).getState() as { bodies: Body[]; labels: { id: number; text: string; x: number; y: number; w: number; h: number }[]; w: number; h: number });

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  return errors;
}
async function solar(page: Page, fov: number) {
  await page.evaluate(async ([t, f]) => {
    const el = document.querySelector('sky-view') as any;
    el.setTime(t);
    document.querySelector<HTMLButtonElement>('#l-solar')!.click();
    const m = el.bodies.find((b: any) => b.kind === 'moon');
    el.setView(m.ra_deg, m.dec_deg, f);
  }, [FIRST_QUARTER, fov] as const);
  await expect.poll(async () => (await state(page)).bodies.length).toBeGreaterThan(0);
}

test('the Solar system preset draws the Moon large, with its lit share, size and the caption that it is enlarged', async ({ page }) => {
  const errors = await start(page);
  await page.getByTestId('layers-open').click();
  await solar(page, 40);
  await expect.poll(async () => (await state(page)).bodies.find((b) => b.name === 'Moon')?.enlarged).toBe(true);
  const s = await state(page);
  const moon = s.bodies.find((b) => b.name === 'Moon')!;
  expect(moon.r).toBeGreaterThanOrEqual(26);
  const mine = s.labels.filter((l) => l.id === moon.id).map((l) => l.text);
  expect(mine[0]).toMatch(/^Moon \d+% · 0\.\d\d°$/);
  expect(Number(mine[0].match(/(\d+)%/)![1])).toBeGreaterThan(40); expect(Number(mine[0].match(/(\d+)%/)![1])).toBeLessThan(60);
  expect(mine[1]).toBe('drawn enlarged');
  expect((await page.evaluate(() => (window as any).demoState().layers.moon_large))).toBe(true);
  expect(errors).toEqual([]);
});

test('the readable size holds at every zoom, the true size takes over when it is larger, and a tap on the disc selects the Moon', async ({ page }) => {
  await start(page);
  await page.getByTestId('layers-open').click();
  const sizes: number[] = [];
  for (const fov of [120, 40, 6]) { await solar(page, fov); sizes.push((await state(page)).bodies.find((b) => b.name === 'Moon')!.r); }
  for (const r of sizes) expect(r).toBeGreaterThanOrEqual(26);
  expect(Math.max(...sizes) - Math.min(...sizes)).toBeLessThan(1);
  await solar(page, 0.8);
  await expect.poll(async () => (await state(page)).bodies.find((b) => b.name === 'Moon')!.r).toBeGreaterThan(sizes[0] + 5);
  expect((await state(page)).bodies.find((b) => b.name === 'Moon')!.enlarged ?? false).toBe(false);
  expect((await state(page)).labels.filter((l) => l.text === 'drawn enlarged')).toHaveLength(0);
  // a tap near the edge of the enlarged disc selects the Moon
  await page.getByTestId('layers-open').click(); // closes the panel so that the map has its whole size
  await solar(page, 40);
  // the map has its whole size again: wait until it holds still, then read where the Moon is
  await expect.poll(() => page.evaluate(async () => { const sv = document.querySelector('sky-view')!; const h = sv.getBoundingClientRect().height; for (let i = 0; i < 3; i++) await new Promise((r) => requestAnimationFrame(r)); return sv.getBoundingClientRect().height === h; })).toBe(true);
  const m = (await state(page)).bodies.find((b) => b.name === 'Moon')!;
  const box = (await page.locator('sky-view').boundingBox())!;
  await page.touchscreen.tap(box.x + m.x + m.r * 0.7, box.y + m.y);
  await expect.poll(async () => (await page.evaluate(() => (window as any).demoState().selected))?.name).toBe('Moon');
});
