// Feature 006 (T037; quickstart scenario 7): a guardian reaches their statement from the home, right
// to left, and has no way into the finance pages.
import { expect, test } from '@playwright/test';
import { needsDatabase, sessionCookies } from '../auth/support';

const KARIM = 'karim.benali@example.test';

test.beforeEach(() => needsDatabase(test.skip));

test('the payer opens their statement from the home', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL: baseURL! });
  await context.addCookies(await sessionCookies(browser, baseURL!, KARIM));
  const page = await context.newPage();
  await page.goto('/s/sidr/guardian/');
  await page.locator('a[href$="/guardian/statement"]').click();
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('[data-testid="statement-totals"]')).toBeVisible();
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow).toBeLessThanOrEqual(0);
  const refused = await page.goto('/s/sidr/guardian/finance/tuition');
  expect([403, 404]).toContain(refused!.status());
  await context.close();
});
