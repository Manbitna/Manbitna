// A subject's week from its own page, for the office and teachers (feature 019 US1-US3, T016;
// feature 067 T018; FR-014 to FR-018, FR-022 to FR-023): unified scale calendar on group, teacher,
// room and pupil weeks, toolbar version dropdown on group pages with no pills above the panel,
// teacher unavailability hatching, and direct lesson edit returning to the originating page.
//
// Runs against the devserver with a fresh seeded database, which holds Sidr's published timetable (tools/seed T090).
// Desktop and phone (390 px) both run it. Fictional data only.
import { rowAction } from '../rows';
import { test, expect, type Page } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';
import { AMINA as AMINA_ID, CALENDAR, FIRST_A, addSlot, createSpecial, discard, draftChange, inDays, nextWeekday, openChange, publishAll } from './support';

needsDatabase(test.skip);
test.setTimeout(120_000);
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

const GROUPS = '/s/sidr/director/office/groups';
const ARABIC = '01930000-0000-7000-8000-0000000c0014'; // العربية للمبتدئين: its pupils are also in a full-time group

async function expectWeek(page: Page) {
  await expect(page.getByTestId('subject-week')).toBeVisible();
  await expect(page.getByTestId('week-axis')).toBeVisible();
  await expect(page.getByTestId('week-nav')).toBeVisible();
  await expect(page.getByTestId('week-view-switch')).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), 'no horizontal scroll').toBe(true);
}

test('the office opens group, teacher, room and pupil weeks on the unified calendar with unavailability hatching', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const week = nextWeekday(1, 7);

  // The group page's header action opens the group's unified calendar.
  await page.goto(`${GROUPS}/${FIRST_A}`);
  await page.getByTestId('group-timetable-link').click();
  await expect(page).toHaveURL(new RegExp(`/office/groups/${FIRST_A}/timetable`));
  await expectWeek(page);
  await page.goto(`${GROUPS}/${FIRST_A}/timetable?week=${week}`);
  await expectWeek(page);
  await expect(page.locator('.wg-lesson').first()).toBeAttached();
  // The group's own name is not repeated as the card title on its cells (019 FR-008).
  await expect(page.locator('.wg-lesson .wg-title').filter({ hasText: 'الأولى أ' })).toHaveCount(0);
  // Stepping weeks updates the URL and displays the compact month tag.
  await page.getByTestId('week-next').click();
  await expect(page).toHaveURL(/week=/);
  await expect(page.getByTestId('week-month-tag')).toBeVisible();

  // Office teacher view renders teacher unavailability hatching (067 FR-018).
  await page.goto(`/s/sidr/director/office/staff/${AMINA_ID}/timetable?week=${week}`);
  await expectWeek(page);
  await expect(page.locator('.wg-unavail').first()).toBeAttached();
  await expect(page.locator('.wg-swatch[data-k="unavail"]')).toBeVisible();

  // The calendar's rooms tab links each room to its unified calendar.
  await page.goto(`${CALENDAR}?tab=rooms`);
  await rowAction(page.getByTestId('room').first(), 'الجدول');
  await expect(page).toHaveURL(/\/office\/rooms\//);
  await expectWeek(page);

  // A pupil of two groups: read-only unified calendar showing both groups.
  await page.goto(`${GROUPS}/${ARABIC}`);
  await page.getByTestId('group-roster').locator('a.dv-id').first().click();
  await page.getByRole('main').locator('a[href$="/timetable"]:visible').filter({ hasText: 'الجدول' }).first().click();
  await expect(page).toHaveURL(/\/students\/[^/]+\/timetable/);
  await expectWeek(page);
  await page.goto(`${page.url().split('?')[0]}?week=${week}`);
  await expect(page.locator('[data-move]')).toHaveCount(0);
  await expect(page.getByTestId('subject-week')).toContainText('العربية للمبتدئين');
  await expect(page.getByTestId('subject-week')).toContainText(/الأولى أ|الثانية ب|الثالثة أ/);
});

