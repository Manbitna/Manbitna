// Everyone's own timetable and the office's today (feature 003 US6 T107; feature 067 T030; quickstart V18, V20;
// FR-018 to FR-020).
//
// Runs against the devserver with a fresh seeded database, which holds Sidr's published timetable (tools/seed T090)
// and Nour's second-school fixture (Sat-Sun weekend, Europe/Paris, Arabic-Indic digits). Fixture people never sign in
// on their own: cookies come from sessionCookies (auth/support.ts). Fictional data only.
import { rowAction } from '../rows';
import { test, expect, type Page } from '@playwright/test';
import { AMINA as AMINA_EMAIL, DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';
import { AMINA, FIRST_A, ROOM_1, ROOM_2, ROOM_3, SECOND_B, THIRD_A, draftChange, nextWeekday, openChange, publishAll } from './support';

needsDatabase(test.skip);
test.describe.configure({ mode: 'serial' });
test.setTimeout(180_000);
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

const SALMA = '01930000-0000-7000-8000-000000090045'; // Amina's daughter, in the second group
const NOUR_DIRECTOR = 'director@nour.example.test';

async function expectRtl(page: Page) {
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('html')).toHaveAttribute('lang', 'ar');
  expect(await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth), 'no horizontal scroll').toBe(false);
}

