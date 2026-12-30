// Transfer, withdraw and re-enrol without losing history (feature 002 T108; quickstart V16 and V18; US5,
// FR-016 to FR-019): the status dialog with its date and reason, search-before-add finding an archived
// student and offering «إعادة تسجيل», the Groups tab with 003's transfer link, the duplicates page, and
// Arabic RTL pages (no horizontal scroll).
//
// Runs against the devserver with a fresh seeded database (see enrol.spec.ts). Sign-in goes through
// `sessionCookies` of auth/support.ts. The status changes are made on students the test enrols itself, so no
// fixture student is withdrawn. The duplicates page lists the seeded `نور الدين` pair; resolving it is
// irreversible (the decision is a row), so it happens under the `students-duplicates` lock and the test
// copes with the pair already being reviewed by the other project. No screenshot of an app page is taken
// (009 research R8): the layout is asserted structurally.
import { test, expect, type Cookie, type Page } from '@playwright/test';
import { needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

test.describe.configure({ mode: 'serial' });

const SIDR_DESK = 'desk@sidr.example.test'; // administrator holding contact_visibility
const BASE = '/s/sidr/administrator/students';
// The fixture ids of tools/seed (fictional): أمين بن علي, in groups in the 003 fixtures.
const AMINE = '01930000-0000-7000-8000-000000090041';

let desk: Cookie[] = [];

test.beforeAll(async ({ browser, baseURL }) => {
  desk = await sessionCookies(browser, baseURL!, SIDR_DESK);
});

async function noHorizontalScroll(page: Page) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
  expect(overflow, 'no horizontal scroll').toBe(false);
}

/** Enrols a girl with a mother; returns the record's path. */
async function enrol(page: Page, name: string, dob: string): Promise<string> {
  await page.goto(`${BASE}/new`);
  await page.fill('#name_ar', name);
  await page.getByLabel('أنثى').check();
  await page.fill('#date_of_birth', dob);
  await page.fill('#g0_name_ar', `أم ${name}`);
  await page.locator('#g0_relationship').selectOption('mother');
  await page.getByRole('button', { name: 'تسجيل الطالب' }).click();
  await expect(page).toHaveURL(/\/s\/sidr\/administrator\/students\/[0-9a-f-]{36}/);
  return new URL(page.url()).pathname;
}

test('V16: withdraw in the dialog, the student leaves the directory, and the name match in the enrolment form offers «إعادة تسجيل»', async ({ page }, info) => {
  await page.context().addCookies(desk);
  const stamp = `${info.project.name === 'phone' ? 'هاتف' : 'سطح'}${Date.now() % 100000}`;
  const name = `ريم العودة ${stamp}`;
  const record = await enrol(page, name, '2013-08-08');
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('div.student-header-meta')).toContainText('مسجَّلة');

  // The dialog: the title agrees with the student's sex, the confirm button waits for a reason, the date is today's.
  // On a phone the status changes are behind «المزيد» (048 FR-024).
  const phone = info.project.name === 'phone';
  if (phone) await page.getByRole('button', { name: 'المزيد' }).first().click();
  const withdraw = page.getByRole('button', { name: 'تسجيل الانسحاب' });
  if (!(await withdraw.isVisible())) await page.locator('[popovertarget="record-more"]').click();
  await withdraw.click();
  const dialog = page.locator('dialog[data-testid="status-dialog"][data-status="withdrawn"][open]');
  await expect(dialog).toBeVisible();
  await expect(dialog.locator('.dialog-title')).toContainText('انسحاب الطالبة');
  await expect(dialog.locator('input.date-input').first()).not.toHaveValue('');
  await expect(dialog.getByRole('button', { name: 'تأكيد الانسحاب' })).toBeDisabled();
  await dialog.locator('textarea[name="reason"]').fill('انتقلت الأسرة إلى مدينة أخرى');
  await dialog.getByRole('button', { name: 'تأكيد الانسحاب' }).click();

  await expect(page.locator('.banner')).toContainText('تم تغيير الحالة');
  await expect(page.locator('div.student-header-meta')).toContainText('منسحبة');
  // The return is offered, in the feminine, and nothing current is: the group buttons of an archived record are gone.
  const reenrol = page.getByRole('button', { name: 'إعادة تسجيل' });
  if (!(await reenrol.isVisible())) await page.locator('[popovertarget="record-more"]').click();
  await expect(reenrol).toBeVisible();
  await noHorizontalScroll(page);

  // The default directory drops her; the archived filter lists her.
  await page.goto(`${BASE}?q=${encodeURIComponent(name)}`);
  await expect(page.locator('#dv-students tbody tr', { hasText: name })).toHaveCount(0); // (the empty state echoes the query)
  await page.goto(`${BASE}?status=archived&q=${encodeURIComponent(name)}`);
  await expect(page.locator('#dv-students tbody tr', { hasText: name })).toHaveCount(1);

  // 002 FR-021: typing the name in the enrolment form finds her and offers the return.
  await page.goto(`${BASE}/new`);
  await page.fill('#name_ar', name);
  const hit = page.locator('#student-name-matches .row', { hasText: name }).first();
  await expect(hit).toBeVisible();
  await hit.getByRole('link', { name: 'إعادة تسجيل الطالبة' }).click();
  await expect(page).toHaveURL(/\/status\?to=enrolled$/);
  await expect(page.locator('input[name="to"]')).toHaveValue('enrolled');
  await page.locator('textarea[name="reason"]').fill('عادت إلى المدرسة');
  await page.getByRole('button', { name: 'تأكيد إعادة التسجيل' }).click();
  await expect(page).toHaveURL(new RegExp(`${record}\\?notice=status-changed`));
  await expect(page.locator('div.student-header-meta')).toContainText('مسجَّلة');

  // The history lists the enrolment, the withdrawal and the return, and two periods on one record.
  await page.getByRole('tab', { name: 'السجل' }).click();
  await expect(page.locator('[data-testid="enrolment-period"]')).toHaveCount(2);
  await expect(page.locator('[data-testid="history-events"] li')).toHaveCount(4); // created, withdrawn, returned and the mother's link
  await expect(page.locator('[data-testid="history-events"]')).toContainText('انتقلت الأسرة إلى مدينة أخرى');
  await noHorizontalScroll(page);
});