// 067 FR-016, FR-017: editing a lesson directly from a group, teacher, or room page uses the 066 window
// and returns the director to the originating page on confirm and undo.
test('direct lesson edit from group, teacher and room pages returns to the originating page', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'one project mutates the shared week');
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const week = nextWeekday(7, 14);
  const groupUrl = `${GROUPS}/${FIRST_A}/timetable?week=${week}`;
  const teacherUrl = `/s/sidr/director/office/staff/${AMINA_ID}/timetable?week=${week}`;

  await withLock(portOf(baseURL), 'timetable', async () => {
    // Open a lesson on the group page, confirm a move, verify return URL, then undo.
    await page.goto(groupUrl);
    await expectWeek(page);
    const lessonHref = await page.locator('.wg-lesson[data-move]').first().getAttribute('href');
    expect(lessonHref).toContain('return_to=');
    expect(decodeURIComponent(lessonHref!)).toContain(`/office/groups/${FIRST_A}/timetable`);

    await page.goto(`${lessonHref!}&view=time`);
    const places = await page.locator('button[name=place]').evaluateAll((all) => all.map((b) => (b as HTMLButtonElement).value));
    expect(places.length, 'group lesson has a free time').toBeGreaterThan(0);
    await page.locator(`button[name=place][value="${places[0]}"]`).click();
    await expect(page.getByTestId('change-confirm')).toBeVisible();
    await page.getByTestId('btn-confirm-change').click();
    await expect(page).toHaveURL(new RegExp(`/office/groups/${FIRST_A}/timetable`));
    const done = page.getByTestId('change-done');
    await expect(done).toBeVisible();
    await done.locator('button').click();
    await expect(page).toHaveURL(new RegExp(`/office/groups/${FIRST_A}/timetable`));
    await expect(page.locator('.banner').first()).toContainText('تم التراجع');

    // Teacher and room lessons also wire return_to back to their own pages.
    await page.goto(teacherUrl);
    await expectWeek(page);
    const teacherLesson = await page.locator('.wg-lesson[data-move]').first().getAttribute('href');
    expect(decodeURIComponent(teacherLesson!)).toContain(`/office/staff/${AMINA_ID}/timetable`);
    await page.goto(teacherLesson!);
    await expect(page.getByTestId('lesson-window')).toBeVisible();

    await page.goto(`${CALENDAR}?tab=rooms`);
    await rowAction(page.getByTestId('room').first(), 'الجدول');
    await page.goto(`${page.url().split('?')[0]}?week=${week}`);
    await expectWeek(page);
    const roomId = page.url().match(/\/office\/rooms\/([^/?]+)/)?.[1];
    expect(roomId).toBeTruthy();
    const roomLesson = page.locator('.wg-lesson[data-move]').first();
    if (await roomLesson.count()) {
      const roomHref = await roomLesson.getAttribute('href');
      expect(decodeURIComponent(roomHref!)).toContain(`/office/rooms/${roomId}`);
      await page.goto(roomHref!);
      await expect(page.getByTestId('lesson-window')).toBeVisible();
    }
  });
});

// US1 scenario 3 (T016): a pupil of the Arabic class and a full-time group sees the overlap mark when one Monday's
// Arabic class moves onto the full-time classes' hour.
test('a pupil whose two groups meet at the same time sees an overlap mark on that session', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const monday = nextWeekday(1, 35);
  const port = portOf(baseURL);
  const move = (start: string, end: string, reason: string) => withLock(port, 'timetable', () => withLock(port, 'calendar', async () => {
    await openChange(page, monday, ARABIC);
    await draftChange(page, { start_time: start, end_time: end }, reason);
    await publishAll(page);
  }));
  await move('08:30', '09:30', 'حصة مشتركة مع الصف الأول');

  await page.goto(`${GROUPS}/${ARABIC}`);
  await page.getByTestId('group-roster').locator('a.dv-id').first().click();
  await page.getByRole('main').locator('a[href$="/timetable"]:visible').filter({ hasText: 'الجدول' }).first().click();
  await page.goto(`${page.url().split('?')[0]}?week=${monday}&day=1`);
  await expectWeek(page);
  const day = page.locator('.wg-col[data-weekday="1"]');
  await expect(day.locator('.wg-lesson', { hasText: 'تداخل' })).not.toHaveCount(0);
  // The office's group week of the Arabic class alone has nothing to clash with.
  await page.goto(`${GROUPS}/${ARABIC}/timetable?week=${monday}&day=1`);
  await expect(page.locator('.wg-lesson', { hasText: 'تداخل' })).toHaveCount(0);
  await move('16:00', '17:00', 'عاد الموعد المعتاد');
});

