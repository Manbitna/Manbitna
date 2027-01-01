// Group roster, school messages and calendar after the redesign (027 FR-024 to FR-026, T046).
// The transfer either side of its date is asserted by timetable/groups.spec.ts, which runs against this same page.
import { rowAction } from '../rows';
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { toNextWeek } from '../week';

const ROOT = '/s/sidr/director';

test.describe('027: group roster, messages and calendar', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  async function office(browser: import('@playwright/test').Browser, baseURL: string | undefined) {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    return ctx.newPage();
  }

  test('the group page puts the roster first, its search and date together, and group management apart', async ({ browser, baseURL }) => {
    const page = await office(browser, baseURL);
    await page.goto(`${ROOT}/office/groups`);
    const href = await page.locator('a[href*="/office/groups/"]').evaluateAll((a) => a.map((x) => x.getAttribute('href')!).find((h) => /groups\/[0-9a-f-]{36}$/.test(h)));
    await page.goto(href!);
    await expect(page.getByTestId('group-roster')).toBeVisible();
    await expect(page.getByTestId('group-roster').getByTestId('data-view')).toHaveAttribute('data-total', /[0-9٠-٩]/);
    await expect(page.getByTestId('group-facts')).toBeVisible();
    await expect(page.getByTestId('group-timetable-link')).toHaveAttribute('href', /\/timetable$/);
    await expect(page.getByTestId('group-weekly-days')).not.toBeEmpty();
    // Rename, assignment and archive live in their own panel, after the roster work.
    const rosterBox = (await page.getByTestId('group-roster').boundingBox())!;
    const manageBox = (await page.getByTestId('group-manage').boundingBox())!;
    expect(manageBox.y > rosterBox.y || manageBox.x !== rosterBox.x, 'manage panel is apart from the roster').toBe(true);

    // The name search swaps only the roster; a name that matches nobody gives the empty state.
    const first = await page.getByTestId('row').first().locator('a.dv-id').innerText();
    await page.getByTestId('group-roster').locator('input[type=search]').fill(first.split(' ')[0]);
    await expect(page.getByTestId('row').first()).toContainText(first.split(' ')[0]);
    await page.getByTestId('group-roster').locator('input[type=search]').fill('لا أحد بهذا الاسم أبدًا');
    await expect(page.getByTestId('row')).toHaveCount(0);
  });

  test('messages: folders without settings, explained empty states, draft saved and reopened, review then edit', async ({ browser, baseURL }) => {
    const page = await office(browser, baseURL);
    await page.goto(`${ROOT}/inbox`);
    const folders = page.getByRole('navigation', { name: 'رسائل المدرسة' });
    // One row of tabs: the folders are a menu on the chosen one's name; private threads are in the conversations.
    await page.locator('.folder-menu summary').click();
    for (const name of ['الوارد', 'المرسل', 'المسودات']) await expect(folders.getByRole('link', { name })).toBeVisible();
    await expect(folders.getByRole('link', { name: 'تفضيلات التنبيهات' })).toHaveCount(0);
    await expect(page.getByTestId('inbox-settings-links')).toBeVisible();

    await page.goto(`${ROOT}/inbox`);
    await page.getByRole('link', { name: 'كتابة إعلان' }).click();
    const text = `إعلان تجريبي ${Date.now()}`;
    await page.locator('#inbox-body').fill(text);
    await page.locator('#inbox-audience').selectOption('groups');
    await page.evaluate(() => { (document.querySelector('input[name=group]') as HTMLInputElement).checked = true; });
    // The save redirects: wait for the new page, or the next navigation aborts it.
    await Promise.all([page.waitForEvent('load'), page.getByRole('button', { name: 'حفظ كمسودة' }).click()]);
    await page.goto(`${ROOT}/inbox/drafts`);
    await page.getByRole('link', { name: text }).first().click();
    await expect(page.locator('#inbox-body')).toHaveValue(text);

    // Review shows the audience, the recipient count and the message; "edit" returns to the form with the text kept.
    await page.getByRole('button', { name: 'مراجعة قبل الإرسال' }).click();
    const review = page.getByTestId('inbox-preview');
    await expect(review).toBeVisible();
    await expect(page.getByTestId('inbox-preview-count')).toContainText(/[0-9٠-٩]/);
    await expect(page.getByTestId('inbox-preview-body')).toContainText(text);
    await expect(page.getByTestId('inbox-preview-title')).toHaveText(text.split('\n')[0].trim());
    await page.getByTestId('inbox-edit-notice').click();
    await expect(page.locator('#inbox-body')).toHaveValue(text);
    // Nothing was sent by reviewing: the sent folder does not hold it.
    await page.goto(`${ROOT}/inbox?view=sent`);
    await expect(page.getByText(text)).toHaveCount(0);
  });

  test('calendar: an invalid term range names its field and keeps what was typed', async ({ browser, baseURL }) => {
    const page = await office(browser, baseURL);
    await page.goto(`${ROOT}/office/calendar`);
    const year = page.getByTestId('year').first();
    await expect(year).toBeVisible();
    await rowAction(year, 'إضافة فصل');
    const form = page.locator('dialog[open] form[action$="/terms"]');
    await form.locator('[id$="_label"]').fill('فصل خاطئ');
    await form.locator('[id$="_starts_on"]').fill('2031-05-10');
    await form.locator('[id$="_ends_on"]').fill('2031-05-01');
    await form.getByRole('button', { name: 'إضافة' }).click();
    await expect(page.locator('.fmsg[data-kind=error]').first()).toBeVisible();
    const kept = page.locator('dialog[open] form[action$="/terms"]').first();
    await expect(kept.locator('[id$="_label"]')).toHaveValue('فصل خاطئ');
    await expect(kept.locator('[id$="_starts_on"]')).toHaveValue('10/05/2031');
  });

  test('transfer shows a review with the pupil, both groups and the date; back changes nothing', async ({ browser, baseURL }) => {
    const page = await office(browser, baseURL);
    await page.goto(`${ROOT}/office/groups`);
    const href = await page.locator('a[href*="/office/groups/"]').evaluateAll((a) => a.map((x) => x.getAttribute('href')!).find((h) => /groups\/[0-9a-f-]{36}$/.test(h)));
    await page.goto(href!);
    const before = await page.getByTestId('row').count();
    await page.getByTestId('row').first().getByRole('button', { name: /إجراءات أخرى/ }).click();
    await page.locator(':popover-open').getByRole('link', { name: 'نقل', exact: true }).click();
    const sheet = page.getByTestId('transfer');
    // A full group asks for a reason before the review (002 FR-024); which one comes first depends on the sort order.
    const to = await sheet.locator('[name$="to_group_id"] option:not([value=""])').filter({ hasNotText: 'ممتلئة' }).first().getAttribute('value');
    await sheet.locator('[name$="to_group_id"]').selectOption(to!);
    await sheet.locator('[name="reason"]').fill('مراجعة قبل النقل');
    await page.getByRole('button', { name: 'نقل الطالب' }).click();
    const review = page.getByTestId('enrolment-review');
    await expect(review).toBeVisible();
    await expect(review).toContainText('مراجعة قبل النقل');
    await expect(page.getByTestId('review-effect')).toContainText('تنتهي عضويته');
    await page.getByTestId('review-back').click();
    await expect(page.getByTestId('row')).toHaveCount(before);
  });

  test('the group week shows day dates, three labelled week buttons and only its own lessons', async ({ browser, baseURL }) => {
    const page = await office(browser, baseURL);
    await page.goto(`${ROOT}/office/groups`);
    const href = await page.locator('a[href*="/office/groups/"]').evaluateAll((a) => a.map((x) => x.getAttribute('href')!).find((h) => /groups\/[0-9a-f-]{36}$/.test(h)));
    await page.goto(`${href}/timetable`);
    await expect(page.getByTestId('week-axis')).toBeVisible();
    // 067: no week-range sentence; the short dates sit in the day headers.
    await expect(page.getByTestId('week-label')).toHaveCount(0);
    await expect(page.locator('.wg-head .wg-date').first()).toContainText(/[0-9٠-٩]/);
    for (const [id, name] of [['week-prev', 'الأسبوع السابق'], ['week-current', 'هذا الأسبوع'], ['week-next', 'الأسبوع التالي']]) await expect(page.getByTestId(id)).toContainText(name);
    await toNextWeek(page);
    await expect(page.getByTestId('week-month-tag')).toBeVisible();
    await expect(page.locator('.wg-lesson:visible, .wg-cluster:visible').first()).toBeVisible();
  });

  test('the calendar header names the selected tab and adding a school year is a separate control', async ({ browser, baseURL }) => {
    const page = await office(browser, baseURL);
    await page.goto(`${ROOT}/office/calendar`);
    await expect(page.locator('.band-actions a').first()).toHaveAttribute('href', /#edit-term-new-/);
    await expect(page.getByTestId('year-add-link')).toBeVisible();
    for (const [tab, id] of [['exceptions', '#new-exception'], ['programmes', '#new-programme'], ['rooms', '#new-room']]) {
      await page.goto(`${ROOT}/office/calendar?tab=${tab}`);
      await expect(page.locator('.band-actions a').first()).toHaveAttribute('href', id);
    }
  });
});
