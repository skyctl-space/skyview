import { test, expect, Page } from '@playwright/test';

// The time slider (the Time strip over the map) and the Frame button: the component's calls and events (setTime, sky-time, showFrame, setFrame,
// sky-frame, frame-draggable) and the demo's controls built on them. The slider's maths is tested in Rust (crates/skyview-core/src/scrub.rs).
test.use({ baseURL: 'http://127.0.0.1:18412', storageState: { cookies: [], origins: [] } });
const T0 = '2026-12-21T04:00:00.000Z';

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  await expect(page.getByTestId('time-chip')).toHaveText('2026-12-21 04:00 UTC');
  return errors;
}
const sky = (page: Page, f: string, ...a: unknown[]) => page.evaluate(([fn, args]) => { const el = document.querySelector('sky-view') as any; return el[fn as string](...(args as unknown[])); }, [f, a] as const);
const time = (page: Page) => page.evaluate(() => (document.querySelector('sky-view') as any).time?.toISOString() ?? null);

test.describe('the Time strip', () => {
  test('the slider moves the time forward and back around the time it opened at, and the host sees every change', async ({ page }) => {
    const errors = await start(page);
    await page.evaluate(() => { (window as any).evs = []; document.querySelector('sky-view')!.addEventListener('sky-time', (e: any) => (window as any).evs.push(e.detail)); });
    await expect(page.getByTestId('timebar')).toBeHidden();
    await page.getByTestId('time-open').click();
    await expect(page.getByTestId('timebar')).toBeVisible();
    const slider = page.getByTestId('tb-slider');
    await expect(slider).toBeFocused();
    // the far right is three days on, the far left three days back, the middle is the anchor
    await slider.fill('1000');
    expect(await time(page)).toBe('2026-12-24T04:00:00.000Z');
    await expect(page.getByTestId('tb-offset')).toHaveText('+3 d from there');
    await slider.fill('-1000');
    expect(await time(page)).toBe('2026-12-18T04:00:00.000Z');
    await slider.fill('0');
    expect(await time(page)).toBe(T0);
    await slider.fill('500'); // half the track is an eighth of three days: nine hours
    expect(await time(page)).toBe('2026-12-21T13:00:00.000Z');
    await expect(page.getByTestId('time-chip')).toHaveText('2026-12-21 13:00 UTC');
    const evs = await page.evaluate(() => (window as any).evs);
    expect(evs.length).toBeGreaterThanOrEqual(4);
    expect(evs[evs.length - 1]).toMatchObject({ iso: '2026-12-21T13:00:00.000Z', live: false });
    expect(errors).toEqual([]);
  });

  test('Now returns to the present and follows the clock; a time set from outside restarts the slider from it', async ({ page }) => {
    await start(page);
    await page.getByTestId('time-open').click();
    await page.getByTestId('tb-slider').fill('700');
    expect(await time(page)).not.toBe(T0);
    const before = Date.now();
    await page.getByTestId('tb-now').click();
    expect(await page.evaluate(() => (document.querySelector('sky-view') as any).live)).toBe(true);
    const t = Date.parse((await time(page))!);
    expect(Math.abs(t - before)).toBeLessThan(60_000);
    await expect(page.getByTestId('tb-offset')).toHaveText('Live: now');
    await expect(page.getByTestId('tb-slider')).toHaveValue('0');
    // the host sets a time: the slider's middle is now that time
    await sky(page, 'setTime', '2027-03-01T12:00:00Z');
    await expect(page.getByTestId('tb-slider')).toHaveValue('0');
    await page.getByTestId('tb-slider').fill('1000');
    expect(await time(page)).toBe('2027-03-04T12:00:00.000Z');
  });

  test('keys work only inside the open strip, and they are listed on it', async ({ page }) => {
    await start(page);
    await expect(page.getByTestId('tb-keys')).toBeHidden(); // closed: nothing listens and nothing is shown
    // closed, with the focus on the map's button: arrows, PgUp, N and Escape do nothing to the time
    await page.getByTestId('time-open').focus();
    for (const k of ['ArrowRight', 'PageUp', 'n']) await page.keyboard.press(k);
    expect(await time(page)).toBe(T0);
    await page.getByTestId('time-open').click();
    await expect(page.getByTestId('tb-keys')).toBeVisible();
    await expect(page.getByTestId('tb-keys')).toContainText('PgUp PgDn 1 day');
    await expect(page.getByTestId('tb-keys')).toContainText('Esc close');
    await page.keyboard.press('ArrowRight');
    expect(await time(page)).toBe('2026-12-21T04:01:00.000Z');
    await page.keyboard.press('Shift+ArrowLeft');
    expect(await time(page)).toBe('2026-12-21T03:01:00.000Z');
    await page.keyboard.press('PageUp');
    expect(await time(page)).toBe('2026-12-22T03:01:00.000Z');
    await page.keyboard.press('PageDown');
    await page.keyboard.press('PageDown');
    expect(await time(page)).toBe('2026-12-20T03:01:00.000Z');
    await expect(page.getByTestId('tb-offset')).toHaveText('-1 d 59 min from there');
    await page.keyboard.press('n');
    expect(await page.evaluate(() => (document.querySelector('sky-view') as any).live)).toBe(true);
    await sky(page, 'setTime', T0);
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('timebar')).toBeHidden();
    await expect(page.getByTestId('time-open')).toBeFocused();
    // closed again: the keys are inert
    await page.keyboard.press('PageUp'); await page.keyboard.press('ArrowLeft'); await page.keyboard.press('n');
    expect(await time(page)).toBe(T0);
  });

  for (const [w, h] of [[320, 568]] as const) {
    test(`${w}x${h}: the strip and the Frame button are at least 44 px, inside the screen, not clipped, and leave the map its size`, async ({ page }) => {
      await page.setViewportSize({ width: w, height: h });
      await start(page);
      const map0 = await page.locator('sky-view').boundingBox();
      await page.getByTestId('time-open').click();
      const boxes = await page.locator('.maprow button, .timebar button, .timebar input').evaluateAll((els) => els.map((b) => { const r = b.getBoundingClientRect(); return { label: (b.textContent || (b as HTMLInputElement).id).trim(), x: r.x, w: r.width, h: r.height, r: r.right, clipped: b.scrollWidth > b.clientWidth + 1 }; }));
      expect(boxes.length).toBe(5);
      for (const b of boxes) { expect(b.h, b.label).toBeGreaterThanOrEqual(44); expect(b.w, b.label).toBeGreaterThanOrEqual(44); expect(b.x).toBeGreaterThanOrEqual(0); expect(b.r).toBeLessThanOrEqual(w + 0.5); expect(b.clipped, b.label + ' clipped').toBe(false); }
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
      expect(await page.locator('sky-view').boundingBox()).toEqual(map0);
      const tb = (await page.getByTestId('timebar').boundingBox())!, tabs = (await page.locator('.tabs').boundingBox())!;
      expect(tb.y + tb.height).toBeLessThan(tabs.y);
    });
  }

  test('night theme: the open strip and the Frame button are red only', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await start(page);
    await page.getByRole('tab', { name: 'Display' }).click();
    await page.getByTestId('theme').selectOption('night');
    await page.getByTestId('time-open').click();
    await page.getByTestId('tb-slider').fill('300');
    await page.waitForTimeout(500);
    const shot = await page.getByTestId('timebar').screenshot();
    const bad = await page.evaluate(async (b64) => {
      const img = new Image(); img.src = 'data:image/png;base64,' + b64; await img.decode();
      const c = document.createElement('canvas'); c.width = img.width; c.height = img.height;
      const g = c.getContext('2d', { willReadFrequently: true })!; g.drawImage(img, 0, 0);
      const d = g.getImageData(0, 0, c.width, c.height).data; let n = 0;
      for (let i = 0; i < d.length; i += 4) if (d[i + 1] > 2 || d[i + 2] > 2) n++;
      return n;
    }, shot.toString('base64'));
    expect(bad).toBe(0);
  });
});

