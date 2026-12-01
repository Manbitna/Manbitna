// End-to-end and visual tests (009 research R8, 001 tests/e2e). Runs against the native devserver.
import { defineConfig, devices } from '@playwright/test';

// MANBITNA_PORT moves the devserver and the tests together (default 8787), for parallel checkouts.
const port = process.env.MANBITNA_PORT ?? '8787';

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
  webServer: {
    command: 'cargo run -q -p devserver',
    url: `http://localhost:${port}/design`,
    reuseExistingServer: !process.env.CI,
    // With DATABASE_URL_OWNER the devserver makes a fresh, seeded database for the run (the auth
    // suites need one); without it the design suite still runs and the auth suites skip.
    // The suites ask for codes from one address, so the devserver's per-IP limit (10 a minute by
    // default, like the Worker binding) is off here; crates/app/tests/us1.rs covers the limit.
    env: process.env.DATABASE_URL_OWNER ? { MANBITNA_FRESH_DATABASE: '1', MANBITNA_CODE_LIMIT: '0' } : { MANBITNA_CODE_LIMIT: '0' },
    timeout: 600_000,
  },
  projects: [
    { name: 'desktop', testIgnore: /next-session\.spec\.ts/, use: { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 900 } } },
    { name: 'phone', testIgnore: /next-session\.spec\.ts/, use: { ...devices['Pixel 7'] } },
    // The low-end Android on slow 4G of 003 SC-005 (the throttling itself is set by the spec, through the DevTools
    // protocol, which only Chromium has): it runs the teacher's next-session spec and nothing else.
    { name: 'slow-4g', testMatch: /next-session\.spec\.ts/, use: { ...devices['Pixel 7'] } },
  ],
});
