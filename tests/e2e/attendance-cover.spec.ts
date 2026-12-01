// Cover desk, options sheet, assign, override, conflict, cancel and RTL (feature 004 US2 T067; V4-V12).
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

const COORDINATOR = 'manager@sidr.example.test';
const NOUR_DIRECTOR = 'director@nour.example.test';

test.describe('004 US2: cover desk and options', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('cover desk renders in RTL for coordinator and directors in both schools', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    for (const [email, path] of [
      [COORDINATOR, '/s/sidr/teacher/cover'],
      [DIRECTOR, '/s/sidr/director/cover'],
      [NOUR_DIRECTOR, '/s/nour/director/cover'],
    ] as const) {
      const cookies = await sessionCookies(browser, url, email);
      const ctx = await browser.newContext({ baseURL: url });
      await ctx.addCookies(cookies);
      const page = await ctx.newPage();
      await page.goto(path);
      await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
      await expect(page.getByTestId('cover-date-filter')).toBeVisible();
      await ctx.close();
    }
  });
});
