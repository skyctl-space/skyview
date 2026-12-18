import { test } from '@playwright/test';
import { box, expect, open, setView, state } from './helpers';

test('renders with no console errors, and exposes DOM hooks: an accessible list of labelled stars', async ({ page }) => {
  const errors = await open(page);
  const list = page.locator('sky-view >> role=list[name="Labelled stars in view"]');
  await expect(list).toHaveCount(1);
  expect(await page.locator('sky-view >> ul button').count()).toBeGreaterThan(0);
  await expect(page.locator('sky-view')).toHaveAttribute('role', 'img');
  expect(errors).toEqual([]);
});

test('a touch tap on a star emits sky-tap with its id and RA/Dec', async ({ page }) => {
  await open(page);
  await setView(page, 60, 20, 30);
  const st = await state(page), b = await box(page);
  const s = st.stars.filter((s: number[]) => s[1] > 30 && s[1] < b.width - 30 && s[2] > 30 && s[2] < b.height - 30 && s[2] < b.height - 90)[0];
  await page.touchscreen.tap(b.x + s[1], b.y + s[2]);
  await expect(page.locator('#tap')).toHaveAttribute('data-id', String(s[0]));
  const tap = await page.evaluate(() => (window as any).__lastTap);
  expect(tap.id).toBe(s[0]); expect(tap.is_body).toBe(false);
  expect(tap.ra_deg).toBeGreaterThanOrEqual(0); expect(tap.ra_deg).toBeLessThan(360); expect(Math.abs(tap.dec_deg)).toBeLessThanOrEqual(90);
});

test('a tap on empty sky emits the sky coordinates and a null id', async ({ page }) => {
  await open(page);
  await setView(page, 60, 20, 5);
  const st = await state(page), b = await box(page);
  let p: [number, number] | null = null;
  for (let y = 40; y < b.height - 100 && !p; y += 20) for (let x = 40; x < b.width - 40 && !p; x += 20) if (st.stars.every((s: number[]) => Math.hypot(s[1] - x, s[2] - y) > 40)) p = [x, y];
  await page.touchscreen.tap(b.x + p![0], b.y + p![1]);
  await expect(page.locator('#tap')).toContainText('no star');
});

test('the labelled-star list is operable by keyboard: Enter on a button emits a tap with the object own coordinates', async ({ page }) => {
  await open(page);
  const first = page.locator('sky-view >> ul button').first();
  const id = await first.getAttribute('data-id');
  await first.focus(); // keyboard / screen reader path: the list is visually hidden until focused
  await page.keyboard.press('Enter');
  await expect(page.locator('#tap')).toHaveAttribute('data-id', id!);
});

test('drag keeps the star under the finger (exact anchor on a stereographic view)', async ({ page, browserName }) => {
  test.skip(browserName !== 'chromium', 'WebKit has no DevTools-protocol touch events, so this runs on Chromium only');
  await open(page);
  await setView(page, 60, 20, 40);
  const st = await state(page), b = await box(page);
  const s = st.stars.filter((s: number[]) => s[1] > 80 && s[1] < b.width - 80 && s[2] > 150 && s[2] < b.height - 150)[0];
  const cdp = await page.context().newCDPSession(page);
  const [x0, y0] = [b.x + s[1], b.y + s[2]];
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: x0, y: y0, id: 1 }] });
  for (let i = 1; i <= 10; i++) await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: x0 + 6 * i, y: y0 + 4 * i, id: 1 }] });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await page.waitForFunction(() => !(document.querySelector('sky-view') as any).wasm.needs_render());
  const s2 = (await state(page)).stars.find((t: number[]) => t[0] === s[0]);
  expect(Math.hypot(s2[1] - (s[1] + 60), s2[2] - (s[2] + 40))).toBeLessThan(0.5);
});

