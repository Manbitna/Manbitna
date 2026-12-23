// End-to-end and visual tests (009 research R8, 001 tests/e2e). Runs against the native devserver.
import { defineConfig, devices } from '@playwright/test';

// MANBITNA_PORT moves the devserver and the tests together (default 8787), for parallel checkouts.
const port = process.env.MANBITNA_PORT ?? '8787';

// Feature 010 (T014): the demo school has its own devserver, built with `--features demo` and started
// with MANBITNA_DEMO=1, so its suites run on their own:
//
//   MANBITNA_E2E_DEMO=1 MANBITNA_PORT=8857 npx playwright test --project demo --project demo-phone
//
// A demo run starts only the demo server, and a product run (the default) never builds the demo
// feature nor runs `tests/e2e/demo`. Both devservers write the same binary, so they are never started
// together. The demo suites create their own copies (every browser context picks a role and gets one),
// so they share no fixture people; the devserver lifts the per-address limit for them, because every
// test comes from one address.
const demoRun = process.env.MANBITNA_E2E_DEMO === '1';
const devserverBin = process.env.MANBITNA_DEVSERVER_BIN || undefined;
const rootEnv = devserverBin ? { MANBITNA_ROOT: process.env.MANBITNA_ROOT || process.cwd() } : {};

const productServer = {
  command: devserverBin ?? 'cargo run -q -p devserver',
  url: `http://localhost:${port}/design`,
  reuseExistingServer: !process.env.CI,
  // With DATABASE_URL_OWNER the devserver makes a fresh, seeded database for the run (the auth
  // suites need one); without it the design suite still runs and the auth suites skip.
  // The suites ask for codes from one address, so the devserver's per-IP limit (10 a minute by
  // default, like the Worker binding) is off here; crates/app/tests/us1.rs covers the limit.
  env: {
    ...rootEnv,
    // 045: no browser in the loop, the "PDF" is the document's HTML, so the suites can read it.
    PDF_FAKE: '1',
    ...(process.env.DATABASE_URL_OWNER ? { MANBITNA_FRESH_DATABASE: '1', MANBITNA_CODE_LIMIT: '0' } : { MANBITNA_CODE_LIMIT: '0' }),
  },
  timeout: 600_000,
};

const demoServer = {
  command: devserverBin ?? 'cargo run -q -p devserver --features demo',
  url: `http://localhost:${port}/`,
  reuseExistingServer: !process.env.CI,
  env: {
    ...rootEnv,
    MANBITNA_DEMO: '1',
    MANBITNA_FRESH_DATABASE: '1',
    MANBITNA_CODE_LIMIT: '0',
    MANBITNA_DEMO_COPIES_PER_HOUR: '100000',
    // The cleanup tick is the Worker's job; the suites erase on purpose when they need to.
    MANBITNA_DEMO_CLEANUP_SECONDS: '0',
  },
  timeout: 600_000,
};

export default defineConfig({
  testDir: 'tests/e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  // One retry in CI absorbs timing noise on shared runners; a test that needs it is reported as flaky.
  retries: process.env.CI ? 1 : 0,
  // Screenshot baselines are made and compared only in the official Playwright container (CI and the
  // visual-baselines workflow). Elsewhere every behaviour test still runs; pixel comparisons are skipped.
  ignoreSnapshots: process.env.VISUAL !== '1',
  reporter: [['list']],
  expect: { toHaveScreenshot: { maxDiffPixelRatio: 0.002 } },
  use: {
    baseURL: `http://localhost:${port}`,
    trace: 'off',
    locale: 'ar-DZ',
  },
  webServer: demoRun ? demoServer : productServer,
  projects: demoRun
    ? [
        { name: 'demo', testMatch: /demo\/.*\.spec\.ts/, use: { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 900 } } },
        { name: 'demo-phone', testMatch: /demo\/.*\.spec\.ts/, use: { ...devices['Pixel 7'] } },
      ]
    : [
        // The offline register spec of 004 (research R5) runs on the phone and in WebKit only: it sets the browser offline
        // and the register is a phone journey, so the desktop project leaves it out.
        // Chromium smooths text with coloured subpixels only on some runs, which moved the director band screenshot by 174
        // pixels with no change on the page. Grayscale always is what the baselines hold.
        {
          name: 'desktop',
          testIgnore: [/next-session\.spec\.ts/, /attendance-offline\.spec\.ts/, /\/demo\//],
          use: { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 900 }, launchOptions: { args: ['--disable-lcd-antialiasing'] } },
        },
        { name: 'phone', testIgnore: [/next-session\.spec\.ts/, /\/demo\//], use: { ...devices['Pixel 7'] } },
        // Safari for iPhone (feature 004 T008, research R5): the same offline spec in WebKit with an iPhone, which has no
        // Background Sync, so a queued register waits for the page or the installed app to be opened again. It runs that spec
        // and nothing else, so no other suite needs the WebKit browser.
        { name: 'webkit', testMatch: /attendance-offline\.spec\.ts/, use: { ...devices['iPhone 14'] } },
        // The low-end Android on slow 4G of 003 SC-005 (the throttling itself is set by the spec, through the DevTools
        // protocol, which only Chromium has): it runs the teacher's next-session spec and nothing else.
        { name: 'slow-4g', testMatch: /next-session\.spec\.ts/, use: { ...devices['Pixel 7'] } },
      ],
});
