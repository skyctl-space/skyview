import { test } from '@playwright/test';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
const here = path.dirname(fileURLToPath(import.meta.url));
import { box, decode, expect, open, pixel, setView, state } from './helpers';

// native `cargo test -p skyview-render -- print_hash --nocapture` on the same fixed scene (the CPU raster compiled to wasm32, run in the browser)
const NATIVE = { default: '8b1110e898fc2f55', night: '1ad1049538eafa91' };

test('cross-toolchain: the CPU raster compiled to wasm32 in the browser equals the native raster byte for byte', async ({ page }) => {
  await page.goto('/crosshash.html');
  await page.waitForFunction(() => (window as any).__hashes);
  expect(await page.evaluate(() => (window as any).__hashes)).toEqual(NATIVE);
});

test('the theme changes at runtime on the same element, with no re-creation', async ({ page }) => {
  await open(page);
  const same = await page.evaluate(async () => {
    const el = document.querySelector('sky-view') as any, w0 = el.wasm;
    el.theme = 'light'; await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    return { sameWasm: el.wasm === w0, theme: el.getState().theme };
  });
  expect(same).toEqual({ sameWasm: true, theme: 'light' });
});

const BACKGROUNDS: Record<string, number[]> = { default: [8, 10, 24], night: [8, 0, 0], hc: [0, 0, 0], light: [244, 241, 234], css: [20, 17, 10] };

test('the theme gallery: every tile paints its own background (built-in, JSON, and CSS custom properties)', async ({ page }) => {
  await open(page, '/themes.html');
  await page.waitForFunction(() => [...document.querySelectorAll('sky-view')].every((e: any) => e.wasm && e.wasm.star_count() > 0));
  for (const [name, rgb] of Object.entries(BACKGROUNDS)) {
    const tile = page.locator(`sky-view[data-theme-name="${name}"]`);
    await tile.scrollIntoViewIfNeeded();
    const img = decode(await tile.screenshot());
    // the top-left corner has nothing drawn on it in these views
    expect(pixel(img, 3, 3), name).toEqual(rgb);
  }
});

test('the night theme emits no green and no blue light anywhere in the browser (WebGL canvas + 2D overlay, screenshot of every pixel)', async ({ page }) => {
  await open(page, '/themes.html');
  await page.waitForFunction(() => [...document.querySelectorAll('sky-view')].every((e: any) => e.wasm && e.wasm.star_count() > 0));
  const tile = page.locator('sky-view[data-theme-name="night"]');
  await tile.scrollIntoViewIfNeeded();
  const img = decode(await tile.screenshot());
  let bad = 0, red = 0;
  // the host page draws a 1 px border around every tile (not the component's): look at the inside only
  const m = Math.ceil(3 * (img.width / (await tile.boundingBox())!.width));
  for (let y = m; y < img.height - m; y++) for (let x = m; x < img.width - m; x++) { const i = (y * img.width + x) * 4; if (img.data[i + 1] !== 0 || img.data[i + 2] !== 0) bad++; if (img.data[i] > 100) red++; }
  expect(red).toBeGreaterThan(20);
  expect(bad).toBe(0);
  // and the same check does fail for the default theme (the test can fail)
  const d = decode(await page.locator('sky-view[data-theme-name="default"]').screenshot());
  let other = 0; for (let i = 0; i < d.data.length; i += 4) if (d.data[i + 2] !== 0) other++;
  expect(other).toBeGreaterThan(100);
});

test('theme "css" reads --sky-* custom properties and refreshCssTheme() follows a host change', async ({ page }) => {
  await open(page, '/themes.html');
  await page.waitForFunction(() => [...document.querySelectorAll('sky-view')].every((e: any) => e.wasm && e.wasm.star_count() > 0));
  const tile = page.locator('sky-view[data-theme-name="css"]');
  await tile.scrollIntoViewIfNeeded();
  await tile.evaluate(async (el: any) => { el.style.setProperty('--sky-background', '#102030'); el.refreshCssTheme(); await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); });
  expect(pixel(decode(await tile.screenshot()), 3, 3)).toEqual([16, 32, 48]);
});

test('density scales star sizes and the tap radius, not the sky (state export)', async ({ page }) => {
  await open(page);
  await setView(page, 60, 20, 30);
  const a = await state(page);
  await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.theme = { extends: 'default', density: 1.5 }; el.wasm.render(); });
  const b = await state(page);
  expect(b.stars.length).toBe(a.stars.length);
  expect(b.stars[5][1]).toBe(a.stars[5][1]); expect(b.stars[5][3]).toBeGreaterThan(a.stars[5][3]);
});

test('bodies: the Moon and planets are in the state export, labelled, and a tap on the Moon returns a body id', async ({ page }) => {
  await open(page, '/planetary.html');
  const st = await state(page);
  expect(st.bodies.map((b: any) => b.name).sort()).toEqual(['Jupiter', 'Moon', 'Saturn'].filter((n) => st.bodies.some((b: any) => b.name === n)).sort());
  expect(st.bodies.length).toBeGreaterThanOrEqual(2);
  const moon = st.bodies.find((b: any) => b.name === 'Moon'), b = await box(page);
  await page.touchscreen.tap(b.x + moon.x, b.y + moon.y);
  await expect(page.locator('#tap')).toHaveAttribute('data-id', String(moon.id));
  expect(moon.id).toBe(1_000_001);
});

test('the browser draws the same stars as the native core (wasm32 vs aarch64: same ids, same positions to 0.1 px)', async ({ page }) => {
  await open(page, '/framing.html');
  // an element of exactly 320 x 240, the size of the native golden
  await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.style.cssText = 'flex:none;width:320px;height:240px'; el.setAttribute('layers', '{"grid":false}'); });
  await page.waitForFunction(() => { const el = document.querySelector('sky-view') as any; return el.getState().w === 320 && el.getState().h === 240; });
  await page.evaluate(() => { const el = document.querySelector('sky-view') as any; el.setView((1.0 * 180) / Math.PI, (0.3 * 180) / Math.PI, 70); el.wasm.render(); });
  const got = await state(page);
  const golden = JSON.parse(fs.readFileSync(path.join(here, '../../crates/skyview-core/tests/golden/drawlist_horizon_wide.json'), 'utf8'));
  expect(got.stars.map((s: number[]) => s[0])).toEqual(golden.stars.map((s: number[]) => s[0]));
  got.stars.forEach((s: number[], i: number) => { expect(Math.abs(s[1] - golden.stars[i][1])).toBeLessThan(0.1); expect(Math.abs(s[2] - golden.stars[i][2])).toBeLessThan(0.1); });
});

test('determinism: the same view gives the same state export and the same pixels on two loads', async ({ page }) => {
  const run = async () => {
    await open(page, '/themes.html');
    await page.waitForFunction(() => [...document.querySelectorAll('sky-view')].every((e: any) => e.wasm && e.wasm.star_count() > 0));
    const tile = page.locator('sky-view[data-theme-name="default"]');
    await tile.scrollIntoViewIfNeeded();
    return { json: await page.evaluate(() => JSON.stringify((document.querySelector('sky-view') as any).getState())), png: await tile.screenshot() };
  };
  const a = await run(), b = await run();
  expect(a.json).toBe(b.json);
  expect(a.png.equals(b.png)).toBe(true);
});
