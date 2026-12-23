// One-off changes, holidays and publishing them on their own (feature 003 US5 T093; quickstart V2 and V13; FR-014 to
// FR-016, SC-002).
//
// Runs against the devserver with a fresh seeded database, which holds Sidr's published timetable (tools/seed T090).
// Fixture people never sign in on their own: cookies come from sessionCookies (auth/support.ts). The desktop and phone
// projects share one database, so each test takes the `timetable` lock (and `calendar` for a holiday), works on
// dates of its own per project, and puts back what it changed: the room change is changed back, the cancel is
// restored, the holiday is withdrawn (its sessions return). The seeded draft holiday is never published.
//
// By the lead's rule (009 research R8) no `toHaveScreenshot` on app pages: they show live dates. RTL is asserted by
// structure (direction, language, no horizontal scroll). Fictional data only.
import { test, expect, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';
import { CALENDAR, FIRST_A, QURAN, ROOM_1, ROOM_3, SESSIONS, draftChange, nextWeekday, openChange, publishAll } from './support';

needsDatabase(test.skip);
test.describe.configure({ mode: 'serial' });
test.setTimeout(180_000);
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

/** The number on the drafts-to-publish link (the seeded draft holiday counts too, so tests compare, never fix a number). */
async function draftsCount(page: Page, day: string): Promise<number> {
  await page.goto(`${SESSIONS}?from=${day}&from_to=${day}`);
  const badge = page.getByTestId('drafts-count');
  return (await badge.count()) === 0 ? 0 : Number((await badge.textContent())?.match(/\d+/)?.[0] ?? '0');
}

async function expectRtl(page: Page) {
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('html')).toHaveAttribute('lang', 'ar');
  expect(await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth), 'no horizontal scroll').toBe(false);
}

/** Cancels the one session of `group` on `date` from the sessions list, with a typed reason. */
async function cancelSession(page: Page, date: string, group: string, reason: string) {
  await page.goto(`${SESSIONS}?from=${date}&from_to=${date}&group=${group}`);
  await page.getByTestId('session-cancel-link').first().click();
  await page.locator('input[name=reason][value=other]').check();
  await page.locator('input[name=reason_text]').fill(reason);
  await page.getByTestId('btn-confirm-cancel').click();
  await expect(page.locator('.banner').first()).toContainText('أُلغيت الحصة');
}

test('V13 the director moves a session to another room and cancels another, and publishes the change, all in under three minutes', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const phone = info.project.name === 'phone';
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  // A Wednesday of this project's own, after the editor suite's special timetable (a published change pins its field for good,
  // and that suite would have to confirm dropping it): the first group at 08:00 in غرفة ١ and the Qur'an circle at 14:00.
  const day = nextWeekday(3, phone ? 49 : 42);

  // The drafts count is global (the seeded draft holiday counts, and the calendar suite drafts and discards holidays), so
  // the `calendar` lock is held too: the count is compared with what it was, never with a fixed number.
  await withLock(port, 'timetable', () => withLock(port, 'calendar', async () => {
    const started = Date.now();
    const waiting = await draftsCount(page, day);
    // --- the room change, drafted from the list's "تعديل" link, with the required reason
    await openChange(page, day, FIRST_A);
    await expectRtl(page);
    // A reason of fewer than three characters is refused on the field, the draft is not made.
    await page.getByText('تغيير الغرفة', { exact: true }).click();
    await page.locator('#room_id').selectOption(ROOM_3);
    await page.locator('#reason').fill('ab');
    await page.getByRole('button', { name: 'حفظ المسودّة' }).click();
    await expect(page.locator('.fmsg[data-kind=error]').first()).toBeVisible();
    await draftChange(page, 'تغيير الغرفة', { room_id: ROOM_3 }, 'غرفة ١ مشغولة بنشاط آخر');

    // --- the drafts count shows on the sessions page
    expect(await draftsCount(page, day)).toBe(waiting + 1);

    // --- the cancel, from the list's row: one confirmation that applies at once, with no draft (038 FR-047)
    await cancelSession(page, day, QURAN, 'المعلّم في مهمة رسمية');
    expect(await draftsCount(page, day)).toBe(waiting + 1);
    // The room change is not published yet: that session is as it was.
    await expect(page.locator('[data-testid=session-row]', { hasText: 'الأولى أ' })).not.toContainText('معدّلة');

    // --- the change is published, after a preview that says who is affected
    await publishAll(page);
    await expect(page.getByTestId('publication')).toBeVisible();
    await expect(page.getByTestId('publication-progress')).toHaveAttribute('data-state', 'done');
    await page.goBack();
    await page.goto(`${SESSIONS}?from=${day}&from_to=${day}`);
    const first = page.locator('[data-testid=session-row]', { hasText: 'الأولى أ' });
    await expect(first).toHaveAttribute('data-status', 'changed');
    await expect(first).toContainText('معدّلة');
    await expect(first.getByTestId('session-note')).toContainText('غرفة ٣ بدل غرفة ١');
    const quran = page.locator('[data-testid=session-row]', { hasText: 'حلقة القرآن' });
    await expect(quran).toHaveAttribute('data-status', 'cancelled');
    await expect(quran).toContainText('ملغاة');
    await expect(quran.getByTestId('session-note')).toContainText('المعلّم في مهمة رسمية');
    // The published draft no longer waits.
    expect(await draftsCount(page, day)).toBe(waiting);
    await page.goto(`${SESSIONS}?from=${day}&from_to=${day}`);
    expect(Date.now() - started, 'SC-002: both changes applied in under three minutes').toBeLessThan(180_000);

    // --- put back: the room is changed back, the cancel is restored (a published change is never edited)
    await openChange(page, day, FIRST_A);
    await draftChange(page, 'تغيير الغرفة', { room_id: ROOM_1 }, 'عادت الغرفة المعتادة');
    await publishAll(page);
    // A cancellation is restored from the session's own page, also at once (038 FR-059).
    await page.goto(`${SESSIONS}?from=${day}&from_to=${day}&group=${QURAN}`);
    await page.getByTestId('session-open').first().click();
    await page.getByTestId('session-restore').click();
    await expect(page.locator('.banner').first()).toContainText('عادت الحصة');
    await page.goto(`${SESSIONS}?from=${day}&from_to=${day}`);
    await expect(page.locator('[data-testid=session-row]', { hasText: 'حلقة القرآن' })).toHaveAttribute('data-status', 'scheduled');
    await expect(page.locator('[data-testid=session-row]', { hasText: 'الأولى أ' }).getByTestId('session-note')).toHaveCount(0);
  }));
});

