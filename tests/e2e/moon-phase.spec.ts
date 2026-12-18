import { test, expect, Page } from '@playwright/test';
import { open, decode } from './helpers';

// The Moon's phase is drawn from the component's own illuminated fraction and bright limb (docs/ephemeris.md): the lit side faces the Sun
// in the current view. The geometry is unit-tested in Rust (crates/skyview-core/tests/core.rs); here pixels are sampled on the Moon, which
// is centred and made large, at times whose phase is known (new Moon 2000-01-06 18:14 UTC, full Moon 2000-01-21 04:40 UTC).
const WAXING = '2000-01-10T18:00:00Z';  // 4 days after new: a waxing crescent, lit toward the west (the right of a north-up chart)
const WANING = '2000-01-24T18:00:00Z';  // 3.5 days after full: a waning gibbous, lit toward the east (the left)
const FULL = '2000-01-21T04:40:00Z';

async function moonAt(page: Page, when: string, theme = 'default') {
  return page.evaluate(async ([t, th]) => {
    const el = document.querySelector('sky-view') as any;
    await (customElements.get('sky-view') as any).coordsReady();
    el.theme = th;
    el.layers = { planets: true, constellation_lines: false, constellation_boundaries: false };
    el.setTime(t);
    const m = el.bodies.find((b: any) => b.name === 'Moon');
    el.setView(m.ra_deg, m.dec_deg, 1.2); // the Moon (0.52 degrees) fills about 40% of the width
    el.wasm.render();
    return { phase: m.phase, limb: m.limb_deg };
  }, [when, theme] as const);
}

/** The mean brightness (R + G + B) near the left and the right limb of the disc around the picture's centre, and the disc's radius in pixels. */
async function halves(page: Page) {
  const el = page.locator('sky-view');
  const png = decode(await el.screenshot());
  const cx = png.width / 2, cy = png.height / 2;
  const r = (0.26 / 1.2) * png.width; // radius in px: half the apparent diameter (0.52 degrees) over the field of view (1.2), times the width
  const at = (x: number, y: number) => { const i = (Math.round(y) * png.width + Math.round(x)) * 4; return png.data[i] + png.data[i + 1] + png.data[i + 2]; };
  const mean = (sx: number) => { let s = 0, n = 0; for (let k = 0; k < 40; k++) { const a = (k / 40) * Math.PI * 2, d = r * 0.88; if ((Math.cos(a) * sx) > 0.85) { s += at(cx + Math.cos(a) * d, cy + Math.sin(a) * d); n++; } } return s / n; };
  return { left: mean(-1), right: mean(1), r, w: png.width };
}

test('a waxing crescent is lit on the right of a north-up chart (the west), a waning gibbous on the left', async ({ page }) => {
  const errors = await open(page);
  const a = await moonAt(page, WAXING);
  expect(a.phase).toBeGreaterThan(0.1); expect(a.phase).toBeLessThan(0.4);
  expect(a.limb).toBeGreaterThan(180); expect(a.limb).toBeLessThan(360); // waxing: the lit side faces west
  const w = await halves(page);
  expect(w.right, `right ${w.right} left ${w.left}`).toBeGreaterThan(w.left * 3);

  const b = await moonAt(page, WANING);
  expect(b.phase).toBeGreaterThan(0.6); expect(b.limb).toBeGreaterThan(0); expect(b.limb).toBeLessThan(180);
  const g = await halves(page);
  expect(g.left, `left ${g.left} right ${g.right}`).toBeGreaterThan(g.right * 2);
  expect(errors).toEqual([]);
});

test('a full Moon is whole; a Moon without limb_deg from the host is drawn whole, not shifted', async ({ page }) => {
  await open(page);
  await moonAt(page, FULL);
  const f = await halves(page);
  // the Moon is a picture (maria are darker than the highlands, the two limbs differ a little); a shaded half would be far darker
  expect(Math.abs(f.left - f.right) / Math.max(f.left, f.right)).toBeLessThan(0.5);
  // a host-supplied Moon with a phase and no bright limb: nothing to orient, so the whole disc
  await page.evaluate(() => {
    const el = document.querySelector('sky-view') as any;
    const m = el.bodies.find((b: any) => b.name === 'Moon');
    el.bodies = [{ id: 1, name: 'Moon', kind: 'moon', ra_deg: m.ra_deg, dec_deg: m.dec_deg, size_deg: 0.52, phase: 0.3 }];
    el.wasm.render();
  });
  const h = await halves(page);
  expect(Math.abs(h.left - h.right) / Math.max(h.left, h.right)).toBeLessThan(0.5);
});

test('the phase follows a horizon view: a waxing crescent in the south is lit on the right, in the night theme it is red only', async ({ page }) => {
  await open(page);
  await moonAt(page, WAXING, 'night');
  const png = decode(await page.locator('sky-view').screenshot());
  let bad = 0;
  for (let i = 0; i < png.data.length; i += 4) if (png.data[i + 1] > 2 || png.data[i + 2] > 2) bad++;
  expect(bad, 'night: no green or blue pixel on the Moon').toBe(0);
  // horizon mode at a place where the Moon is on the meridian
  const ok = await page.evaluate(async () => {
    const el = document.querySelector('sky-view') as any;
    el.theme = 'default';
    let lst = 0; el.addEventListener('sky-time', (e: CustomEvent) => { lst = e.detail.lst_deg ?? lst; });
    el.setPlace(50, 0);
    el.setTime('2000-01-10T18:00:00Z');
    const m0 = el.bodies.find((b: any) => b.name === 'Moon');
    // move the observer east or west until the Moon is on the meridian (its hour angle 0), south of the zenith at latitude 50:
    // there the zenith is celestial north, so the picture matches the chart's north-up and the crescent is lit on the right
    el.setPlace(50, m0.ra_deg - lst);
    el.viewMode = 'horizon';
    const m = el.bodies.find((b: any) => b.name === 'Moon');
    el.setView(m.ra_deg, m.dec_deg, 1.2);
    el.wasm.render();
    return el.viewMode;
  });
  expect(ok).toBe('horizon');
  const w = await halves(page);
  expect(w.right, `right ${w.right} left ${w.left}`).toBeGreaterThan(w.left * 1.5);
});
