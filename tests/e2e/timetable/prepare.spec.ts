// Preparing a timetable, its review and its publication (feature 066 US5 T081; feature 003 quickstart V8 to V12 and V26).
//
// Runs against the devserver with a fresh seeded database. Fixture people never sign in on their own: cookies
// come from sessionCookies (auth/support.ts). The desktop and phone projects share one database, so the spec builds
// a special timetable of its own, takes the `timetable` and `groups` locks while it exists, publishes it, and puts
// everything back: the timetable is withdrawn (it has not started) and the group it made is archived.
//
// By the lead's rule (009 research R8) no `toHaveScreenshot` on app pages: they show live dates, and pixel
// comparisons are for the static /design pages. RTL is asserted by structure (direction, language, no horizontal
// scroll, logical order of the day tabs); the rest by text, roles and attributes, in Arabic. Fictional data only.
import { test, expect, type Page } from '@playwright/test';
import { DIRECTOR, AMINA as AMINA_EMAIL, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';
import { AMINA, FIRST_A, HIND, ROOM_1, SUNDAY, THIRD_A, addSlot, createSpecial, fillSlot, inDays, withdraw } from './support';

needsDatabase(test.skip);
test.describe.configure({ mode: 'serial' });
// The suites take turns on the shared database (locks.ts): a test may wait for the others' locks.
test.setTimeout(120_000);
// A step that cannot be done fails soon with its own message, so a failure never waits for the lock's timeout.
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

const GROUPS = '/s/sidr/director/office/groups';
const FULL_TIME = '01930000-0000-7000-8000-0000000a0006';
const ACADEMIC_YEAR = '01930000-0000-7000-8000-0000000a0001';

async function expectRtl(page: Page) {
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('html')).toHaveAttribute('lang', 'ar');
  expect(await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth), 'no horizontal scroll').toBe(false);
}

