// Full RTL sweep across feature 004 screens in Sidr and Nour (feature 004 Polish T153).
import { expect, test } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

const NOUR_DIRECTOR = 'director@nour.example.test';
const OMAR = 'omar@sidr.example.test';

test.describe('004 Polish: full RTL sweep across both fixture schools', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('every 004 page renders RTL with zero horizontal overflow', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const routes: Array<[string, string]> = [
      [DIRECTOR, '/s/sidr/director/absences'],
      [DIRECTOR, '/s/sidr/director/cover'],
      [DIRECTOR, '/s/sidr/director/registers/outstanding'],
      [DIRECTOR, '/s/sidr/director/registers/release'],
      [DIRECTOR, '/s/sidr/director/attendance/absent'],
      [DIRECTOR, '/s/sidr/director/admin/attendance-settings'],
      [AMINA, '/s/sidr/teacher/absences'],
      [AMINA, '/s/sidr/teacher/registers'],
      [OMAR, '/s/sidr/student/attendance'],
      [NOUR_DIRECTOR, '/s/nour/director/cover'],
      [NOUR_DIRECTOR, '/s/nour/director/registers/outstanding'],
      [NOUR_DIRECTOR, '/s/nour/director/admin/attendance-settings'],
    ];
    for (const [email, path] of routes) {
      const ctx = await browser.newContext({ baseURL: url });
      await ctx.addCookies(await sessionCookies(browser, url, email));
      const page = await ctx.newPage();
      await page.goto(path);
      await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
      await expect(page.locator('html')).toHaveAttribute('lang', 'ar');
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      expect(overflow, `no horizontal overflow on ${path}`).toBeLessThanOrEqual(2);
      await ctx.close();
    }
  });
});
