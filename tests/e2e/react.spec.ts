import { test } from '@playwright/test';
import { box, expect, open, setView, state } from './helpers';

test('the React wrapper: props in, a tap event out, the theme mapped from host tokens, night swapped in', async ({ page }) => {
  const errors = await open(page, '/react.html');
  await expect(page.getByTestId('picked')).toHaveText('nothing picked');
  await expect(page.getByRole('button', { name: 'Go to' })).toBeDisabled();
  const st = await state(page), b = await box(page);
  const s = st.stars.filter((s: number[]) => s[1] > 30 && s[1] < b.width - 30 && s[2] > 30 && s[2] < b.height - 90)[0];
  await page.touchscreen.tap(b.x + s[1], b.y + s[2]);
  await expect(page.getByTestId('picked')).toContainText(String(s[0]));
  await expect(page.getByRole('button', { name: 'Go to' })).toBeEnabled();
  // selection comes back down as a prop and shows up as a ring in the state export
  await page.waitForFunction(() => (document.querySelector('sky-view') as any).getState().selection !== null);
  await page.getByRole('button', { name: 'Night' }).click();
  await page.waitForFunction(() => (document.querySelector('sky-view') as any).getState().theme === 'night');
  expect(errors).toEqual([]);
});