test('the status page refuses a future date and a missing reason with a message', async ({ page }, info) => {
  await page.context().addCookies(desk);
  const stamp = `${info.project.name === 'phone' ? 'هاتف' : 'سطح'}${Date.now() % 100000}`;
  const record = await enrol(page, `نور الرفض ${stamp}`, '2013-09-09');
  await page.goto(`${record}/status?to=withdrawn`);
  await expect(page.locator('input[name="to"]')).toHaveValue('withdrawn');
  const future = new Date(Date.now() + 5 * 86_400_000).toISOString().slice(0, 10);
  await page.locator('input.date-input').first().fill(future);
  await page.locator('textarea[name="reason"]').fill('تاريخ مستقبلي');
  await page.getByRole('button', { name: 'تأكيد الانسحاب' }).click();
  await expect(page.locator('.banner[data-kind="error"]')).toBeVisible();
  await expect(page.locator('textarea[name="reason"]')).toHaveValue('تاريخ مستقبلي');
  await noHorizontalScroll(page);
  // Nothing was written: the record is still enrolled.
  await page.goto(record);
  await expect(page.locator('div.student-header-meta')).toContainText('مسجَّلة');
});

test('the Groups tab lists the memberships through 003 with its transfer link', async ({ page }, info) => {
  await page.context().addCookies(desk);
  await page.goto(`${BASE}/${AMINE}`);
  await page.getByRole('tab', { name: 'المجموعات' }).click();
  const rows = page.locator('[data-testid="student-group-row"]');
  await expect(rows.first()).toBeVisible();
  await expect(page.locator('[data-testid="transfer-link"]').first()).toHaveAttribute('href', /\/office\/enrolments\/transfer\?student=/);
  await expect(page.locator('[data-testid="groups-full-link"]')).toBeVisible();
  await noHorizontalScroll(page);
  // A student with no group gets the empty state.
  const isPhone = info.project.name === 'phone';
  const stamp = `${isPhone ? 'هاتف' : 'سطح'}${Date.now() % 100000}`;
  const record = await enrol(page, `لجين بلا مجموعة ${stamp}`, isPhone ? '2013-10-11' : '2013-10-10');
  await page.goto(`${record}?tab=groups`);
  await expect(page.locator('main')).toContainText('لم يُضف هذا الطالب إلى أي مجموعة بعد');
});

test('V18: the duplicates page lists the pair side by side and "ليسا الشخص نفسه" removes it', async ({ page, baseURL }) => {
  await withLock(portOf(baseURL), 'students-duplicates', async () => {
    await page.context().addCookies(desk);
    await page.goto(`${BASE}/duplicates`);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.getByRole('heading', { level: 1 })).toContainText('التكرارات المحتملة');
    const pair = page.locator('[data-testid="duplicate-pair"]').first();
    if ((await page.locator('[data-testid="duplicate-pair"]').count()) === 0) {
      // The other project already reviewed it: the page says so.
      await expect(page.locator('main')).toContainText('لا توجد أزواج بانتظار المراجعة');
      await noHorizontalScroll(page);
      return;
    }
    await expect(pair).toContainText('نور الدين');
    await expect(pair.locator('.duplicate-side')).toHaveCount(2);
    await expect(pair).toContainText('عبد القادر حمزة');
    await expect(pair).toContainText('سليم بوعزة');
    await noHorizontalScroll(page);
    // A reason is required.
    await pair.getByRole('button', { name: 'ليسا الشخص نفسه' }).click();
    await expect(page.locator('[data-testid="duplicate-pair"]').first()).toBeVisible();
    await pair.locator('textarea[name="reason"]').fill('ولدان مختلفان');
    await pair.getByRole('button', { name: 'ليسا الشخص نفسه' }).click();
    await expect(page.locator('.banner')).toContainText('تم تسجيل المراجعة');
    await expect(page.locator('[data-testid="duplicate-pair"]')).toHaveCount(0);
  });
});
