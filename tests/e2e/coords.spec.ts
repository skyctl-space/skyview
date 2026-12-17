import { test, expect } from '@playwright/test';

// The coordinate helpers through the wasm API: the host's form and the component parse and format the same way.
test.use({ baseURL: 'http://127.0.0.1:18412' });

test('typed coordinates parse and format through the element, with clear errors', async ({ page }) => {
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready');
  const r = await page.evaluate(async () => {
    const E = customElements.get('sky-view') as any;
    await E.coordsReady();
    return {
      ra: E.parseCoord('ra', '05h35m17.3s'), ra2: E.parseCoord('ra', '83.82'), ra24: E.parseCoord('ra', '24:00:00'), raBad: E.parseCoord('ra', '25h'), amb: E.parseCoord('ra', '5.5'), ambH: E.parseCoord('ra_hours', '5.5'), ambD: E.parseCoord('ra_deg', '5.5'),
      dec: E.parseCoord('dec', '-05:23:28'), decZero: E.parseCoord('dec', '-00:00:00'), decPole: E.parseCoord('dec', '90 00 01'), garbage: E.parseCoord('dec', 'abc'),
      fra: E.formatCoord('ra', 83.822083333, 1), fdec: E.formatCoord('dec', -5.391111, 0), fdeg: E.formatCoord('deg', 83.822083333, 3), kind: E.parseCoord('x', '1'),
    };
  });
  expect(r.ra.ok).toBe(true); expect(r.ra.deg).toBeCloseTo(83.822083, 5);
  expect(r.ra2.deg).toBeCloseTo(83.82, 9);
  expect(r.ra24).toMatchObject({ ok: true, deg: 0 });
  expect(r.raBad).toMatchObject({ ok: false, error: 'out_of_range' });
  // a bare number up to 24 is ambiguous: the caller chooses the unit
  expect(r.amb).toMatchObject({ ok: false, error: 'ambiguous_unit' });
  expect(r.ambH.deg).toBeCloseTo(82.5, 9);
  expect(r.ambD.deg).toBeCloseTo(5.5, 9);
  expect(r.dec.deg).toBeCloseTo(-5.391111, 5);
  expect(r.decZero).toMatchObject({ ok: true, negative_zero: true });
  expect(r.decPole).toMatchObject({ ok: false, error: 'out_of_range' });
  expect(r.garbage).toMatchObject({ ok: false, error: 'garbage' });
  expect(r.garbage.message.length).toBeGreaterThan(5);
  expect(r.fra).toBe('05h35m17.3s');
  expect(r.fdec).toBe('-05°23′28″');
  expect(r.fdeg).toBe('83.822');
  expect(r.kind.ok).toBe(false);
});