// US2 (T021) & 067 FR-015: when a draft exists, the version picker is a dropdown inside the toolbar
// (never pills above the panel).
test('the office switches a group week to a draft via the toolbar dropdown with no pills above the panel', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  let start = 28;
  while (new Date(`${inDays(start)}T00:00:00Z`).getUTCDay() !== 0) start++;
  const week = inDays(start);
  const label = 'امتحانات 019';
  await withLock(portOf(baseURL), 'timetable', async () => {
    const editor = await createSpecial(page, label, start, start + 6);
    try {
      await addSlot(page, editor, { group: FIRST_A, day: '3', start: '12:00', end: '13:00' });
      await expect(page.locator('.banner').first()).toContainText('أُضيفت الحصة');

      const sunday = page.locator('.wg-col[data-weekday="7"] .wg-lesson');
      const wednesday = page.locator('.wg-col[data-weekday="3"] .wg-lesson');
      await page.goto(`${GROUPS}/${FIRST_A}/timetable?week=${week}`);
      await expectWeek(page);
      await expect(sunday).not.toHaveCount(0);
      await expect(page.locator('.page-sub', { hasText: 'مسودة' })).toHaveCount(0);

      // Version selector sits in the toolbar dropdown slot; no tab pills above the panel.
      const select = page.locator('.wg-toolbar .wg-bar-start [data-testid="version-switch"] select[data-testid="version-select"]');
      await expect(select).toBeVisible();
      await expect(page.locator('[data-testid="version-switch"] a')).toHaveCount(0);
      await expect(page.locator('.of-page > [data-testid="version-switch"]')).toHaveCount(0);

      // Switch to the draft using the dropdown.
      const draftValue = await select.locator('option', { hasText: label }).getAttribute('value');
      expect(draftValue).toBeTruthy();
      await select.selectOption(draftValue!);
      await expect(page).toHaveURL(/version=/);
      await expectWeek(page);
      await expect(page.locator('.page-sub')).toContainText(label);
      await expect(sunday).toHaveCount(0);
      await expect(wednesday).toHaveCount(1);

      // And back to the published timetable on the same week.
      // The dropdown names the published version explicitly in the address. The swapped-in select can still be
      // settling when the first change arrives, so the choice is repeated until the page follows it.
      await expect(async () => {
        await select.selectOption('published');
        await expect(page).toHaveURL(/version=published/, { timeout: 3_000 });
      }).toPass({ timeout: 20_000 });
      await expect(page.locator('.page-sub', { hasText: 'مسودة' })).toHaveCount(0);
      await expect(sunday).not.toHaveCount(0);
    } finally {
      await discard(page, editor);
    }
  });
});

// US3 (T026) & 067 FR-022/FR-023: teacher views use the unified read-only calendar with no edit controls
// or version dropdown; a pupil outside her groups returns 404.
test('a teacher sees read-only unified calendars for herself, her groups and her pupils, and nothing else', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, AMINA));
  const week = nextWeekday(1, 7);
  await page.goto(`/s/sidr/teacher/schedule?week=${week}`);
  await expect(page.getByTestId('week-axis')).toBeVisible();
  await expect(page.getByTestId('week-nav')).toBeVisible();
  await expect(page.getByTestId('week-view-switch')).toBeVisible();
  await expect(page.locator('[data-move]')).toHaveCount(0);
  await expect(page.getByTestId('version-switch')).toHaveCount(0);

  await page.goto('/s/sidr/teacher/groups');
  await page.locator('a[href*="/teacher/groups/"]').first().click();
  await expect(page.getByTestId('week-axis')).toBeVisible();
  await expect(page.locator('[data-move]')).toHaveCount(0);
  await expect(page.locator('main a[href*="/office/"]')).toHaveCount(0);

  await page.getByTestId('roster-row').first().locator('a[href*="/students/"]:visible').first().click();
  await expect(page).toHaveURL(/\/teacher\/students\/[^/]+\/timetable/);
  await expectWeek(page);
  await expect(page.locator('[data-move]')).toHaveCount(0);

  const salma = '01930000-0000-7000-8000-000000090045'; // in a colleague's group
  const refused = await page.goto(`/s/sidr/teacher/students/${salma}/timetable`);
  expect(refused?.status()).toBe(404);
  await expect(page.locator('body')).not.toContainText('سلمى');
});
