import { test } from '@playwright/test';
import * as fs from 'node:fs';
import { open } from './helpers';

// Not a pass/fail test: records the numbers (BENCH=1 npx playwright test bench). Headless desktop numbers are NOT iPhone numbers.
test.skip(!process.env.BENCH, 'set BENCH=1');
test('benchmark the scene', async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page, '/index.html');
  await page.evaluate(() => (window as any).__bench());
  await page.waitForFunction(() => (window as any).__results.done && (window as any).__sent !== undefined, undefined, { timeout: 100_000 });
  console.log('SENT', await page.evaluate(() => (window as any).__sent), await page.getByTestId('status').textContent());
  const r = await page.evaluate(() => (window as any).__results);
  fs.mkdirSync('test-results', { recursive: true });
  fs.writeFileSync(`test-results/bench-${info.project.name}.json`, JSON.stringify(r, null, 1));
  console.log('BENCH', info.project.name, JSON.stringify(r));
});
