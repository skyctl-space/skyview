import { test, expect, Page } from '@playwright/test';
import { open } from './helpers';

// The time API of the component (ADR 0018) and the demo's time control. Conditions, never fixed waits; the maths is tested in Rust
// (crates/skyview-core/src/ephemeris.rs) against published values: here only that the element wires it correctly.
const T0 = '2026-12-21T20:50:00Z'; // the December solstice 2026

test.describe('the component', () => {
  test('setTime, time, stepTime and the sky-time event; a bad time throws; nothing is computed without a time', async ({ page }) => {
    const errors = await open(page);
    const r = await page.evaluate(async (t0) => {
      const el = document.querySelector('sky-view') as any;
      const events: any[] = [];
      el.addEventListener('sky-time', (e: CustomEvent) => events.push(e.detail));
      const out: any = { initial: el.time, bodiesBefore: el.bodies.length };
      el.setTime(t0);
      out.t1 = el.time.toISOString();
      el.stepTime(3600);
      out.t2 = el.time.toISOString();
      el.stepTime(-86400);
      out.t3 = el.time.toISOString();
      try { el.setTime('not a date'); out.threw = 'no'; } catch (e: any) { out.threw = e.name; }
      try { el.stepTime(NaN); out.threw2 = 'no'; } catch (e: any) { out.threw2 = e.name; }
      out.after = el.time.toISOString();
      out.events = events.slice();
      el.clearTime();
      out.cleared = el.time;
      out.last = events[events.length - 1];
      return out;
    }, T0);
    expect(r.initial).toBeNull();
    expect(r.bodiesBefore).toBe(0);
    expect(r.t1).toBe('2026-12-21T20:50:00.000Z');
    expect(r.t2).toBe('2026-12-21T21:50:00.000Z');
    expect(r.t3).toBe('2026-12-20T21:50:00.000Z');
    expect(r.threw).toBe('RangeError');
    expect(r.threw2).toBe('RangeError');
    expect(r.after).toBe(r.t3); // a bad call changes nothing
    expect(r.events.length).toBe(3);
    expect(r.events[0]).toMatchObject({ time_ms: Date.parse(T0), iso: '2026-12-21T20:50:00.000Z', live: false, lst_deg: null });
    expect(r.events[0].jd).toBeCloseTo(2461396.368, 2);
    expect(r.cleared).toBeNull();
    expect(r.last).toMatchObject({ time_ms: null, live: false });
    expect(errors).toEqual([]);
  });

  test('the attributes time, live and place work, and live follows the clock until a setTime', async ({ page }) => {
    await open(page);
    const r = await page.evaluate(async () => {
      const el = document.querySelector('sky-view') as any;
      el.setAttribute('time', '2020-01-01T00:00:00Z');
      el.setAttribute('place', '40,-100');
      const a = { time: el.time.toISOString(), place: el.place };
      el.setAttribute('live', '');
      const b = { live: el.live, near: Math.abs(el.time.getTime() - Date.now()) };
      await new Promise((res) => setTimeout(res, 1300));
      const c = { advanced: el.time.getTime() };
      el.setTime('2020-01-01T00:00:00Z');
      const d = { live: el.live, time: el.time.toISOString() };
      return { a, b, c, d, bGt: c.advanced > Date.now() - 2500 };
    });
    expect(r.a).toEqual({ time: '2020-01-01T00:00:00.000Z', place: { lat_deg: 40, lon_deg: -100 } });
    expect(r.b.live).toBe(true);
    expect(r.b.near).toBeLessThan(2000);
    expect(r.bGt).toBe(true);
    expect(r.d).toEqual({ live: false, time: '2020-01-01T00:00:00.000Z' });
  });

  test('now() follows the clock and stepTime stops it', async ({ page }) => {
    await open(page);
    const r = await page.evaluate(() => {
      const el = document.querySelector('sky-view') as any;
      el.now();
      const a = { live: el.live, near: Math.abs(el.time.getTime() - Date.now()) };
      el.stepTime(60);
      return { a, live: el.live };
    });
    expect(r.a.live).toBe(true);
    expect(r.a.near).toBeLessThan(2000);
    expect(r.live).toBe(false);
  });

  test('the sidereal time follows the time: 15.04 degrees an hour, one degree a longitude, and the same as the static helper', async ({ page }) => {
    await open(page);
    const r = await page.evaluate(async (t0) => {
      const el = document.querySelector('sky-view') as any;
      const E = customElements.get('sky-view') as any;
      await E.coordsReady();
      const lsts: number[] = [];
      el.addEventListener('sky-time', (e: CustomEvent) => lsts.push(e.detail.lst_deg));
      el.setPlace(40, -100);
      el.setTime(t0);
      el.stepTime(3600);
      el.setPlace(40, -90);
      el.setTime(Date.parse(t0));
      return { lsts, helper: E.siderealDeg(t0, -100) };
    }, T0);
    expect(r.lsts[0]).toBeCloseTo(r.helper, 6);
    expect(((r.lsts[1] - r.lsts[0]) + 360) % 360).toBeCloseTo(15.0411, 2);
    expect(((r.lsts[2] - r.lsts[0]) + 360) % 360).toBeCloseTo(10, 2);
  });

  test('the horizon follows the time: the zenith of the place has the sidereal time as its right ascension', async ({ page }) => {
    await open(page);
    const r = await page.evaluate(async (t0) => {
      const el = document.querySelector('sky-view') as any;
      el.viewMode = 'horizon';
      el.setPlace(40, -100);
      el.setTime(t0);
      el.setViewAltAz(89, 0, 60);
      const a = el.getView();
      el.stepTime(6 * 3600);
      const b = el.getView();
      return { a: a.ra_deg, b: b.ra_deg, aDec: a.dec_deg, bDec: b.dec_deg, lst: (customElements.get('sky-view') as any).siderealDeg(t0, -100) };
    }, T0);
    // looking at the zenith (altitude 89, a degree off, to the north): the centre's declination is the latitude plus one degree, its right ascension the sidereal time
    expect(r.aDec).toBeGreaterThan(40.9);
    expect(r.aDec).toBeLessThan(41.1);
    expect(Math.abs(((r.a - r.lst + 540) % 360) - 180)).toBeLessThan(5);
    // six hours later the view (fixed in the horizon frame) has turned with the sky: 6 sidereal hours = 90.2 degrees
    expect(Math.abs(((r.b - r.a + 540) % 360) - 180 - 90.2)).toBeLessThan(6);
  });

  test('the Sun, Moon and planets are computed once a time is set; the host can override and take them back', async ({ page }) => {
    const errors = await open(page);
    const r = await page.evaluate(async (t0) => {
      const el = document.querySelector('sky-view') as any;
      el.setTime(t0);
      const names = el.bodies.map((b: any) => b.name);
      const sun = el.bodies.find((b: any) => b.name === 'Sun');
      const E = customElements.get('sky-view') as any;
      await E.coordsReady();
      const direct = E.bodiesAt(t0, null).find((b: any) => b.name === 'Sun');
      // the host's own list wins, even an empty one, and stays through a new time
      el.bodies = [{ id: 77, name: 'Mine', kind: 'planet', ra_deg: 10, dec_deg: 10, size_deg: 0.1 }];
      el.stepTime(60);
      const mine = el.bodies.map((b: any) => b.name);
      el.bodies = [];
      el.stepTime(60);
      const none = el.bodies.length;
      el.bodies = null;
      const back = el.bodies.length;
      el.clearTime();
      return { names, sun, direct, mine, none, back, cleared: el.bodies.length };
    }, T0);
    expect(r.names).toEqual(['Sun', 'Moon', 'Mercury', 'Venus', 'Mars', 'Jupiter', 'Saturn', 'Uranus', 'Neptune']);
    // the December solstice: the Sun is at declination -23.4 and right ascension near 18h (J2000, so a little less than of the date)
    expect(r.sun.dec_deg).toBeGreaterThan(-23.5);
    expect(r.sun.dec_deg).toBeLessThan(-23.3);
    expect(r.sun.ra_deg).toBeGreaterThan(269);
    expect(r.sun.ra_deg).toBeLessThan(271);
    expect(r.direct.ra_deg).toBeCloseTo(r.sun.ra_deg, 6);
    expect(r.mine).toEqual(['Mine']);
    expect(r.none).toBe(0);
    expect(r.back).toBe(9);
    expect(r.cleared).toBe(0);
    expect(errors).toEqual([]);
  });

  test('a body computed by the component is drawn and answers a tap with its id', async ({ page }) => {
    await open(page);
    const r = await page.evaluate(async (t0) => {
      const el = document.querySelector('sky-view') as any;
      el.layers = { planets: true };
      el.setTime(t0);
      const sun = el.bodies.find((b: any) => b.name === 'Sun');
      el.setView(sun.ra_deg, sun.dec_deg, 20);
      el.wasm.render();
      return { drawn: el.getState().bodies.map((b: any) => b.id) };
    }, T0);
    expect(r.drawn).toContain(1_000_001);
  });
});

