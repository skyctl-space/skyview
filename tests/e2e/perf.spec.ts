// Recorded numbers, not gates (docs/testing.md, "Frame time and first load"): the frame time of a fixed pan and zoom, the bytes of the first load,
// and the order the pack files are asked for. Only the order is asserted: it is deterministic. The numbers go to the test output and, as
// annotations, to the report; copy them into docs/testing.md when the machine is quiet. Software GL (Chromium) and WebKit on a laptop say
// nothing about a phone's GPU: they are a budget to watch, not a promise.
import { test, expect } from '@playwright/test';

const DEMO = 'http://127.0.0.1:18412/index.html';

test('the pack loads coarse first and the first load is measured', async ({ page }, info) => {
  const sizes = new Map<string, number>();
  const order: string[] = [];
  page.on('request', (r) => { const u = new URL(r.url()); if (u.pathname.includes('/pack/')) order.push(u.pathname.split('/').pop()!); });
  page.on('response', async (r) => {
    try { sizes.set(new URL(r.url()).pathname, (await r.body()).length); } catch { /* a response without a body */ }
  });
  await page.goto(DEMO);
  await page.waitForFunction(() => document.body.dataset.pack === 'ready', null, { timeout: 120_000 });
  await page.waitForFunction(() => (document.querySelector('sky-view') as any).tileStats.ready > 0, null, { timeout: 120_000 });
  await page.waitForTimeout(1500);
  const at = (n: string) => order.indexOf(n);
  expect(at('manifest.json')).toBeGreaterThanOrEqual(0);
  // the coarse base file comes before the finer ones (the manifest's order), and the fine files are asked for after the first frame
  expect(at('tiles-sky-0.svt')).toBeGreaterThanOrEqual(0);
  if (at('tiles-sky-1.svt') >= 0) expect(at('tiles-sky-0.svt')).toBeLessThan(at('tiles-sky-1.svt'));
  if (at('tiles-sky-2.svt') >= 0) expect(at('tiles-sky-1.svt')).toBeLessThan(at('tiles-sky-2.svt'));
  let total = 0; const rows: string[] = [];
  for (const [p, n] of sizes) { total += n; rows.push(`${p.split('/').slice(-2).join('/')}: ${n}`); }
  const pack = [...sizes].filter(([p]) => p.includes('/pack/')).reduce((a, [, n]) => a + n, 0);
  const msg = `first load (${info.project.name}): ${(total / 1024).toFixed(0)} KiB over ${sizes.size} files, pack ${(pack / 1024).toFixed(0)} KiB (uncompressed, as python http.server sends); order ${order.join(', ')}`;
  console.log(msg); info.annotations.push({ type: 'first-load', description: msg });
  console.log(rows.sort().join('\n'));
});

test('frame time of a fixed pan and zoom is recorded', async ({ page }, info) => {
  test.slow(); // software GL on a CI runner takes longer than the default for the recorded frames
  await page.goto(DEMO);
  await page.waitForFunction(() => document.body.dataset.pack === 'ready', null, { timeout: 120_000 });
  await page.waitForTimeout(3000);
  const r = await page.evaluate(async () => {
    const s = document.querySelector('sky-view') as any;
    const frames = () => new Promise<number>((res) => requestAnimationFrame((t) => res(t)));
    const run = async (name: string, steps: number, move: (i: number) => void) => {
      const dts: number[] = []; let last = await frames();
      for (let i = 0; i < steps; i++) { move(i); const t = await frames(); dts.push(t - last); last = t; }
      dts.sort((a, b) => a - b);
      const q = (p: number) => dts[Math.min(dts.length - 1, Math.floor(p * dts.length))];
      return { name, frames: dts.length, median: +q(0.5).toFixed(1), p95: +q(0.95).toFixed(1), worst: +dts[dts.length - 1].toFixed(1) };
    };
    const out = [];
    s.setView(83.8, -5.4, 60);
    await frames();
    out.push(await run('pan at 60 deg field', 120, (i) => s.setView(83.8 + i * 1.5, -5.4, 60)));
    s.setView(10.68, 41.27, 20);
    out.push(await run('zoom 20 deg to 0.3 deg on M31', 120, (i) => s.setView(10.68, 41.27, 20 * Math.pow(0.3 / 20, i / 119))));
    out.push(await run('zoom 0.3 deg to 20 deg on M31', 120, (i) => s.setView(10.68, 41.27, 0.3 * Math.pow(20 / 0.3, i / 119))));
    return out;
  });
  for (const x of r) {
    const msg = `frame time (${info.project.name}) ${x.name}: median ${x.median} ms, p95 ${x.p95} ms, worst ${x.worst} ms over ${x.frames} frames`;
    console.log(msg); info.annotations.push({ type: 'frame-time', description: msg });
  }
  // sanity only: the page drew something and did not stall for seconds
  for (const x of r) expect(x.worst).toBeLessThan(5000);
});
