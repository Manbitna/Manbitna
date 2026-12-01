// Absent pupils list, call sheet, phone numbers inside <bdi> and contact.js (feature 004 US6 T135; V26).
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

test.describe('004 US6: absent pupils and call sheet', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('absent pupils list loads contact.js and renders RTL', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const cookies = await sessionCookies(browser, url, DIRECTOR);
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(cookies);
    const page = await ctx.newPage();
    await page.goto('/s/sidr/director/attendance/absent');
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.locator('script[src="/js/contact.js"]')).toHaveCount(1);
    await ctx.close();
  });
});
