// The regular timetable uses the unified week_axis calendar, cluster cards, and cluster modal
// (feature 027 FR-006 amended by feature 067 T030; FR-001 to FR-008, FR-019, FR-020).
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

const NOUR_DIRECTOR = 'director@nour.example.test';

test.describe('067 unified regular overview', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('regular timetable renders unified week_axis, recurring summary, clusters and view switching', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url, viewport: { width: 1280, height: 800 } });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const page = await ctx.newPage();
    await page.goto('/s/sidr/director/office/timetables/regular');
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');

    const axis = page.getByTestId('week-axis');
    await expect(axis).toBeVisible();
    await expect(axis).toHaveAttribute('data-mode', 'week');
    await expect(axis.locator('thead th[scope=col]')).toHaveCount(7);
    await expect(page.getByTestId('week-view-switch')).toBeVisible();
    await expect(page.getByTestId('week-subject')).toBeVisible();
    await expect(page.getByTestId('regular-summary')).toBeVisible();
    await expect(page.getByTestId('week-nav')).toHaveCount(0);
    // The full calendar fits at 1280px with zero horizontal page overflow.
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);

    if (await page.getByTestId('overview-cluster').count()) {
      await page.getByTestId('overview-cluster').first().click();
      const dialog = page.getByTestId('cluster-dialog');
      await expect(dialog).toBeVisible();
      expect(await dialog.getByTestId('cluster-row').count()).toBeGreaterThanOrEqual(3);
      await expect(dialog.getByTestId('cluster-zoom')).toBeVisible();
      await dialog.getByTestId('cluster-row').first().click();
      await expect(page.getByTestId('lesson-window')).toBeVisible();
    } else {
      await page.locator('.wg-lesson').first().click();
      await expect(page.getByTestId('lesson-window')).toBeVisible();
    }

    // View toggle switches between overview and focus cleanly.
    await page.goto('/s/sidr/director/office/timetables/regular');
    await page.getByTestId('view-focus').click();
    await expect(page).toHaveURL(/view=focus/);
    await expect(axis).toHaveAttribute('data-mode', 'focus');
    await page.getByTestId('view-week').click();
    await expect(axis).toHaveAttribute('data-mode', 'week');
    await ctx.close();
  });

  test('second school regular timetable renders RTL with Arabic-Indic digits', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url, viewport: { width: 1280, height: 800 } });
    await ctx.addCookies(await sessionCookies(browser, url, NOUR_DIRECTOR));
    const page = await ctx.newPage();
    await page.goto('/s/nour/director/office/timetables/regular');
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.getByTestId('week-axis')).toBeVisible();
    await expect(page.getByTestId('week-nav')).toHaveCount(0);
    await expect(page.getByTestId('regular-summary')).toContainText(/[٠-٩]/);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
    await ctx.close();
  });
});