test('two-finger pinch zooms around the midpoint (x3 spread gives about x3 zoom)', async ({ page, browserName }) => {
  test.skip(browserName !== 'chromium', 'WebKit has no DevTools-protocol touch events, so this runs on Chromium only');
  await open(page);
  await setView(page, 60, 20, 60);
  const b = await box(page), cx = b.x + b.width / 2, cy = b.y + b.height / 3;
  const fov0 = await page.evaluate(() => (document.querySelector('sky-view') as any).fovDeg);
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: cx - 40, y: cy, id: 1 }, { x: cx + 40, y: cy, id: 2 }] });
  for (let i = 1; i <= 10; i++) await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: cx - 40 - 8 * i, y: cy, id: 1 }, { x: cx + 40 + 8 * i, y: cy, id: 2 }] });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  const fov1 = await page.evaluate(() => (document.querySelector('sky-view') as any).fovDeg);
  expect(fov0 / fov1).toBeGreaterThan(2.7); expect(fov0 / fov1).toBeLessThan(3.3);
});

test('wheel zoom keeps the point under the cursor', async ({ page, browserName }) => {
  test.skip(browserName !== 'chromium', 'WebKit under Playwright has no mouse-wheel emulation on a touch profile; Chromium only');
  await open(page);
  await setView(page, 60, 20, 40);
  const st = await state(page), b = await box(page);
  const s = st.stars.filter((s: number[]) => s[1] > 60 && s[1] < b.width - 60 && s[2] > 100 && s[2] < b.height - 100)[0];
  await page.mouse.move(b.x + s[1], b.y + s[2]);
  await page.mouse.wheel(0, -300);
  await page.waitForFunction(() => !(document.querySelector('sky-view') as any).wasm.needs_render());
  const s2 = (await state(page)).stars.find((t: number[]) => t[0] === s[0]);
  expect(Math.hypot(s2[1] - s[1], s2[2] - s[2])).toBeLessThan(0.5);
  expect(await page.evaluate(() => (document.querySelector('sky-view') as any).fovDeg)).toBeLessThan(40);
});

test('long press is delivered by the host clock (no real waiting): the wasm API takes the time as an argument', async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const el = document.querySelector('sky-view') as any; (window as any).__ev = [];
    el.addEventListener('sky-longpress', (e: CustomEvent) => (window as any).__ev.push(e.detail));
    el.wasm.pointer_down(7, 150, 200, 1000); el.wasm.tick(1499); el.wasm.tick(1500); el.wasm.tick(1700); el.wasm.pointer_up(7, 1800);
  });
  const ev = await page.evaluate(() => (window as any).__ev);
  expect(ev.length).toBe(1);
  expect(ev[0].x).toBe(150);
});

test('view events report the new centre after a gesture', async ({ page }) => {
  await open(page, '/framing.html');
  const b = await box(page);
  await page.mouse.move(b.x + 100, b.y + 100); await page.mouse.down(); await page.mouse.move(b.x + 160, b.y + 140, { steps: 5 }); await page.mouse.up();
  await expect(page.locator('#view')).toContainText('centre RA');
});

// Safari on a Mac says a trackpad pinch with its own gesture events, not with a Ctrl wheel: made here by hand (only Safari makes
// them), which also shows that the page is not left to magnify itself.
test('a Safari trackpad pinch zooms the sky and not the page', async ({ page }) => {
  await open(page);
  await setView(page, 60, 20, 40);
  const b = await box(page);
  const taken = await page.evaluate(([x, y]) => {
    const el = document.querySelector('sky-view')!;
    const send = (type: string, scale: number) => {
      const e = Object.assign(new Event(type, { bubbles: true, cancelable: true }), { scale, clientX: x, clientY: y });
      el.dispatchEvent(e);
      return e.defaultPrevented;
    };
    return [send('gesturestart', 1), send('gesturechange', 1.5), send('gesturechange', 2), send('gestureend', 2)];
  }, [b.x + b.width / 2, b.y + b.height / 2]);
  expect(taken).toEqual([true, true, true, true]);
  await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).getView().fov_deg)).toBeCloseTo(20, 1);
});
