// Teacher register flow: 25-pupil roster, mark remaining present, submit, no-JS & RTL (feature 004 US3 T087; SC-002, V13, V14).
import { expect, test } from '@playwright/test';
import { AMINA, needsDatabase, sessionCookies } from './auth/support';
import { withTeacherRegister } from './attendance-support';

test.describe('004 US3: attendance register online & no-JS', () => {
  test.setTimeout(90_000);
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('a teacher opens My Registers in RTL and a writable register renders radio controls with and without JS', async ({ browser, baseURL }, info) => {
    const url = baseURL ?? 'http://localhost:8787';
    for (const javaScriptEnabled of [true, false]) {
      const ctx = await browser.newContext({ ...info.project.use, baseURL: url, javaScriptEnabled });
      try {
        const page = await ctx.newPage();
        await ctx.addCookies(await sessionCookies(browser, url, AMINA));
        await page.goto('/s/sidr/teacher/registers');
        await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
        await withTeacherRegister(browser, page, url, async ({ unmarkedIds, dir }) => {
          await expect(page.locator('html')).toHaveAttribute('dir', dir);
          await expect(page.locator('[data-mb-register]')).toBeVisible();
          await expect(page.getByTestId('sync-indicator-top')).toBeVisible();
          await expect(page.locator(`input[name="mark_${unmarkedIds[0]}"]`)).toHaveCount(4);
          await expect(page.getByTestId('btn-mark-remaining')).toBeVisible();
        });
      } finally {
        await ctx.close();
      }
    }
  });
});
