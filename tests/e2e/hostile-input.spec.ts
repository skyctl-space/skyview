import { test, expect, Page } from '@playwright/test';

// Security review F6, F7, F8, F17 and the credits link (issue #35): what the host and a manifest hand in cannot break the component.
// The demo is served from the packaged folder, as a static host would.
test.use({ baseURL: 'http://127.0.0.1:18412' });

async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
  return errors;
}

test('no_setter_accepts_a_non_finite_number: each one throws and the state stays as it was', async ({ page }) => {
  const errors = await start(page);
  const r = await page.evaluate(() => {
    const el = document.querySelector('sky-view') as any;
    el.setView(83.8, -5.4, 20);
    el.setSite(45, 100);
    el.wasm.set_mount(10, 20);
    el.wasm.set_fov_rect(2, 1, 0);
    el.wasm.render();
    const before = JSON.stringify([el.wasm.view_json(), el.getState().crosshair, el.getState().fovRect ?? null]);
    const bad = [NaN, Infinity, -Infinity];
    const calls: [string, (v: number) => void][] = [
      ['set_view', (v) => el.wasm.set_view(v, 0, 10)], ['set_view', (v) => el.wasm.set_view(0, v, 10)], ['set_view', (v) => el.wasm.set_view(0, 0, v)],
      ['set_view_altaz', (v) => el.wasm.set_view_altaz(v, 0, 10)], ['set_fov_rect', (v) => el.wasm.set_fov_rect(v, 1, 0)],
      ['set_fov_rect', (v) => el.wasm.set_fov_rect(1, v, 0)], ['set_fov_rect', (v) => el.wasm.set_fov_rect(1, 1, v)],
      ['set_mount', (v) => el.wasm.set_mount(v, 0)], ['set_mount', (v) => el.wasm.set_mount(0, v)], ['set_site', (v) => el.wasm.set_site(v, 0)],
      ['set_site', (v) => el.wasm.set_site(0, v)], ['set_epoch_jd', (v) => el.wasm.set_epoch_jd(v)], ['resize', (v) => el.wasm.resize(v, 100, 1)],
      ['setSurveyLook', (v) => el.setSurveyLook(1, { opacity: v })], ['set_survey_look', (v) => el.wasm.set_survey_look(1, 1, 1, v, 1, 1, 1, 60, 30)],
      ['setSite (element)', (v) => el.setSite(v, 0)], ['setView (element)', (v) => el.setView(v, 0, 10)],
    ];
    const accepted: string[] = [];
    for (const [name, f] of calls) for (const v of bad) { try { f(v); accepted.push(`${name}(${v})`); } catch { /* refused: expected */ } }
    try { el.wasm.set_mag_limit(Infinity); accepted.push('set_mag_limit(Infinity)'); } catch { /* refused */ }
    el.wasm.render();
    const after = JSON.stringify([el.wasm.view_json(), el.getState().crosshair, el.getState().fovRect ?? null]);
    return { accepted, same: before === after, state: typeof el.getState() };
  });
  expect(r.accepted).toEqual([]);
  expect(r.same).toBe(true);
  expect(errors).toEqual([]);
});

test('a mount attribute that is not two numbers warns and the frame loop and getState go on', async ({ page }) => {
  const errors = await start(page);
  const warned = await page.evaluate(async () => {
    const el = document.querySelector('sky-view') as any;
    const warnings: string[] = []; const w = console.warn; console.warn = (...a) => { warnings.push(a.join(' ')); };
    el.setAttribute('mount', '10,x'); // the second is not a number: NaN
    el.setAttribute('fov-rect', 'x,1');
    console.warn = w;
    el.wasm.render();
    return { warnings, state: !!el.getState() };
  });
  expect(warned.warnings.length).toBe(2);
  expect(warned.state).toBe(true);
  expect(errors).toEqual([]);
});

test('an_oversized_json_is_refused_before_parsing: the element throws, the previous state stays, the page lives', async ({ page }) => {
  const errors = await start(page);
  const r = await page.evaluate(() => {
    const el = document.querySelector('sky-view') as any;
    el.setUserObjects([{ id: 'user:ok', name: 'Kept', ra_deg: 10, dec_deg: 10 }]);
    const big = [{ id: 'user:big', name: 'x'.repeat(4 * 1024 * 1024), ra_deg: 1, dec_deg: 1 }];
    let objects = 'accepted'; try { el.setUserObjects(big); } catch (e) { objects = String(e); }
    let list = 'accepted'; try { el.setList({ ids: ['dso:' + 'x'.repeat(600 * 1024)] }); } catch (e) { list = String(e); }
    let theme = 'accepted'; try { el.theme = { extends: 'night', font_family: 'x'.repeat(70 * 1024) }; } catch (e) { theme = String(e); }
    return { objects, list, theme, kept: el.search('Kept', 3).some((h: any) => h.kind === 'user') };
  });
  expect(r.objects).toContain('at most');
  expect(r.list).toContain('at most');
  expect(r.kept).toBe(true);
  expect(errors.filter((e) => !e.includes('at most'))).toEqual([]);
});

