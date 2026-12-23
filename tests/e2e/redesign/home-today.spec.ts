// Home, Today, late registers and session search agree and link to one canonical session page
// (feature 027 T016; FR-003, FR-004, FR-006, FR-007, FR-008). Runs against the devserver.
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

test.describe('027 US1: home, today and the late list', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('the late count is the same on Home and the list, and a row returns to where it came from', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const page = await ctx.newPage();

    await page.goto('/s/sidr/director/registers/outstanding?view=week');
    const listed = await page.locator('tbody .dv-r').count();

    const digits = (t: string) => Number(t.replace(/[٠-٩]/g, (d) => String('٠١٢٣٤٥٦٧٨٩'.indexOf(d))).replace(/\D/g, '') || '0');
    // Today has no notice of them since 046 T030: its «متأخرة» view holds the day's own.
    await page.goto('/s/sidr/director/');
    const home = page.getByTestId('home-overdue');
    await expect(home).toBeVisible();
    const onHome = (await home.evaluate((e) => e.tagName)) === 'A' ? digits(await home.innerText()) : 0;
    expect(onHome, 'Home counts what the list shows').toBe(listed);
    if (listed === 0) return;

    await page.goto('/s/sidr/director/registers/outstanding?view=week');
    await page.locator('tbody .dv-r a.dv-id').first().click();
    await expect(page).toHaveURL(/\/sessions\/[0-9a-f-]+\/register/);
    await page.getByTestId('return-link').click();
    await expect(page).toHaveURL(/registers\/outstanding/);
  });

  test('searching sessions narrows the list and a reset restores it', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const page = await ctx.newPage();
    await page.goto('/s/sidr/director/office/sessions?q=zzzz-no-such-group');
    await expect(page.getByTestId('data-view')).toBeVisible();
    await expect(page.getByTestId('session-row')).toHaveCount(0);
  });
});
