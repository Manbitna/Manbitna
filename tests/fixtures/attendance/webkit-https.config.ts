import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: '../../e2e',
  testMatch: '**/attendance-offline.spec.ts',
  outputDir: '/results',
  workers: 1,
  reporter: 'line',
  use: { locale: 'ar-DZ' },
  projects: [{ name: 'webkit', use: { ...devices['iPhone 14'], baseURL: 'https://localhost:9443' } }],
});
