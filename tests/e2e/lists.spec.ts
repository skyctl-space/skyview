import { test, expect, Page } from '@playwright/test';
import { readFileSync } from 'node:fs';

// The demo's own objects and list: the form, the list, the JSON export and import. Names from a file are another person's text:
// they are cleaned and capped, never trusted as ids, and never stop the map (the same hostile strings as hostile-text.spec.ts).
test.use({ baseURL: 'http://127.0.0.1:18412' });

type L = { objects: { id: string; name: string; ra_deg: number; dec_deg: number }[]; list: string[]; next: number; path: boolean };
const lists = (page: Page) => page.evaluate(() => (window as any).demoState().lists as L);
const UUID = /^user:[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const LS = String.fromCharCode(0x2028), LONE = String.fromCharCode(0xd800);
const BADCHARS = new RegExp('[\\u0000-\\u001f\\u2028\\ud800]');

async function ready(page: Page) {
  await page.waitForFunction(() => document.body.dataset.pack === 'ready' && (window as any).demoState().layers.stars !== undefined);
}
async function start(page: Page) {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/index.html');
  await ready(page);
  await page.evaluate(() => localStorage.clear());
  await page.reload();
  await ready(page);
  await page.getByTestId('tab-lists').click();
  return errors;
}
const add = async (page: Page, name: string, ra: string, dec: string, unit = 'ra_hours') => {
  if (await page.getByTestId('object-form').isHidden()) await page.getByTestId('object-toggle').click();
  await page.getByTestId('object-name').fill(name);
  await page.getByTestId('object-ra').fill(ra);
  await page.getByTestId('object-dec').fill(dec);
  await page.getByTestId('object-unit').selectOption(unit);
  await page.getByTestId('object-add').click();
};

test('an object added by the form has a uuid id, is on the list, and a bare RA follows the chosen unit', async ({ page }) => {
  const errors = await start(page);
  await add(page, 'Hours one', '5.5', '10');
  await expect(page.getByTestId('list-msg')).toContainText('Added Hours one');
  await add(page, 'Degrees one', '5.5', '10', 'ra_deg');
  await expect(page.getByTestId('list-msg')).toContainText('Added Degrees one');
  const s = await lists(page);
  expect(s.objects.map((o) => o.name)).toEqual(['Hours one', 'Degrees one']);
  expect(s.objects[0].ra_deg).toBeCloseTo(82.5, 6);
  expect(s.objects[1].ra_deg).toBeCloseTo(5.5, 6);
  for (const o of s.objects) expect(o.id).toMatch(UUID);
  expect(s.list).toEqual(s.objects.map((o) => o.id));
  await expect(page.locator('#li-items li')).toHaveCount(2);
  expect(errors).toEqual([]);
});

test('the Add object form is one tap away, closed until asked, and closes after an add', async ({ page }) => {
  await start(page);
  await expect(page.getByTestId('object-form')).toBeHidden();
  await expect(page.getByTestId('object-toggle')).toHaveAttribute('aria-expanded', 'false');
  await page.getByTestId('object-toggle').click();
  await expect(page.getByTestId('object-name')).toBeFocused();
  await add(page, 'One', '1h', '1');
  await expect(page.getByTestId('object-form')).toBeHidden();
  await expect(page.getByTestId('list-count')).toHaveText('(1)');
});

test('a bad coordinate is refused with the reason and nothing is added', async ({ page }) => {
  await start(page);
  await add(page, 'Bad', '25h', '10');
  await expect(page.getByTestId('object-msg')).toContainText('RA');
  await add(page, 'Bad', '5h', '95');
  await expect(page.getByTestId('object-msg')).toContainText('Dec');
  expect((await lists(page)).objects).toEqual([]);
});

test('the list reorders, removes and survives a reload', async ({ page }) => {
  await start(page);
  await add(page, 'A', '1h', '1'); await add(page, 'B', '2h', '2'); await add(page, 'C', '3h', '3');
  await expect(page.locator('#li-items li')).toHaveCount(3);
  await page.getByRole('button', { name: 'Move up: C' }).click();
  await page.getByRole('button', { name: 'Remove: A' }).click();
  const names = async () => { const s = await lists(page); return s.list.map((id) => s.objects.find((o) => o.id === id)!.name); };
  await expect.poll(names).toEqual(['C', 'B']);
  await page.reload();
  await ready(page);
  expect(await names()).toEqual(['C', 'B']);
});

test('export then import: new ids, hostile text cleaned, ids from a file never kept', async ({ page }) => {
  const errors = await start(page);
  await add(page, 'Keep me', '5h35m17s', '-5 23 28');
  const [dl] = await Promise.all([page.waitForEvent('download'), page.getByTestId('list-export').click()]);
  const exported = JSON.parse(readFileSync((await dl.path())!, 'utf8'));
  expect(exported).toMatchObject({ format: 'skyview-list', version: 1 });
  expect(exported.objects[0].name).toBe('Keep me');
  const own = 'user:00000000-0000-4000-8000-000000000000';
  const evil = {
    format: 'skyview-list', version: 1,
    objects: [
      { id: 'dso:M 31', name: 'quote " here ' + LS + ' x', ra_deg: 10, dec_deg: 41 },
      { id: own, name: 'x'.repeat(50000), ra_deg: 20, dec_deg: 1, note: '</script><img src=x onerror=alert(1)>' },
      { id: '__proto__', name: 'lone ' + LONE + ' surrogate', ra_deg: 30, dec_deg: 2 },
      { name: 'out of range', ra_deg: 400, dec_deg: 0 },
      { name: 'nan', ra_deg: 'abc', dec_deg: 0 },
    ],
    list: { ids: ['dso:M 31', own, 'dso:M 13', '__proto__', 'user:ffffffff-0000-4000-8000-000000000000', 'dso:"},{"x":1'], labels: { 'dso:M 13': 'Hercules cluster', '__proto__': 'x' } },
  };
  await page.getByTestId('list-import').setInputFiles({ name: 'evil.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(evil)) });
  await expect(page.getByTestId('list-msg')).toContainText('Imported 3 objects');
  const s = await lists(page);
  expect(s.objects.length).toBe(4);
  for (const o of s.objects) {
    expect(o.id).toMatch(UUID);
    expect(o.id).not.toBe(own);
    expect(o.name.length).toBeLessThanOrEqual(120);
    expect(o.name).not.toMatch(BADCHARS);
  }
  // the list: the form's object, the three mapped objects (the file's ids are only keys into its own objects), and the plain dso id
  expect(s.list.length).toBe(5);
  expect(s.list).toContain('dso:M 13');
  expect(s.list.filter((id) => id.startsWith('user:')).every((id) => UUID.test(id))).toBe(true);
  expect(s.list.some((id) => id.includes('__proto__') || id.includes('"}') || id.includes('ffffffff'))).toBe(false);
  await expect(page.locator('#li-items li').nth(3).locator('.nm')).toContainText('Hercules cluster');
  for (const [body, why] of [['{"a":1}', 'not a skyview list'], ['nope', 'not JSON'], ['{"format":"skyview-list","version":9}', 'another version']] as const) {
    await page.getByTestId('list-import').setInputFiles({ name: 'x.json', mimeType: 'application/json', buffer: Buffer.from(body) });
    await expect(page.getByTestId('list-msg')).toContainText(why);
  }
  expect((await lists(page)).objects.length).toBe(4);
  expect(errors).toEqual([]);
});

test('Add to list takes the selected object, once', async ({ page }) => {
  await start(page);
  await page.fill('#q', 'M13');
  await page.locator('#results button').first().click();
  await page.getByTestId('add-to-list').click();
  await expect(page.getByTestId('list-msg')).toContainText('Added');
  await page.getByRole('tab', { name: 'Object' }).click();
  await page.getByTestId('add-to-list').click();
  await expect(page.getByTestId('list-msg')).toContainText('already');
  expect((await lists(page)).list).toEqual(['dso:NGC 6205']);
});
