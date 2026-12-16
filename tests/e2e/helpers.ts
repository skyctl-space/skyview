import { expect, Page } from '@playwright/test';
import { PNG } from 'pngjs';

export async function open(page: Page, path = '/index.html') {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  await page.goto(path);
  await page.waitForFunction(() => { const s = document.querySelector('sky-view') as any; return s && s.wasm && s.wasm.star_count() > 0; });
  return errors;
}
export const state = (page: Page, sel = 'sky-view') => page.evaluate((s) => (document.querySelector(s) as any).getState(), sel);
export const setView = (page: Page, ra: number, dec: number, fov: number, sel = 'sky-view') => page.evaluate(([s, a, b, c]) => { const el = document.querySelector(s as string) as any; el.setView(a, b, c); el.wasm.render(); }, [sel, ra, dec, fov] as const);
export const box = async (page: Page, sel = 'sky-view') => (await page.locator(sel).first().boundingBox())!;
/** decode a PNG screenshot into raw RGBA */
export const decode = (buf: Buffer) => PNG.sync.read(buf);
export function pixel(img: PNG, x: number, y: number) { const i = (y * img.width + x) * 4; return [img.data[i], img.data[i + 1], img.data[i + 2]]; }
export { expect };
