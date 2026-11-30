// End-to-end and visual tests (009 research R8, 001 tests/e2e). Runs against the native devserver.
import { defineConfig, devices } from '@playwright/test';

// MB_PORT lets parallel runs (several worktrees, CI shards) use different ports; default 8787.
const port = process.env.MB_PORT ?? '8787';

export default defineConfig({
  testDir: 'tests/e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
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
    timeout: 600_000,
  },
  projects: [
    { name: 'desktop', use: { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 900 } } },
    { name: 'phone', use: { ...devices['Pixel 7'] } },
  ],
});
