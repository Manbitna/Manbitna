// Everyone's own timetable and the office's today (feature 003 US6 T107; quickstart V18, V20; FR-018 to FR-020).
//
// Runs against the devserver with a fresh seeded database, which holds Sidr's published timetable (tools/seed T090).
// Fixture people never sign in on their own: cookies come from sessionCookies (auth/support.ts). The test publishes
// three one-off changes as the director (a room change for the teacher's group, a room change for the guardian's
// child's group, and a session left without a teacher), reads the teacher's week, the child's week and the director's
// today, and puts everything back. The desktop and phone projects share one database: the `timetable` lock, and dates of
// each project's own.
//
// By the lead's rule (009 research R8) no `toHaveScreenshot` on app pages: they show live dates. RTL is asserted by
// structure (direction, language, no horizontal scroll). Fictional data only.
import { test, expect, type Page } from '@playwright/test';
import { AMINA as AMINA_EMAIL, DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';
import { AMINA, FIRST_A, ROOM_1, ROOM_2, ROOM_3, SECOND_B, THIRD_A, draftChange, nextWeekday, openChange, publishAll } from './support';

needsDatabase(test.skip);
test.describe.configure({ mode: 'serial' });
test.setTimeout(180_000);
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

const SALMA = '01930000-0000-7000-8000-000000090045'; // Amina's daughter, in the second group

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
    await draftChange(director, 'تغيير الغرفة', { room_id: ROOM_3 }, 'غرفة ٢ في الصيانة');
    await openChange(director, monday, FIRST_A);
    await draftChange(director, 'تغيير الغرفة', { room_id: ROOM_3 }, 'نشاط في غرفة ١');
    await openChange(director, tuesday, THIRD_A);
    await draftChange(director, 'تغيير المعلّم', { teacher_id: '' }, 'المعلّمة في إجازة');
    await publishAll(director);

    // --- the teacher: her own week, her group's change marked with the usual room, never a colleague's session
    const teacher = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
    await teacher.addCookies(await sessionCookies(browser, baseURL!, AMINA_EMAIL));
    const t = await teacher.newPage();
    await t.goto(`/s/sidr/teacher/schedule?week=${monday}&day=1`);
    await expectRtl(t);
    const mine = t.locator('[data-testid=session-row]', { hasText: 'الأولى أ' }).filter({ hasText: 'معدّلة' });
    await expect(mine).toHaveCount(1);
    await expect(mine.getByTestId('session-note')).toContainText('غرفة ٣ بدل غرفة ١');
    await expect(t.locator('body')).not.toContainText('الثانية ب');
    await expect(t.locator('body')).not.toContainText('العربية للمبتدئين');
    // The Tuesday session without a teacher is no longer hers.
    await t.goto(`/s/sidr/teacher/schedule?week=${tuesday}`);
    await expect(t.locator(`[data-date="${tuesday}"]`)).not.toContainText('الثالثة أ');
    // The office's pages are not a teacher's.
    expect((await t.goto('/s/sidr/teacher/office/today'))?.status()).toBe(403);
    expect((await t.goto('/s/sidr/teacher/office/changes'))?.status()).toBe(403);
    await teacher.close();

    // --- the guardian (the same person, in her other role): the child's week with the mark and the usual room
    const guardian = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
    await guardian.addCookies(await sessionCookies(browser, baseURL!, AMINA_EMAIL));
    const g = await guardian.newPage();
    await g.goto(`/s/sidr/guardian/child/${SALMA}`);
    await g.getByRole('link', { name: 'جدول الأسبوع' }).click();
    await expect(g).toHaveURL(new RegExp(`/guardian/child/${SALMA}/schedule`));
    await g.goto(`/s/sidr/guardian/child/${SALMA}/schedule?week=${sunday}&day=7`);
    await expectRtl(g);
    await expect(g.locator('h1')).toContainText('جدول الحصص');
    const child = g.locator('[data-testid=session-row]', { hasText: 'الثانية ب' }).filter({ hasText: 'معدّلة' });
    await expect(child).toHaveCount(1);
    await expect(child.getByTestId('session-note')).toContainText('غرفة ٣ بدل غرفة ٢');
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
    const rows = director.getByTestId('today-groups').getByTestId('session-row');
    await expect(rows.first()).toBeVisible();
    const times = await rows.locator('.tt-time').evaluateAll((cells) => cells.map((c) => c.textContent ?? ''));
    expect(times.length, 'the sessions of the day').toBeGreaterThanOrEqual(3);
    expect([...times].sort(), 'in time order').toEqual(times);
    const needs = rows.filter({ has: director.getByTestId('needs-teacher') });
    await expect(needs).toHaveCount(1);
    await expect(needs).toContainText('الثالثة أ');
    await expect(needs.getByTestId('needs-teacher')).toContainText('بلا معلّم');
    await needs.getByTestId('session-change-link').click();
    await expect(director.getByTestId('change-form')).toBeVisible();
    // The director's home shows today's sessions (012 FR-021: the timeline replaces the groups list).
    await director.goto('/s/sidr/director/');
    // On a phone the classes-now block takes the day table's place (033 FR-026).
    await expect(director.locator(phone ? '[data-block=classes-now]' : '[data-block=timeline]')).toBeVisible();

    // --- put back
    await openChange(director, sunday, SECOND_B);
    await draftChange(director, 'تغيير الغرفة', { room_id: ROOM_2 }, 'عادت الغرفة المعتادة');
    await openChange(director, monday, FIRST_A);
    await draftChange(director, 'تغيير الغرفة', { room_id: ROOM_1 }, 'عادت الغرفة المعتادة');
    await openChange(director, tuesday, THIRD_A);
    await draftChange(director, 'تغيير المعلّم', { teacher_id: AMINA }, 'عادت المعلّمة');
    await publishAll(director);
    await director.goto(`/s/sidr/director/office/today?date=${tuesday}`);
    await expect(director.getByTestId('today-groups').getByTestId('needs-teacher')).toHaveCount(0);
  });
});
