// A subject's week from its own page, for the office (feature 019 US1, T016; quickstart steps 1 to 3; FR-001 to FR-008).
//
// Runs against the devserver with a fresh seeded database, which holds Sidr's published timetable (tools/seed T090).
// Read only: the director opens a group's week from the group page, moves from a session to its teacher's and its
// room's week for the same week, opens a room's week from the calendar's rooms tab, and a pupil's week from the
// student record. Desktop and phone (390 px) both run it; on the phone the grid shows one day, so subject links are
// followed by their address rather than by a click in a hidden column.
//
// By the lead's rule (009 research R8) no `toHaveScreenshot` on app pages: they show live dates. Fictional data only.
import { rowAction } from '../rows';
import { test, expect, type Page } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';
import { CALENDAR, FIRST_A, addSlot, createSpecial, discard, inDays, nextWeekday, openChange, publishAll } from './support';

needsDatabase(test.skip);
test.setTimeout(120_000);
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

const GROUPS = '/s/sidr/director/office/groups';
const ARABIC = '01930000-0000-7000-8000-0000000c0014'; // العربية للمبتدئين: its pupils are also in a full-time group

async function expectWeek(page: Page) {
  await expect(page.getByTestId('subject-week')).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  // 013: a week is the grid, never a day-by-day list.
  await expect(page.locator('table.wg, table.of-week')).toHaveCount(1);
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
  await page.getByTestId('group-timetable-link').click();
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
  await rowAction(page.getByTestId('room').first(), 'الجدول');
  await expect(page).toHaveURL(/\/office\/rooms\//);
  await expectWeek(page);

  // A pupil of two groups: the record's header action opens a week with both groups' sessions.
  await page.goto(`${GROUPS}/${ARABIC}`);
  await page.getByTestId('group-roster').locator('a.dv-id').first().click();
  // The overview lists the timetable too (048 FR-015); this one is the header's.
  await page.getByRole('main').locator('a[href$="/timetable"]:visible').filter({ hasText: 'الجدول' }).first().click();
  await expect(page).toHaveURL(/\/students\/[^/]+\/timetable/);
  await expectWeek(page);
  await page.goto(`${page.url().split('?')[0]}?week=${week}`);
  await expect(page.getByTestId('subject-week')).toContainText('العربية للمبتدئين');
  await expect(page.getByTestId('subject-week')).toContainText(/الأولى أ|الثانية ب|الثالثة أ/);
});

// US1 scenario 3 (T016): a pupil of the Arabic class and a full-time group sees the clash when one Monday's Arabic
// class moves onto the full-time classes' hour. The change is published on a Monday five weeks or more ahead, so no
// other suite reads that day (the special timetable of editor.spec.ts ends before it), and is undone at the end.
test('a pupil whose two groups meet at the same time sees an overlap mark on that session', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const monday = nextWeekday(1, 35);
  const port = portOf(baseURL);
  const move = (start: string, end: string, reason: string) => withLock(port, 'timetable', () => withLock(port, 'calendar', async () => {
    await openChange(page, monday, ARABIC);
    await page.locator('#start_time').fill(start);
    await page.locator('#end_time').fill(end);
    await page.locator('#reason').fill(reason);
    await page.getByRole('button', { name: 'حفظ المسودّة' }).click();
    await expect(page.locator('.banner').first()).toContainText('حُفظ التعديل مسودّة');
    await publishAll(page);
  }));
  await move('08:30', '09:30', 'حصة مشتركة مع الصف الأول');

  // Every pupil of the Arabic class is also in a full-time group, whose Monday class is 08:00 to 09:00.
  await page.goto(`${GROUPS}/${ARABIC}`);
  await page.getByTestId('group-roster').locator('a.dv-id').first().click();
  // The overview lists the timetable too (048 FR-015); this one is the header's.
  await page.getByRole('main').locator('a[href$="/timetable"]:visible').filter({ hasText: 'الجدول' }).first().click();
  await page.goto(`${page.url().split('?')[0]}?week=${monday}&day=1`);
  await expectWeek(page);
  const day = page.locator('.wg-col[data-weekday="1"]');
  // Both sessions carry the mark (the day's overflow summary repeats its cells' marks).
  await expect(day.locator('.wg-mark', { hasText: 'تداخل' })).not.toHaveCount(0);
  // The office's group week of the Arabic class alone has nothing to clash with.
  await page.goto(`${GROUPS}/${ARABIC}/timetable?week=${monday}&day=1`);
  await expect(page.locator('.wg-mark', { hasText: 'تداخل' })).toHaveCount(0);
  // Put back: the other project makes the same change, and one that changes nothing is refused (003 FR-024).
  await move('16:00', '17:00', 'عاد الموعد المعتاد');
});

