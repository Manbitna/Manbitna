// The weekly overview shows the dated week by occupied interval, counts simultaneous lessons and lists them on a pick
// (feature 027 T022; FR-006, FR-007).
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { SIDR_WEEKEND } from '../week';

test.describe('027 US2: weekly overview', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test.skip(SIDR_WEEKEND, 'the overview shows the current week only: no weekday lesson is left on a weekend');

  test('simultaneous lessons show a count and the pick lists each one with its own page', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const page = await ctx.newPage();
    await page.goto('/s/sidr/director/office/timetables');
    const overview = page.getByTestId('week-overview');
    await expect(overview.locator('thead th[scope=col]')).toHaveCount(8);
    const many = overview.getByTestId('overview-many').first();
    await expect(many).toBeVisible();
    await many.click();
    const rows = page.getByTestId('overview-pick-row');
    expect(await rows.count()).toBeGreaterThan(1);
    await rows.first().getByRole('link').first().click();
    await expect(page).toHaveURL(/\/sessions\/[0-9a-f-]+\/register/);
  });
});
