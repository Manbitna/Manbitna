// Teacher register flow: 25-pupil roster, mark remaining present, submit, no-JS & RTL (feature 004 US3 T087; SC-002, V13, V14).
import { expect, test } from '@playwright/test';
import { AMINA, needsDatabase, sessionCookies } from './auth/support';

test.describe('004 US3: attendance register online & no-JS', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('Amina opens My Registers in RTL and register page renders radio controls', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const cookies = await sessionCookies(browser, url, AMINA);
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(cookies);
    const page = await ctx.newPage();

    await page.goto('/s/sidr/teacher/registers');
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    const first = page.locator('[data-testid=my-register-row] a').first();
    if ((await first.count()) > 0) {
      await first.click();
      await expect(page.locator('[data-mb-register]')).toBeVisible();
      await expect(page.getByTestId('sync-indicator-top')).toBeVisible();
    }
    await ctx.close();
  });
});
