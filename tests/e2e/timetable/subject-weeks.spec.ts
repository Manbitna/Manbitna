// A subject's week from its own page, for the office (feature 019 US1, T016; quickstart steps 1 to 3; FR-001 to FR-008).
//
// Runs against the devserver with a fresh seeded database, which holds Sidr's published timetable (tools/seed T090).
// Read only: the director opens a group's week from the group page, moves from a session to its teacher's and its
// room's week for the same week, opens a room's week from the calendar's rooms tab, and a pupil's week from the
// student record. Desktop and phone (390 px) both run it; on the phone the grid shows one day, so subject links are
// followed by their address rather than by a click in a hidden column.
//
// By the lead's rule (009 research R8) no `toHaveScreenshot` on app pages: they show live dates. Fictional data only.
import { test, expect, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { CALENDAR, FIRST_A, nextWeekday } from './support';

needsDatabase(test.skip);
test.setTimeout(120_000);
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

const GROUPS = '/s/sidr/director/office/groups';
const ARABIC = '01930000-0000-7000-8000-0000000c0014'; // العربية للمبتدئين: its pupils are also in a full-time group

async function expectWeek(page: Page) {
  await expect(page.getByTestId('subject-week')).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  // 013: a week is the grid, never a day-by-day list.
  await expect(page.locator('table.wg')).toHaveCount(1);
  expect(await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth), 'no horizontal scroll').toBe(false);
}

/// Follows the first subject link of `kind` and checks it opens the same week (FR-002).
async function follow(page: Page, kind: RegExp) {
  const label = await page.getByTestId('week-label').textContent();
  const href = await page.getByTestId('subject-link').evaluateAll(
    (links, source) => links.map((a) => a.getAttribute('href') ?? '').find((h) => new RegExp(source).test(h)) ?? '',
    kind.source,
  );
  expect(href, `a ${kind} link`).not.toBe('');
  expect(href).toContain('week=');
  await page.goto(href);
  await expectWeek(page);
  await expect(page.getByTestId('week-label')).toHaveText(label!);
}

test('the office opens a group, a teacher, a room and a pupil week from their pages, and moves between them', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const week = nextWeekday(1, 7);

  // The group page's header action opens the group's week, in the groups section.
  await page.goto(`${GROUPS}/${FIRST_A}`);
  await page.getByRole('link', { name: 'الجدول' }).click();
  await expect(page).toHaveURL(new RegExp(`/office/groups/${FIRST_A}/timetable`));
  await expectWeek(page);
  await page.goto(`${GROUPS}/${FIRST_A}/timetable?week=${week}`);
  await expectWeek(page);
  await expect(page.getByTestId('session-row').first()).toBeAttached();
  // The group's own name is not repeated on its cells (FR-008); its teacher and room are links.
  await expect(page.getByTestId('subject-link').filter({ hasText: 'الأولى أ' })).toHaveCount(0);

  // From a session to its teacher's week, then to a room's week, the same week (FR-002).
  await follow(page, /\/office\/staff\/[^/]+\/timetable/);
  await follow(page, /\/office\/rooms\/[^/?]+/);

  // The calendar's rooms tab links each room to its week.
  await page.goto(`${CALENDAR}?tab=rooms`);
  await page.getByTestId('room-week').first().click();
  await expect(page).toHaveURL(/\/office\/rooms\//);
  await expectWeek(page);

  // A pupil of two groups: the record's header action opens a week with both groups' sessions.
  await page.goto(`${GROUPS}/${ARABIC}`);
  await page.getByTestId('group-roster').locator('a.cell-link').first().click();
  await page.getByRole('link', { name: 'الجدول' }).click();
  await expect(page).toHaveURL(/\/students\/[^/]+\/timetable/);
  await expectWeek(page);
  await page.goto(`${page.url().split('?')[0]}?week=${week}`);
  await expect(page.getByTestId('subject-week')).toContainText('العربية للمبتدئين');
  await expect(page.getByTestId('subject-week')).toContainText(/الأولى أ|الثانية ب|الثالثة أ/);
});
