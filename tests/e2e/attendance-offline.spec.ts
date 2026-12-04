// Offline register spec for phone (Chromium) and webkit (iPhone Safari) (feature 004 US3 T088; V15, V16, V33).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';
import { needsDatabase } from './auth/support';
import { withTeacherRegister } from './attendance-support';

const scenario = JSON.parse(readFileSync(join(process.cwd(), 'tests/fixtures/attendance/offline-scenario.json'), 'utf8'));

test.describe('004 US3: offline register island & service worker', () => {
  test.setTimeout(90_000);
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('offline marks survive disconnection and show saved_local until reconnect', async ({ browser, baseURL }, info) => {
    expect(scenario.steps.length).toBeGreaterThanOrEqual(5);
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
    const page = await ctx.newPage();
    try {
      await withTeacherRegister(browser, page, url, async ({ href, unmarkedIds }) => {
        await expect(page.locator('[data-mb-register]')).toBeVisible();
        const btnRem = page.getByTestId('btn-mark-remaining');
        await expect(btnRem).toBeVisible();
        await ctx.setOffline(true);
        try {
          await btnRem.click();
          await expect(page.getByTestId('sync-indicator-top')).toHaveAttribute('data-sync-state', 'saved_local');
          for (const id of unmarkedIds) await expect(page.locator(`input[name="mark_${id}"][value="present"]`)).toBeChecked();
          const [synced] = await Promise.all([
            page.waitForResponse((response) => response.url().endsWith(`${href}/sync`) && response.request().method() === 'POST'),
            ctx.setOffline(false),
          ]);
          expect(synced.status()).toBe(200);
          await expect(page.getByTestId('sync-indicator-top')).toHaveAttribute('data-sync-state', 'sent');
          await page.reload();
          for (const id of unmarkedIds) await expect(page.locator(`input[name="mark_${id}"][value="present"]`)).toBeChecked();
        } finally {
          await ctx.setOffline(false);
          const cleared = await page.request.post(`${href}/clear`, {
            form: { student_ids: unmarkedIds.join(',') },
            headers: { origin: new URL(url).origin },
            maxRedirects: 0,
          });
          expect(cleared.status()).toBe(303);
        }
      });
    } finally {
      await ctx.close();
    }
  });
});
