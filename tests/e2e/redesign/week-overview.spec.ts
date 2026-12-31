// The weekly overview shows the dated week by occupied interval, names up to three simultaneous lessons and counts more
// (feature 027 T022; FR-006, FR-007).
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { SIDR_WEEKEND } from '../week';

test.describe('027 US2: weekly overview', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test.skip(SIDR_WEEKEND, 'the overview shows the current week only: no weekday lesson is left on a weekend');

  test('a cell names the group and the teacher of each lesson, and counts only four or more', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const page = await ctx.newPage();
    await page.goto('/s/sidr/director/office/timetables/regular');
    const overview = page.getByTestId('week-overview');
    await expect(overview.locator('thead th[scope=col]')).toHaveCount(8);
    const cells = await overview.locator('tbody td').evaluateAll((all) => all.map((td) => td.querySelectorAll('[data-testid=overview-lesson]').length));
    expect(Math.max(...cells)).toBeGreaterThan(1);
    expect(Math.max(...cells)).toBeLessThanOrEqual(3);
    const lesson = overview.getByTestId('overview-lesson').first();
    await expect(lesson.locator('strong')).not.toBeEmpty();
    // The grid scrolls inside its own panel, never the page.
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
    if (await overview.getByTestId('overview-many').count()) {
      await overview.getByTestId('overview-many').first().click();
      expect(await page.getByTestId('overview-pick-row').count()).toBeGreaterThan(3);
    } else {
      await lesson.click();
      await expect(page).toHaveURL(/\/sessions\/[0-9a-f-]+\/register/);
    }
  });
});
