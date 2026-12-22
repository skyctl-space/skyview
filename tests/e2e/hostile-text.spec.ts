import { test, expect, Page } from '@playwright/test';

// Text that other people wrote (an object's name, from an import or a list) must never freeze the map (security review F3): the
// names go into JSON with a quote, a backslash, a newline, control characters, U+2028, a lone surrogate, a very long string and a
// string that looks like JSON; the frame loop keeps running, the state export parses, and nothing is injected.
test.use({ baseURL: 'http://127.0.0.1:18412' });

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  return errors;
}

const NAMES = [
  'quote " here',
  'back \\ slash',
  'new\nline and\rreturn',
  'ctrl \u0001\u001f\u007f',
  'sep   ',
  'lone \ud800 surrogate',
  'x'.repeat(50_000),
  '"},{"id":999,"text":"injected',
  '</script><img src=x onerror=alert(1)>',
];

test('an object named with quotes, backslashes, control characters or JSON never stops the frame loop', async ({ page }) => {
  const errors = await start(page);
  await page.evaluate(() => {
    (window as any).skyErrors = [];
    (window as any).views = 0;
    const e = document.querySelector('sky-view') as any;
    e.addEventListener('sky-error', (ev: any) => (window as any).skyErrors.push(ev.detail.message));
    e.addEventListener('sky-view', () => (window as any).views++);
  });
  for (const [i, name] of NAMES.entries()) {
    await page.evaluate(([n, k]) => {
      const e = document.querySelector('sky-view') as any;
      // a lone surrogate may be refused by the JSON parser at the boundary: a refusal is fine, a frozen map is not
      try { e.setUserObjects([{ id: `user:h${k}`, name: n, ra_deg: 83.8, dec_deg: -5.4, size_arcmin: 30 }]); } catch { /* refused */ }
      e.layers = { user_objects: true, deep_sky_labels: true };
      e.setView(83.8 + 0.1 * (Number(k) + 1), -5.4, 8);
    }, [name, String(i)] as const);
    // the loop is alive: the frame for the new view is drawn (the draw list's centre moves), and the draw list parses
    // (expect.poll gives up after 5 s by default: on a loaded runner one software-GL frame with the 50 000-character name can take longer, so it waits
    // for the condition with a deadline far past any real frame, still inside the test's own 90 s)
    await expect.poll(() => page.evaluate(() => (document.querySelector('sky-view') as any).getView().ra_deg as number), { timeout: 60_000 }).toBeCloseTo(83.8 + 0.1 * (i + 1), 1);
    const st = await page.evaluate(() => (document.querySelector('sky-view') as any).getState());
    expect(Array.isArray(st.labels)).toBe(true);
    expect(st.labels.filter((l: any) => l.id === 999)).toEqual([]);
  }
  expect(await page.evaluate(() => (window as any).skyErrors)).toEqual([]);
  expect(errors).toEqual([]);
});
