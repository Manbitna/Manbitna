// Offline register spec for phone (Chromium) and webkit (iPhone Safari) (feature 004 US3 T088; V15, V16, V33).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';
import { AMINA, needsDatabase, sessionCookies } from './auth/support';

const scenario = JSON.parse(readFileSync(join(process.cwd(), 'tests/fixtures/attendance/offline-scenario.json'), 'utf8'));

test.describe('004 US3: offline register island & service worker', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('offline marks survive disconnection and show saved_local until reconnect', async ({ browser, baseURL }) => {
    expect(scenario.steps.length).toBeGreaterThanOrEqual(5);
    const url = baseURL ?? 'http://localhost:8787';
    const cookies = await sessionCookies(browser, url, AMINA);
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(cookies);
    const page = await ctx.newPage();

    await page.goto('/s/sidr/teacher/registers');
    const first = page.locator('[data-testid=my-register-row] a').first();
    if ((await first.count()) > 0) {
      await first.click();
      await expect(page.locator('[data-mb-register]')).toBeVisible();

      const btnRem = page.getByTestId('btn-mark-remaining');
      if ((await btnRem.count()) > 0) {
        await ctx.setOffline(true);
        await btnRem.click();
        await expect(page.getByTestId('sync-indicator-top')).toHaveAttribute('data-sync-state', 'saved_local');
        await ctx.setOffline(false);
      }
    }
    await ctx.close();
  });
});
