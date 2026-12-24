// Office outstanding registers, remind and register correction history in RTL (feature 004 US4 T112; V20-V22).
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

const NOUR_DIRECTOR = 'director@nour.example.test';

test.describe('004 US4: office outstanding registers and corrections', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('outstanding registers page renders its views in both schools', async ({ browser, baseURL }) => {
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
      // 046 T014: late registers are a data view; a row opens its register.
      await expect(page.getByTestId('data-view')).toBeVisible();
      await expect(page.locator('.dv-view[aria-current="page"]')).toBeVisible();
      if (await page.locator('tbody .dv-r').count()) {
        await expect(page.locator('tbody .dv-r a.dv-id').first()).toBeVisible();
      }
      await ctx.close();
    }
  });
});
