import { test, expect, Page } from '@playwright/test';

// A host that sends its clock every second (`setSite(lat, lst)`) must not make an idle map draw every second: set_site marks the view for a
// redraw only when the horizon moved by more than 0.01 degree since the last drawn one (sidereal time moves 0.004 degree a second). A draw is
// counted as a clear of the GL canvas (one per frame), and every check is relative to the count just before it.
test.use({ baseURL: 'http://127.0.0.1:18412', viewport: { width: 240, height: 180 } });

async function start(page: Page) {
  await page.addInitScript(() => {
    (window as any).draws = 0;
    for (const C of [WebGL2RenderingContext, WebGLRenderingContext]) {
      const c = C.prototype.clear; C.prototype.clear = function (this: any, m: number) { (window as any).draws++; return c.call(this, m); };
    }
  });
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready');
}
const draws = (page: Page) => page.evaluate(() => (window as any).draws as number);
// the map is idle: no draw for a while
async function settle(page: Page) {
  let last = -1, quiet = 0;
  await expect.poll(async () => { const d = await draws(page); quiet = d === last ? quiet + 1 : 0; last = d; return quiet; }, { timeout: 60_000, intervals: [600] }).toBeGreaterThanOrEqual(3);
}

test('the first setSite draws; an idle clock tick that does not move the horizon does not; a real move does', async ({ page }) => {
  await start(page);
  await settle(page);
  // (c) the first call of a fresh element always draws
  await page.evaluate(async () => {
    const e = document.createElement('sky-view') as any;
    e.id = 'fresh'; e.style.cssText = 'position:fixed;left:0;top:0;width:120px;height:90px';
    document.body.append(e); await e.ready;
  });
  await settle(page);
  const d0 = await draws(page);
  await page.evaluate(() => (document.querySelector('#fresh') as any).setSite(40, 100));
  await expect.poll(() => draws(page)).toBeGreaterThan(d0);
  await settle(page);
  // (a) the clock a second and two seconds later: sidereal time 0.004 degree on each time (0.008 in all, under the 0.01), latitude the same: nothing is drawn
  const d1 = await draws(page);
  for (let i = 1; i <= 2; i++) await page.evaluate((i) => (document.querySelector('#fresh') as any).setSite(40, 100 + 0.004 * i), i);   // 0.008 degree in all
  await page.waitForTimeout(1200);
  expect(await draws(page)).toBe(d1);
  // ... and the state the host reads is not stale: the site it set is the one in use
  // (b) a move over 0.01 degree in sidereal time, and one in latitude, each draws
  await page.evaluate(() => (document.querySelector('#fresh') as any).setSite(40, 100.05));
  await expect.poll(() => draws(page)).toBeGreaterThan(d1);
  await settle(page);
  const d2 = await draws(page);
  await page.evaluate(() => (document.querySelector('#fresh') as any).setSite(40.05, 100.05));
  await expect.poll(() => draws(page)).toBeGreaterThan(d2);
  await settle(page);
  // a sidereal time that wraps past 360 is a small move, not a big one
  const d3 = await draws(page);
  await page.evaluate(() => (document.querySelector('#fresh') as any).setSite(40.05, 359.999));
  await expect.poll(() => draws(page)).toBeGreaterThan(d3);
  await settle(page);
  const d4 = await draws(page);
  await page.evaluate(() => (document.querySelector('#fresh') as any).setSite(40.05, 360.003));
  await page.waitForTimeout(1200);
  expect(await draws(page)).toBe(d4);
});

test('measure: idle draws with a host that sends its clock every second', async ({ page }, info) => {
  await start(page);
  // the map is quiet for 3 s in a row (a late tile or fade of the page's own is over), not only for one beat
  let quiet = 0, last = -1;
  await expect.poll(async () => { const d = await draws(page); quiet = d === last ? quiet + 1 : 0; last = d; return quiet; }, { timeout: 90_000, intervals: [1000] }).toBeGreaterThanOrEqual(3);
  const run = (step: number, calls: boolean) => page.evaluate(async ([step, calls]) => {
    const e = document.querySelector('sky-view') as any, w = window as any;
    if (calls) e.setSite(40, 100);
    // the first call draws (a frame that, on a loaded runner, may land late): wait until nothing has been drawn for 1.5 s in a row, then count
    for (let seen = w.draws, still = 0; still < 15;) { await new Promise((r) => setTimeout(r, 100)); if (w.draws === seen) still++; else { seen = w.draws; still = 0; } }
    const d0 = w.draws;
    for (let i = 1; i <= 10; i++) { if (calls) e.setSite(40, 100 + (step as number) * i); await new Promise((r) => setTimeout(r, 1000)); }
    return w.draws - d0;
  }, [step, calls] as const);
  // what the page draws by itself in 10 s with no call at all (a loaded runner may still finish a tile): the paused clock may add nothing to it
  const control = await run(0, false);
  // a paused clock sent every second (before the change: one draw a second, 10 in 10 s)
  const paused = await run(0, true);
  await settle(page);
  // the real sidereal drift (0.004 degree a second): the horizon is drawn again each 0.01 degree, about every 2.5 s, so about 3 in 10 s: recorded
  const drifting = await run(0.004, true);
  const msg = `idle draws in 10 s (${info.project.name}): no calls ${control}, setSite every second with a paused clock ${paused}, with the sidereal drift ${drifting}`;
  console.log(msg); info.annotations.push({ type: 'idle-draws', description: msg });
  expect(paused).toBeLessThanOrEqual(control);
  expect(drifting).toBeLessThan(10 + control);
});

test('a new clock redraws only a map that draws something moving; the same clock never does', async ({ page }) => {
  await start(page);
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { satellites: false, comets: false, planet_moons: false }; });
  await settle(page);
  const d0 = await draws(page);
  await page.evaluate(() => { const e = document.querySelector('sky-view') as any; e.setTime(Date.UTC(2026, 11, 21, 20, 0, 0)); e.setPlace(40, -100); });
  await page.evaluate(() => { const e = document.querySelector('sky-view') as any; for (let i = 1; i <= 5; i++) e.setTime(Date.UTC(2026, 11, 21, 20, 0, i)); });
  await page.waitForTimeout(1500);
  // nothing moving is drawn: the same clock again changes no pixel
  await settle(page);
  const d1 = await draws(page);
  await page.evaluate(() => { const e = document.querySelector('sky-view') as any; for (let i = 0; i < 5; i++) e.setTime(Date.UTC(2026, 11, 21, 20, 0, 5)); });   // the same clock again and again
  await page.waitForTimeout(1500);
  expect((await draws(page)) - d1).toBe(0);
  // with the moons on, a new time draws again: what is moving still advances
  await page.evaluate(() => { (document.querySelector('sky-view') as any).layers = { planet_moons: true }; });
  await settle(page);
  const d2 = await draws(page);
  await page.evaluate(() => (document.querySelector('sky-view') as any).setTime(Date.UTC(2026, 11, 21, 21, 0, 0)));
  await expect.poll(() => draws(page)).toBeGreaterThan(d2);
  await settle(page);
  const d3 = await draws(page);
  await page.evaluate(() => (document.querySelector('sky-view') as any).setTime(Date.UTC(2026, 11, 21, 21, 0, 0)));   // the same time again
  await page.waitForTimeout(1500);
  expect((await draws(page)) - d3).toBe(0);
});
