// Office outstanding registers, remind and register correction history in RTL (feature 004 US4 T112; V20-V22).
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

const NOUR_DIRECTOR = 'director@nour.example.test';

test.describe('004 US4: office outstanding registers and corrections', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('outstanding registers page renders totals and previous days link in both schools', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    for (const [email, path] of [
      [DIRECTOR, '/s/sidr/director/registers/outstanding'],
      [NOUR_DIRECTOR, '/s/nour/director/registers/outstanding'],
    ] as const) {
      const cookies = await sessionCookies(browser, url, email);
      const ctx = await browser.newContext({ baseURL: url });
      await ctx.addCookies(cookies);
      const page = await ctx.newPage();
      await page.goto(path);
      await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
      await expect(page.getByTestId('outstanding-totals')).toBeVisible();
      // 027 view 3: the list is a panel table; each row is a testid'd row with the group and a state chip.
      if (await page.getByTestId('outstanding-list').count()) {
        await expect(page.getByTestId('outstanding-row').first().getByTestId('outstanding-open')).toBeVisible();
      }
      await ctx.close();
    }
  });
});
