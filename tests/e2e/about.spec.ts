import { test, expect } from '@playwright/test';

// The About block of the credits panel: the SkyCtl mark (really loaded), the links (open elsewhere, without leaking the page), the favicon.
test.use({ baseURL: 'http://127.0.0.1:18412' });

test('About shows the SkyCtl mark and two safe links, and the page has the mark as its icon', async ({ page }) => {
  await page.goto('/index.html');
  await page.waitForFunction(() => document.body.dataset.pack === 'ready');
  await page.getByTestId('credits-open').click();
  const mark = page.getByTestId('about-mark');
  await expect(mark).toBeVisible();
  expect(await mark.evaluate((e) => getComputedStyle(e).maskImage || getComputedStyle(e).webkitMaskImage)).toContain('brand/skyctl-mark.svg');
  expect((await page.request.get('/brand/skyctl-mark.svg')).ok()).toBe(true);
  for (const id of ['about-source', 'about-org']) {
    const a = page.getByTestId(id);
    await expect(a).toHaveAttribute('href', /^https:\/\/github\.com\/skyctl-space/);
    await expect(a).toHaveAttribute('rel', /noopener/);
    await expect(a).toHaveAttribute('target', '_blank');
  }
  await expect(page.locator('link[rel="icon"]')).toHaveAttribute('href', 'brand/favicon.svg');
  const r = await page.request.get('/brand/favicon.svg');
  expect(r.ok()).toBe(true);
  expect(await r.text()).toContain('<svg');
});