test('a bad list handed in before connecting is not remembered: reconnecting the element still resolves ready (F8)', async ({ page }) => {
  await start(page);
  const r = await page.evaluate(async () => {
    const el = document.querySelector('sky-view') as any;
    let threw = false;
    try { el.setUserObjects([{ id: 'nope', name: 'Bad', ra_deg: 1, dec_deg: 1 }]); } catch { threw = true; }
    const warnings: string[] = []; const w = console.warn; console.warn = (...a) => { warnings.push(a.join(' ')); };
    const parent = el.parentElement, next = el.nextSibling;
    el.remove(); parent.insertBefore(el, next);
    await Promise.race([el.ready, new Promise((_, no) => setTimeout(() => no('ready did not resolve'), 15000))]);
    console.warn = w;
    return { threw, bad: el.search('Bad', 3).some((h: any) => h.kind === 'user'), warnings };
  });
  expect(r.threw).toBe(true);
  expect(r.bad).toBe(false);
});

test('a_manifest_with_a_javascript_url_shows_no_link: only https addresses become links in the credits', async ({ page }) => {
  await page.route('**/pack/manifest.json', async (route) => {
    const res = await route.fetch();
    const m = await res.json();
    m.sources[0].url = 'javascript:window.__pwned=1';
    if (m.sources[1]) m.sources[1].url = 'data:text/html,<script>window.__pwned=2</script>';
    if (m.sources[2]) m.sources[2].url = 'https://example.org/ok';
    await route.fulfill({ response: res, json: m });
  });
  const errors = await start(page);
  await page.getByTestId('credits-open').click();
  const hrefs = await page.locator('#cr-sources a').evaluateAll((as) => as.map((a) => a.getAttribute('href')));
  expect(hrefs.length).toBeGreaterThan(0);
  expect(hrefs.filter((h) => h && !h.startsWith('https:'))).toEqual([]);
  expect(hrefs[0]).toBeNull();
  await page.locator('#cr-sources a').first().click({ force: true }).catch(() => {});
  expect(await page.evaluate(() => (window as any).__pwned)).toBeUndefined();
  expect(errors.filter((e) => !e.includes('javascript:'))).toEqual([]);
});

test('the demo carries a Content-Security-Policy and it is never violated while the panels open', async ({ page }) => {
  const errors = await start(page);
  const csp = await page.locator('meta[http-equiv="Content-Security-Policy"]').getAttribute('content');
  expect(csp).toContain("default-src 'none'");
  expect(csp).not.toMatch(/script-src[^;]*unsafe-inline/);
  expect(csp).not.toContain('*');
  for (const name of ['Object', 'Lists', 'Field']) await page.getByRole('tab', { name, exact: true }).click().catch(() => {});
  await page.getByTestId('credits-open').click();
  expect(errors.filter((e) => /Content Security Policy|Refused to/i.test(e))).toEqual([]);
});

test.describe('Use my location', () => {
  test.use({ permissions: ['geolocation'], geolocation: { latitude: 48.8566, longitude: 2.3522 } });
  test('the_site_is_never_in_the_url_or_in_storage: not in the address, not in the hash, not stored unless the box is ticked', async ({ page }) => {
    await start(page);
    await page.getByRole('tab', { name: 'Site' }).click();
    await page.getByTestId('geo-button').click();
    await expect(page.locator('#s-lat')).toHaveValue('48.86');
    const where = async () => page.evaluate(() => ({ href: location.href, store: JSON.stringify(Object.entries(localStorage)) + JSON.stringify(Object.entries(sessionStorage)) }));
    let w = await where();
    for (const v of ['48.8', '2.35', 's-lat']) expect(w.href).not.toContain(v);
    expect(w.store).not.toMatch(/48\.8|2\.35/);
    await page.getByTestId('site-remember').check();
    w = await where();
    for (const v of ['48.8', '2.35']) expect(w.href).not.toContain(v);
  });
});