test('V18 V20 the teacher, the guardian and the director each see their own timetable, with a published room change marked and the usual room shown', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const phone = info.project.name === 'phone';
  const base = phone ? 50 : 43; // after the editor suite's special timetable (a published change pins its field for good)
  const director = page;
  await director.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  // Sunday: Salma's group (غرفة ٢); Monday: Amina's first group (غرفة ١); Tuesday: Amina's third group, left without a teacher.
  const sunday = nextWeekday(7, base);
  const monday = nextWeekday(1, base);
  const tuesday = nextWeekday(2, base);

  await withLock(port, 'timetable', async () => {
    await openChange(director, sunday, SECOND_B);
    await draftChange(director, { room_id: ROOM_3 }, 'غرفة ٢ في الصيانة');
    await openChange(director, monday, FIRST_A);
    await draftChange(director, { room_id: ROOM_3 }, 'نشاط في غرفة ١');
    await openChange(director, tuesday, THIRD_A);
    await draftChange(director, { teacher_id: '' }, 'المعلّمة في إجازة');
    await publishAll(director);

    // --- the teacher: her own week on the unified read-only calendar
    const teacher = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
    await teacher.addCookies(await sessionCookies(browser, baseURL!, AMINA_EMAIL));
    const t = await teacher.newPage();
    await t.goto(`/s/sidr/teacher/schedule?week=${monday}&day=1`);
    await expectRtl(t);
    await expect(t.getByTestId('week-axis')).toBeVisible();
    await expect(t.getByTestId('week-nav')).toBeVisible();
    await expect(t.getByTestId('week-view-switch')).toBeVisible();
    await expect(t.locator('[data-move]')).toHaveCount(0);
    await expect(t.getByTestId('version-switch')).toHaveCount(0);
    const mine = t.locator('.wg-lesson', { hasText: 'الأولى أ' }).filter({ hasText: 'معدّلة' });
    await expect(mine).toHaveCount(1);
    await expect(mine).toContainText('غرفة ٣');
    await expect(t.locator('body')).not.toContainText('الثانية ب');
    await expect(t.locator('body')).not.toContainText('العربية للمبتدئين');
    // The Tuesday session without a teacher is no longer hers.
    await t.goto(`/s/sidr/teacher/schedule?week=${tuesday}`);
    await expect(t.locator(`[data-date="${tuesday}"]`)).not.toContainText('الثالثة أ');
    // The office's pages are not a teacher's.
    expect((await t.goto('/s/sidr/teacher/office/today'))?.status()).toBe(403);
    expect((await t.goto('/s/sidr/teacher/office/changes'))?.status()).toBe(403);
    await teacher.close();

    // --- the guardian (the same person, in her other role): the child's week on the unified read-only calendar
    const guardian = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
    await guardian.addCookies(await sessionCookies(browser, baseURL!, AMINA_EMAIL));
    const g = await guardian.newPage();
    await g.goto(`/s/sidr/guardian/child/${SALMA}`);
    await g.getByRole('link', { name: 'جدول الأسبوع' }).click();
    await expect(g).toHaveURL(new RegExp(`/guardian/child/${SALMA}/schedule`));
    await g.goto(`/s/sidr/guardian/child/${SALMA}/schedule?week=${sunday}&day=7`);
    await expectRtl(g);
    await expect(g.locator('h1')).toContainText('جدول الحصص');
    await expect(g.getByTestId('week-axis')).toBeVisible();
    await expect(g.getByTestId('week-nav')).toBeVisible();
    await expect(g.getByTestId('week-view-switch')).toBeVisible();
    await expect(g.locator('[data-move]')).toHaveCount(0);
    await expect(g.getByTestId('version-switch')).toHaveCount(0);
    const child = g.locator('.wg-lesson', { hasText: 'الثانية ب' }).filter({ hasText: 'معدّلة' });
    await expect(child).toHaveCount(1);
    await expect(child).toContainText('غرفة ٣');
    // Nothing of the mother's own teaching is mixed in.
    await expect(g.locator('body')).not.toContainText('الأولى أ');
    await expect(g.locator('body')).not.toContainText('الثالثة أ');
    // A child that is not hers: 403, with nothing of the child.
    const refused = await g.goto('/s/sidr/guardian/child/01930000-0000-7000-8000-000000090041/schedule');
    expect(refused?.status()).toBe(403);
    await expect(g.locator('body')).not.toContainText('بن علي');
    await guardian.close();

    // --- the director's today: the groups in time order, one session needs a teacher and links to its dialog
    await director.goto(`/s/sidr/director/office/today?date=${tuesday}`);
    await expectRtl(director);
    // 027: one table of the day's sessions, in time order (it replaced the per-group blocks).
    const rows = director.getByTestId('session-row');
    await expect(rows.first()).toBeVisible();
    const times = await rows.locator('td:nth-child(3)').evaluateAll((cells) => cells.map((c) => c.textContent ?? ''));
    expect(times.length, 'the sessions of the day').toBeGreaterThanOrEqual(3);
    expect([...times].sort(), 'in time order').toEqual(times);
    const needs = rows.filter({ hasText: 'بلا معلّم' });
    await expect(needs).toHaveCount(1);
    await expect(needs).toContainText('الثالثة أ');
    await rowAction(needs, 'تعديل');
    await expect(director.getByTestId('lesson-window')).toBeVisible();
    // The director's home shows today's sessions (012 FR-021: the timeline replaces the groups list).
    await director.goto('/s/sidr/director/');
    // On a phone the classes-now block takes the day table's place (033 FR-026).
    await expect(director.locator(phone ? '[data-block=classes-now]' : '[data-block=timeline]')).toBeVisible();

    // --- put back
    await openChange(director, sunday, SECOND_B);
    await draftChange(director, { room_id: ROOM_2 }, 'عادت الغرفة المعتادة');
    await openChange(director, monday, FIRST_A);
    await draftChange(director, { room_id: ROOM_1 }, 'عادت الغرفة المعتادة');
    await openChange(director, tuesday, THIRD_A);
    await draftChange(director, { teacher_id: AMINA }, 'عادت المعلّمة');
    await publishAll(director);
    await director.goto(`/s/sidr/director/office/today?date=${tuesday}`);
    await expect(director.getByTestId('session-row').filter({ hasText: 'بلا معلّم' })).toHaveCount(0);
  });
});

test('second school (nour) renders unified timetables in RTL with Arabic-Indic digits', async ({ browser, baseURL }, info) => {
  const ctx = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  await ctx.addCookies(await sessionCookies(browser, baseURL!, NOUR_DIRECTOR));
  const nour = await ctx.newPage();
  await nour.goto('/s/nour/director/office/timetables');
  await expectRtl(nour);
  await expect(nour.getByTestId('week-axis')).toBeVisible();
  await expect(nour.getByTestId('week-nav')).toBeVisible();
  await expect(nour.getByTestId('week-view-switch')).toBeVisible();
  expect(await nour.locator('.wg-axis').textContent()).toMatch(/[٠-٩]/);

  await nour.goto('/s/nour/director/office/timetables/regular');
  await expectRtl(nour);
  await expect(nour.getByTestId('week-axis')).toBeVisible();
  await expect(nour.getByTestId('week-nav')).toHaveCount(0);
  await expect(nour.getByTestId('regular-summary')).toContainText(/[٠-٩]/);
  await ctx.close();
});
