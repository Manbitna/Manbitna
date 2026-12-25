import { expect, type Page } from '@playwright/test';

// The fixtures publish their timetable from the seed day. On a weekend the week shown has no weekday lesson
// left: a week page can be moved on, the office overview shows the current week only.
export const SIDR_WEEKEND = ['Fri', 'Sat'].includes(new Intl.DateTimeFormat('en-US', { weekday: 'short', timeZone: 'Africa/Algiers' }).format(new Date()));

export async function toNextWeek(page: Page) {
  await page.getByTestId('week-next').click();
  await expect(page).toHaveURL(/week=/);
}