test('V8 to V12 the director drafts a week, is refused a clash, assigns a teacher and continues, previews and publishes with the progress banner', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const stamp = `${info.project.name.slice(0, 1)}${Date.now().toString(36)}`;
  const phone = info.project.name === 'phone';
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));

  await withLock(port, 'timetable', () =>
    withLock(port, 'groups', async () => {
      // A group of this run, so that assigning a teacher touches nothing seeded.
      await page.goto(GROUPS);
      // 013 FR-016/FR-017: create from the header action's sheet, not an inline disclosure.
      await page.locator('.band-actions a[href="#new-group"]').click();
      await page.locator('#create_programme_id').selectOption(FULL_TIME);
      await page.locator('#create_academic_year_id').selectOption(ACADEMIC_YEAR);
      await page.locator('#create_label').fill(`جدول ${stamp}`);
      await page.getByTestId('group-create').getByRole('button', { name: 'إضافة' }).click();
      const group = /\/office\/groups\/([0-9a-f-]{36})/.exec(page.url())![1];

      let editor = '';
      try {
        // The versions page: Arabic, right to left, the seeded regular timetable is not offered for editing here.
        await page.goto('/s/sidr/director/office/timetables/versions');
        await expectRtl(page);
        await expect(page.getByRole('heading', { level: 1, name: 'النسخ والمسوّدات' })).toBeVisible();

        editor = await createSpecial(page, `رمضان ${stamp}`, 8, 33);
        await expectRtl(page);
        // The days start at the school's first teaching day: Sunday first, and Saturday for the Arabic programme.
        // (A wide screen with JavaScript hides the tabs behind the grid, so they are found by class, not by role.)
        const tabs = page.locator('.wg-head');
        await expect(tabs.first()).toContainText('الأحد');
        if (phone) await expect(page.locator('.wg-head:visible')).toHaveCount(1);

        // V8: Amina at 08:00, then a clash for her at 08:30 names what is booked and when.
        await addSlot(page, editor, { group: FIRST_A, day: SUNDAY, start: '08:00', end: '09:00', teacher: AMINA, room: ROOM_1 });
        await expect(page.locator('.banner').first()).toContainText('أُضيفت الحصة');
        const row = page.locator('.wg-slot');
        await expect(row).toHaveCount(1);
        await expect(row).toContainText('الأولى أ');
        await expect(row).toContainText('أمينة');

        await page.goto(`${editor}?day=${SUNDAY}&new=1`);
        await fillSlot(page, { group: THIRD_A, day: SUNDAY, start: '08:30', end: '09:30', teacher: AMINA });
        await expect(page.locator('[data-testid=slot-clashes]')).toContainText('أمينة');
        await expect(page.locator('[data-testid=slot-clashes]')).toContainText('الأولى أ');
        await expect(page.locator('[data-testid=slot-clashes]')).toContainText('08:00');
        // 09:00 straight after 09:00 is accepted (half-open).
        await fillSlot(page, { group: THIRD_A, day: SUNDAY, start: '09:00', end: '10:00', teacher: AMINA });
        await expect(page.locator('.banner').first()).toContainText('أُضيفت الحصة');

        // V10: Hind is not assigned to the new group; the form offers "assign this teacher and continue".
        await page.goto(`${editor}?day=${SUNDAY}&new=1`);
        await fillSlot(page, { group, day: SUNDAY, start: '10:00', end: '11:00', teacher: HIND });
        await expect(page.locator('.banner[data-kind=error]').first()).toContainText('غير مكلّف');
        await page.locator('#slot-sheet').getByRole('button', { name: 'كلّف هذا المعلّم وتابع' }).click();
        await expect(page.locator('.banner').first()).toContainText('أُضيفت الحصة');
        // A slot with no room warns and never blocks.
        await expect(page.locator('[data-testid=tt-warnings]')).toContainText('حصص بلا قاعة');

        // 066 FR-038: a lesson moved with the keys is saved at once, and the bar counts what differs.
        if (!phone) {
        await page.goto(`${editor}?day=${SUNDAY}`);
        const last = page.locator('.wg-col a.wg-lesson[data-move]', { hasText: `جدول ${stamp}` });
        await last.focus();
        await Promise.all([page.waitForResponse((r) => r.url().includes('/blocks')), page.keyboard.press('ArrowDown')]);
        await Promise.all([page.waitForURL(/notice=slot-saved/), page.keyboard.press('Enter')]);
        await expect(last).toHaveAttribute('data-start', '10:15');
        await expect(page.getByTestId('tt-changed')).toContainText('التغييرات');
        }

        // A stale revision: change the slot from two pages; the second save is refused.
        // On a wide screen the grid replaces the day list: its block is the link to the slot's form.
        const edit = page.locator('.wg-slot', { hasText: `جدول ${stamp}` });
        await edit.click();
        await expect(page.locator('#slot-sheet')).toBeVisible();
        const other = await page.context().newPage();
        await other.goto(page.url());
        await other.locator('#slot_end_time').fill('11:05');
        await other.locator('#slot-sheet').getByRole('button', { name: 'حفظ' }).click();
        await expect(other.locator('.banner').first()).toContainText('حُفظت الحصة');
        await other.close();
        await page.locator('#slot_end_time').fill('11:10');
        await page.locator('#slot-sheet').getByRole('button', { name: 'حفظ' }).click();
        await expect(page.locator('.banner[data-kind=error]').first()).toContainText('غيّر شخص آخر');

        // V12: the preview lists the people and the counts; publishing shows the progress banner, which polls.
        await page.goto(editor);
        await page.getByTestId('tt-publish').click();
        await expect(page.getByRole('heading', { level: 1, name: 'معاينة النشر' })).toBeVisible();
        await expect(page.getByTestId('pv-teachers')).toContainText('أمينة');
        await expect(page.getByTestId('pv-groups')).toContainText('الأولى أ');
        // The seeded regular timetable's own slots show as removed (a special timetable replaces it for its days): only the three it adds are counted.
        await expect(page.getByTestId('pv-change').filter({ hasText: 'مضافة' })).toHaveCount(3);
        await expect(page.getByTestId('pv-sessions')).toContainText('حصص تُنشأ');
        await page.getByTestId('pv-publish').getByRole('button', { name: 'نشر الجدول' }).click();
        await expect(page.locator('.banner').first()).toContainText('نُشر الجدول');
        const progress = page.getByTestId('publication-progress');
        await expect(progress).toBeVisible();
        // The banner polls every 5 seconds until the last 14-day window is done.
        await expect(progress).toHaveAttribute('data-state', 'done', { timeout: 20_000 });
        await expect(page.getByTestId('publication')).toContainText('الطلاب');

        // The history lists it; a teacher is refused every draft address (V11).
        await page.goto('/s/sidr/director/office/publications');
        await expect(page.getByTestId('publication-row').first()).toContainText(`رمضان ${stamp}`);
        const teacher = await browser.newContext({ baseURL });
        await teacher.addCookies(await sessionCookies(browser, baseURL!, AMINA_EMAIL));
        const tp = await teacher.newPage();
        const refused = await tp.goto(editor.replace('/director/', '/teacher/'));
        expect(refused?.status()).toBe(403);
        await teacher.close();
      } finally {
        if (editor) {
          await withdraw(page, editor).catch(() => undefined);
          // The group's sessions are withdrawn with it: archive it, as the groups suite does.
          await page.goto(`${GROUPS}/${group}`);
          await page.getByRole('button', { name: 'أرشفة المجموعة' }).first().click();
          await page.locator('#archive_reason').fill('انتهى الاختبار');
          await page.locator('#archive-dialog button[data-confirm]').click();
        }
      }
      void inDays;
    }),
  );
});
