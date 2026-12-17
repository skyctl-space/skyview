import { defineConfig, devices } from '@playwright/test';
// The static pages are served for the duration of the test run only (Playwright starts and stops the server).
export default defineConfig({
  testDir: './tests/e2e',
  timeout: 90_000,
  workers: 1,
  reporter: [['list']],
  // the demo opens with a fuller sky (ground, meridian, RA/Dec grid); the older tests were written against the component's own defaults, so they start
  // from them (tests/e2e/component-layers.json); site-defaults.spec.ts starts clean and tests the demo's own
  use: { baseURL: 'http://127.0.0.1:18411', locale: 'en-US', storageState: 'tests/e2e/component-layers.json' },
  webServer: [
    { command: 'python3 scripts/serve.py 18411', url: 'http://127.0.0.1:18411/ping', reuseExistingServer: false, timeout: 20_000 },
    // the packaged demo (scripts/package-demo.sh), served as plain static files, exactly as a Pi or GitHub Pages would
    // (a longer listen queue than Python's 5: the page asks for its pack files all at once, and macOS resets the connections that do not fit)
    { command: `python3 -c "import runpy, socketserver; socketserver.TCPServer.request_queue_size = 128; runpy.run_module('http.server', run_name='__main__')" 18412 --bind 127.0.0.1 --directory demo-dist`, url: 'http://127.0.0.1:18412/index.html', reuseExistingServer: false, timeout: 20_000 },
  ],
  projects: [
    // phone-sized touch viewport on Chromium (pinch is simulated through the DevTools protocol); software GL so it runs anywhere
    { name: 'chromium-phone', use: { ...devices['Pixel 7'], launchOptions: { args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] } } },
    // WebKit is the engine of every iPhone browser: the closest we can get without a phone (NOT the same as iOS Safari's GPU path)
    { name: 'webkit-iphone', use: { ...devices['iPhone 13'] } },
  ],
});