test.describe('the Frame button', () => {
  test('it hides and shows the camera frame, and the host is told', async ({ page }) => {
    await start(page);
    await page.evaluate(() => { (window as any).fr = []; document.querySelector('sky-view')!.addEventListener('sky-frame', (e: any) => (window as any).fr.push(e.detail)); });
    const btn = page.getByTestId('frame-btn');
    await expect(btn).toHaveAttribute('aria-pressed', 'true');
    expect((await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.wasm.render(); return el.getState().fov.length; }))).toBeGreaterThan(0);
    await btn.click();
    await expect(btn).toHaveAttribute('aria-pressed', 'false');
    expect((await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.wasm.render(); return el.getState().fov.length; }))).toBe(0);
    await btn.click();
    await expect(btn).toHaveAttribute('aria-pressed', 'true');
    const fr = await page.evaluate(() => (window as any).fr);
    expect(fr.map((f: any) => f.visible)).toEqual([false, true]);
    expect(fr[1]).toMatchObject({ source: 'api' });
    expect(typeof fr[1].ra_deg).toBe('number'); // the demo's mount anchors it
  });

  test('without a mount, turning it on puts it in the middle of the view; setFrame and clearFrame move it and report', async ({ page }) => {
    await start(page);
    const r = await page.evaluate(() => {
      const el = document.querySelector('sky-view') as any, ev: any[] = [];
      el.addEventListener('sky-frame', (e: CustomEvent) => ev.push(e.detail));
      el.removeAttribute('mount'); el.showFrame(false);
      const out: any = { none: el.frameCentre };
      el.showFrame(true);
      const v = el.getView();
      out.centre = el.frameCentre; out.view = [v.ra_deg, v.dec_deg]; el.wasm.render(); out.drawn = el.getState().fov.length;
      el.setFrame(10, 20);
      out.set = el.frameCentre; out.vis = el.frameVisible;
      try { el.setFrame(NaN, 0); out.threw = 'no'; } catch (e: any) { out.threw = e.name; }
      el.clearFrame(); out.cleared = el.frameCentre; el.wasm.render(); out.drawn2 = el.getState().fov.length;
      out.ev = ev; return out;
    });
    expect(r.none).toBeNull();
    expect(r.centre.ra_deg).toBeCloseTo(r.view[0], 6);
    expect(r.centre.dec_deg).toBeCloseTo(r.view[1], 6);
    expect(r.drawn).toBeGreaterThan(0);
    expect(r.set).toEqual({ ra_deg: 10, dec_deg: 20 });
    expect(r.vis).toBe(true);
    expect(r.threw).toBe('RangeError');
    expect(r.cleared).toBeNull();
    expect(r.drawn2).toBe(0); // no mount to follow
    expect(r.ev.map((e: any) => [e.visible, e.ra_deg === null])).toEqual([[false, true], [true, false], [true, false], [true, true]]);
  });

  test('the frame attribute places it apart from the mount; dragging the frame moves it by what the finger moved, and fires sky-frame from the drag', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await start(page);
    await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.setView(83.8, -5.4, 4); el.setAttribute('fov-rect', '1.6,1.2,0'); el.setAttribute('mount', '83.8,-5.4'); el.setAttribute('frame', '84.2,-5.4'); el.wasm.render(); (window as any).fr = []; el.addEventListener('sky-frame', (e: any) => (window as any).fr.push(e.detail)); });
    const st = () => page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.wasm.render(); const f = el.getState().fov; const xs = f.map((p: number[]) => p[0]), ys = f.map((p: number[]) => p[1]); return { cx: (Math.min(...xs) + Math.max(...xs)) / 2, cy: (Math.min(...ys) + Math.max(...ys)) / 2, c: el.frameCentre, cross: el.getState().crosshair }; });
    const a = await st();
    expect(a.c).toEqual({ ra_deg: 84.2, dec_deg: -5.4 });
    expect(Math.hypot(a.cross[0] - a.cx, a.cross[1] - a.cy)).toBeGreaterThan(30); // the crosshair is on the mount, the frame is apart
    // drag from a point inside the frame, 30 px to the left and 20 px up
    const box = (await page.locator('sky-view').boundingBox())!;
    const x0 = box.x + a.cx, y0 = box.y + a.cy;
    await page.mouse.move(x0, y0); await page.mouse.down(); await page.mouse.move(x0 - 15, y0 - 10, { steps: 3 }); await page.mouse.move(x0 - 30, y0 - 20, { steps: 3 }); await page.mouse.up();
    const b = await st();
    expect(b.cx - a.cx).toBeCloseTo(-30, 0);
    expect(b.cy - a.cy).toBeCloseTo(-20, 0);
    expect(b.cross).toEqual(a.cross); // the crosshair did not move, nor did the view
    const fr = await page.evaluate(() => (window as any).fr);
    expect(fr.length).toBeGreaterThan(0);
    expect(fr.every((f: any) => f.source === 'drag' && f.visible)).toBe(true);
  });
});

