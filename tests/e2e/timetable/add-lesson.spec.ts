// Adding a lesson from the office's week (feature 066 US3, T067; FR-026, FR-027): the header button, a press and a
// drag on an empty place. Nothing is confirmed, so the seeded week is left as it was. Fictional data only.
import { test, expect } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { nextWeekday } from './support';

needsDatabase(test.skip);

const WEEK = '/s/sidr/director/office/timetables';

test('a drawn time opens the window of a new lesson with it filled in', async ({ browser, baseURL, page }, info) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const week = nextWeekday(7, 14);
  await page.goto(`${WEEK}?week=${week}`);
  await page.getByRole('link', { name: 'إضافة حصة' }).first().click();
  await expect(page.getByTestId('new-lesson')).toBeVisible();

  test.skip(info.project.name !== 'desktop', 'drawing needs a mouse');
  await page.goto(`${WEEK}?week=${week}`);
  // The half hour above the first lesson hour is free on every day.
  const column = page.locator(`.wg-col[data-date="${week}"]`);
  await column.scrollIntoViewIfNeeded();
  const box = (await column.boundingBox())!;
  const perMinute = box.height / Number(await page.getByTestId('week-axis').getAttribute('data-minutes'));
  await page.mouse.move(box.x + 8, box.y + 2);
  await page.mouse.down();
  await page.mouse.move(box.x + 8, box.y + 20 * perMinute, { steps: 4 });
  await page.mouse.up();
  await expect(page.getByTestId('new-lesson')).toBeVisible();
  await expect(page.locator('#ln-start')).toHaveValue(/^\d\d:\d\d$/);
  await expect(page.locator('#ln-end')).toHaveValue(/^\d\d:\d\d$/);
  await expect(page.locator('#ln-date')).toHaveValue(week);
});
