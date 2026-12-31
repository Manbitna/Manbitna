// 013 FR-044–FR-046: the office calendar opens actual dated sessions.
import { test, expect } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { nextWeekday, SESSIONS } from './support';

needsDatabase(test.skip);

test('the office opens a dated session from the all-groups week', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  await page.goto(`${SESSIONS}/week?week=${nextWeekday(3, 7)}`);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.getByTestId('week-nav')).toBeVisible();
  const day = page.locator('.wg-day-link[href*="day=3"]');
  if (await day.isVisible()) await day.click();
  const lesson = page.locator('.wg-lesson[href*="/timetable-lessons/"]:visible').first();
  await expect(lesson).toBeVisible();
  await lesson.click();
  const session = page.getByTestId('lesson-open');
  const destination = await session.getAttribute('href');
  await session.click();
  await expect(page).toHaveURL(new RegExp(`${destination!.split('?')[0]}`));
  await expect(page.getByTestId('session-manage').or(page.getByTestId('register-state'))).toBeVisible();
  await page.goBack();
  await page.getByTestId('lesson-window').locator('[data-sheet-close]').click();
  await page.getByTestId('week-next').click();
  await expect(page.getByTestId('week-nav')).toBeVisible();
});