// US2 (T021; quickstart step 4; FR-013): the office checks an exam-week draft against the timetable in force.
// The draft holds one Wednesday class for the first group, so its Sunday class leaves and Wednesday's moves.
test('the office switches a group week to a draft and back', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  // A Sunday four weeks or more ahead, in the school's time zone, and its whole week.
  let start = 28;
  while (new Date(`${inDays(start)}T00:00:00Z`).getUTCDay() !== 0) start++;
  const week = inDays(start);
  const label = 'امتحانات 019';
  await withLock(portOf(baseURL), 'timetable', async () => {
    const editor = await createSpecial(page, label, start, start + 6);
    try {
      await addSlot(page, editor, { group: FIRST_A, day: '3', start: '12:00', end: '13:00' });
      await expect(page.locator('.banner').first()).toContainText('أُضيفت الحصة');

      const sunday = page.locator('.wg-col[data-weekday="7"] [data-testid=session-row], td[data-weekday="7"] [data-testid=session-row]');
      const wednesday = page.locator('.wg-col[data-weekday="3"] [data-testid=session-row], td[data-weekday="3"] [data-testid=session-row]');
      await page.goto(`${GROUPS}/${FIRST_A}/timetable?week=${week}`);
      await expect(sunday).not.toHaveCount(0);
      // The in-force view shows the group's teacher, never a draft's name.
      await expect(page.locator('.page-sub', { hasText: 'مسودة' })).toHaveCount(0);

      // To the draft: the header names it, Sunday is empty and Wednesday holds the one class.
      // A tab that does not fit a phone is under «المزيد» (046 FR-007).
      const draft = page.getByTestId('version-switch').getByRole('link', { name: label });
      if (!(await draft.isVisible())) await page.getByTestId('version-switch').locator('.tab-more summary').click();
      await draft.click();
      await expect(page).toHaveURL(/version=/);
      await expectWeek(page);
      await expect(page.locator('.page-sub')).toContainText(label);
      await expect(sunday).toHaveCount(0);
      await expect(wednesday).toHaveCount(1);

      // And back to the timetable in force, on the same week.
      const inForce = page.getByTestId('version-switch').getByRole('link', { name: 'الجدول المعتمد' });
      if (!(await inForce.isVisible())) await page.getByTestId('version-switch').locator('.tab-more summary').click();
      await inForce.click();
      await expect(page).not.toHaveURL(/version=/);
      await expect(page.locator('.page-sub', { hasText: 'مسودة' })).toHaveCount(0);
      await expect(sunday).not.toHaveCount(0);
    } finally {
      await discard(page, editor);
    }
  });
});

// US3 (T026; quickstart step 5): from "جدولي" a teacher opens a group's week, then a pupil's week from its
// roster; a pupil outside her groups, typed by address, is not found and shows nothing of the pupil.
test('a teacher opens her group from a session and a pupil from the roster, and nothing else', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, AMINA));
  const week = nextWeekday(1, 7);
  await page.goto(`/s/sidr/teacher/schedule?week=${week}`);
  const group = await page.getByTestId('subject-link').evaluateAll((links) => links.map((a) => a.getAttribute('href') ?? '').find((h) => h.includes('/teacher/groups/')) ?? '');
  expect(group, 'a session links to its group').not.toBe('');
  expect(group).toContain('week=');
  await page.goto(group);
  await expect(page.locator('table.wg, table.of-week')).toHaveCount(1);
  // Teacher and room names are never links for a teacher.
  await expect(page.locator('a.wg-subject[href*="/office/"]')).toHaveCount(0);

  await page.getByTestId('roster-row').first().locator('a[href*="/students/"]:visible').first().click();
  await expect(page).toHaveURL(/\/teacher\/students\/[^/]+\/timetable/);
  await expectWeek(page);

  const salma = '01930000-0000-7000-8000-000000090045'; // in a colleague's group
  const refused = await page.goto(`/s/sidr/teacher/students/${salma}/timetable`);
  expect(refused?.status()).toBe(404);
  await expect(page.locator('body')).not.toContainText('سلمى');
});