test('V2 a drafted holiday is published on its own and leaves no session on its days; withdrawing it brings them back', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const phone = info.project.name === 'phone';
  const stamp = `${info.project.name.slice(0, 1)}${Date.now().toString(36)}`;
  const holiday = `عطلة ${stamp}`;
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  // Sunday and Monday of a week of this project's own, inside the first term.
  const sunday = nextWeekday(7, phone ? 40 : 33);
  const monday = nextWeekday(1, phone ? 41 : 34);

  await withLock(port, 'timetable', () =>
    withLock(port, 'calendar', async () => {
      // --- the draft, from the calendar page; the form asks for the last covered day
      await page.goto(`${CALENDAR}?tab=exceptions`);
      const form = page.locator('form[action$="/calendar/exceptions"]');
      // 013 FR-016/FR-017: the calendar add form opens from its labelled header action.
      await page.locator('.band-actions a[href="#new-exception"]').click();
      await form.locator('[id$="_label"]').first().fill(holiday);
      await form.locator('[id$="_starts_on"]').first().fill(sunday);
      await form.locator('[id$="_ends_on"]').first().fill(monday);
      await form.getByRole('button', { name: 'حفظ كمسودة' }).click();
      await expect(page.locator('.banner')).toContainText('حُفظت مسودة');

      // Before it is published the days still have their sessions.
      await page.goto(`${SESSIONS}?from=${sunday}&from_to=${monday}`);
      expect(await page.getByTestId('session-row').count(), 'the sessions are there before the holiday is published').toBeGreaterThan(0);
      await expect(page.getByTestId('holiday-banner')).toHaveCount(0);

      // --- published from the drafts page, on its own
      await publishAll(page, holiday);

      // --- V2: the covered days show the holiday banner and no sessions
      await page.goto(`${SESSIONS}?from=${sunday}&from_to=${monday}`);
      await expect(page.getByTestId('holiday-banner').first()).toContainText(holiday);
      await expect(page.getByTestId('session-row')).toHaveCount(0);
      expect(await page.getByTestId('schedule-day').count(), 'one day per covered date').toBe(2);
      // A day outside the holiday is untouched.
      const tuesday = nextWeekday(2, phone ? 42 : 35);
      await page.goto(`${SESSIONS}?from=${tuesday}&from_to=${tuesday}`);
      expect(await page.getByTestId('session-row').count()).toBeGreaterThan(0);
      await expectRtl(page);

      // --- withdrawn with a reason: the sessions it cancelled return
      await page.goto(`${CALENDAR}?tab=exceptions`);
      const row = page.locator('[data-testid=exception]', { hasText: holiday });
      await expect(row).toHaveAttribute('data-status', 'published');
      await row.locator('summary', { hasText: 'سحب' }).click();
      await row.getByRole('button', { name: 'سحب' }).first().click();
      const dialog = page.locator('dialog[open]');
      await dialog.locator('textarea[name=reason]').fill('انتهى الاختبار');
      await dialog.locator('[data-confirm]').click();
      await expect(page.locator('.banner').first()).toContainText('نُشرت التعديلات');
      await page.goto(`${SESSIONS}?from=${sunday}&from_to=${monday}`);
      await expect(page.getByTestId('holiday-banner')).toHaveCount(0);
      expect(await page.getByTestId('session-row').count(), 'the sessions are back').toBeGreaterThan(0);
    }),
  );
});
