// The Moon and the planets are drawn as pictures (bodies.webp), and stay red only at night.
import { test } from '@playwright/test';
import { decode, expect, open } from './helpers';

const BODIES = [
  { id: 1, name: 'Luna', kind: 'moon', ra_deg: 60, dec_deg: 20, size_deg: 4, phase: 0.6, limb_deg: 270 },
  { id: 2, name: 'Saturno', kind: 'planet', image: 'saturn', ra_deg: 52, dec_deg: 20, size_deg: 2 },
  { id: 3, name: 'Jupiter', kind: 'planet', ra_deg: 68, dec_deg: 20, size_deg: 2 },
];

for (const theme of ['default', 'night']) {
  test(`the pictures of the Moon and planets in the ${theme} theme`, async ({ page }, info) => {
    const errors = await open(page);
    await page.evaluate(([bodies, theme]) => {
      const s = document.querySelector('sky-view') as any;
      s.removeAttribute('mount'); s.removeAttribute('fov-rect');
      s.theme = theme; s.bodies = bodies; s.setView(60, 20, 30);
    }, [BODIES, theme] as const);
    // the Moon's picture is there when its disc is not one flat colour
    const patch = async () => {
      const png = decode(await page.locator('sky-view').screenshot());
      const scale = png.width / (await page.locator('sky-view').boundingBox())!.width;
      const [x, y, r] = await page.evaluate(() => { const b = (document.querySelector('sky-view') as any).getState().bodies[0]; return [b.x, b.y, b.r]; });
      const reds: number[] = [];
      let notRed = 0;
      for (let dy = -r; dy <= r; dy++) for (let dx = -r; dx <= r; dx++) {
        if (dx * dx + dy * dy > 0.8 * r * r) continue;
        const i = (Math.round((y + dy) * scale) * png.width + Math.round((x + dx) * scale)) * 4;
        reds.push(png.data[i]);
        if (png.data[i + 1] > 0 || png.data[i + 2] > 0) notRed++;
      }
      return { shades: new Set(reds).size, notRed };
    };
    await expect.poll(async () => (await patch()).shades).toBeGreaterThan(20);
    if (theme === 'night') expect((await patch()).notRed).toBe(0);
    await info.attach(`bodies-${theme}`, { body: await page.locator('sky-view').screenshot(), contentType: 'image/png' });
    if (process.env.SHOTS) await page.locator('sky-view').screenshot({ path: `${process.env.SHOTS}/bodies-${theme}-${info.project.name}.png` });
    expect(errors).toEqual([]);
  });
}