// ---- the demo's time control ----
test.describe('the demo', () => {
  test.use({ baseURL: 'http://127.0.0.1:18412', storageState: { cookies: [], origins: [] } });

  async function start(page: Page) {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    await page.goto('/index.html');
    await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
    await expect(page.getByTestId('time-chip')).toHaveText('2026-12-21 04:00 UTC');
    return errors;
  }

  for (const [w, h] of [[320, 568], [390, 844], [1280, 800]] as const) {
    test(`${w}x${h}: the time controls are at least 44 px, inside the screen and not clipped`, async ({ page }) => {
      await page.setViewportSize({ width: w, height: h });
      await start(page);
      await page.getByRole('tab', { name: 'Site' }).click();
      const boxes = await page.locator('.timebox button, .timebox input').evaluateAll((els) => els.map((b) => { const r = b.getBoundingClientRect(); return { label: (b.textContent || (b as HTMLInputElement).id).trim(), x: r.x, w: r.width, h: r.height, r: r.right, clipped: b.scrollWidth > b.clientWidth + 1 }; }));
      expect(boxes.length).toBe(8);
      for (const b of boxes) { expect(b.h, b.label).toBeGreaterThanOrEqual(44); expect(b.w, b.label).toBeGreaterThanOrEqual(44); expect(b.x).toBeGreaterThanOrEqual(0); expect(b.r).toBeLessThanOrEqual(w + 0.5); expect(b.clipped, b.label + ' clipped').toBe(false); }
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    });
  }

  test('the step buttons move the time, the readout shows UTC and local, and the Now button follows the clock and stops', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    const errors = await start(page);
    await page.getByRole('tab', { name: 'Site' }).click();
    const input = page.getByTestId('time-input');
    await expect(input).toHaveValue('2026-12-21T04:00');
    await page.getByTestId('step-fwd-hour').click();
    await expect(input).toHaveValue('2026-12-21T05:00');
    await page.getByTestId('step-fwd-day').click();
    await expect(input).toHaveValue('2026-12-22T05:00');
    await page.getByTestId('step-back-min').click();
    await expect(input).toHaveValue('2026-12-22T04:59');
    await page.getByTestId('step-back-day').click();
    await page.getByTestId('step-back-hour').click();
    await page.getByTestId('step-fwd-min').click();
    await expect(input).toHaveValue('2026-12-21T04:00');
    await expect(page.getByTestId('time-utc')).toContainText('2026-12-21 04:00');
    await expect(page.getByTestId('time-local')).toContainText('2026');
    await expect(page.getByTestId('time-local')).toContainText('Local');
    // typing a time in the field sets it
    await input.fill('2027-03-01T12:30');
    await expect(page.getByTestId('time-chip')).toHaveText('2027-03-01 12:30 UTC');
    expect(await page.evaluate(() => (document.querySelector('sky-view') as any).time.toISOString())).toBe('2027-03-01T12:30:00.000Z');
    // Now
    await page.getByTestId('now').click();
    await expect(page.getByTestId('now')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.getByTestId('time-chip')).toHaveText('Live: now');
    expect(await page.evaluate(() => Math.abs((document.querySelector('sky-view') as any).time.getTime() - Date.now()))).toBeLessThan(3000);
    await page.getByTestId('now').click();
    await expect(page.getByTestId('now')).toHaveAttribute('aria-pressed', 'false');
    await page.getByTestId('step-fwd-hour').click();
    await expect(page.getByTestId('time-chip')).not.toHaveText('Live: now');
    expect(await page.evaluate(() => (window as any).demoState().site.time.length)).toBe(16);
    expect(errors).toEqual([]);
  });

  test('the sky follows the time: a fixed look in the horizon view points at another right ascension an hour later', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await start(page);
    await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.viewMode = 'horizon'; el.setViewAltAz(45, 180, 60); });
    const a = await page.evaluate(() => (document.querySelector('sky-view') as any).getView());
    await page.getByRole('tab', { name: 'Site' }).click();
    await page.getByTestId('step-fwd-hour').click();
    await expect.poll(async () => (await page.evaluate(() => (document.querySelector('sky-view') as any).getView())).ra_deg).not.toBeCloseTo(a.ra_deg, 0);
  });

  test('layout: stepping the time moves neither the panel nor the map nor the readout', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 568 });
    await start(page);
    await page.getByRole('tab', { name: 'Site' }).click();
    const measure = () => page.evaluate(() => ['panel-site', 'time-chip'].map((id) => { const r = document.getElementById(id)!.getBoundingClientRect(); return [r.top, r.height]; }).concat([[document.querySelector('sky-view')!.getBoundingClientRect().height, 0]]).concat([[document.querySelector('.timeread')!.getBoundingClientRect().top, document.querySelector('.timeread')!.getBoundingClientRect().height]]));
    const m0 = await measure();
    for (const id of ['step-fwd-day', 'step-back-hour', 'now', 'now']) await page.getByTestId(id).click();
    await expect(page.getByTestId('time-chip')).toBeVisible();
    const m1 = await measure();
    expect(m1).toEqual(m0);
  });

  test('night theme with the time controls open: every pixel is red (G and B at most 2 of 255)', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await start(page);
    await page.getByRole('tab', { name: 'Display' }).click();
    await page.getByTestId('theme').selectOption('night');
    await page.getByRole('tab', { name: 'Site' }).click();
    await page.getByTestId('now').click();
    await expect(page.getByTestId('now')).toHaveAttribute('aria-pressed', 'true');
    await page.waitForTimeout(800);
    const png = await page.screenshot();
    const bad = await page.evaluate(async (b64) => {
      const img = new Image(); img.src = 'data:image/png;base64,' + b64; await img.decode();
      const c = document.createElement('canvas'); c.width = img.width; c.height = img.height;
      const g = c.getContext('2d', { willReadFrequently: true })!; g.drawImage(img, 0, 0);
      const d = g.getImageData(0, 0, c.width, c.height).data; let n = 0, first = '';
      for (let i = 0; i < d.length; i += 4) if (d[i + 1] > 2 || d[i + 2] > 2) { n++; if (!first) first = `${(i / 4) % c.width},${Math.floor(i / 4 / c.width)}: ${d[i]},${d[i + 1]},${d[i + 2]}`; }
      return { n, first };
    }, png.toString('base64'));
    expect(bad, `first off-red pixel ${bad.first}`).toMatchObject({ n: 0 });
  });
});
