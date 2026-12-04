// Family attendance, student own attendance & office release queue in RTL (feature 004 US5 T124; V24, V25).
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

const NOUR_DIRECTOR = 'director@nour.example.test';
const OMAR = 'omar@sidr.example.test';

test.describe('004 US5: family visibility and release queue', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('release queue and student own attendance render in RTL', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    for (const [email, path] of [
      [DIRECTOR, '/s/sidr/director/registers/release'],
      [NOUR_DIRECTOR, '/s/nour/director/registers/release'],
      [OMAR, '/s/sidr/student/attendance'],
    ] as const) {
      const cookies = await sessionCookies(browser, url, email);
      const ctx = await browser.newContext({ baseURL: url });
      await ctx.addCookies(cookies);
      const page = await ctx.newPage();
      await page.goto(path);
      await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
      if (await page.getByTestId('family-attendance-list').count()) {
        await expect(page.getByTestId('family-attendance-list').locator('table')).toHaveAttribute('data-record-layout', 'state');
      }
      await ctx.close();
    }
  });
});
