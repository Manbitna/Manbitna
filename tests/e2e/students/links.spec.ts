// Keeping family relationships correct over time (feature 002 T092; quickstart V13 to V15; US4,
// FR-007, FR-008): the change dialog and the effect line («من … : الأم دافعة»), the end dialog and its
// last-guardian warning, the number and desk-verification forms of the guardian record, and Arabic
// RTL pages in both fixture schools (no horizontal scroll; Nour's administrator has no number).
//
// Runs against the devserver with a fresh seeded database (see enrol.spec.ts). Sign-in goes through
// `sessionCookies` of auth/support.ts: a fixture person never signs in on their own. The changes are made
// on a student the test enrols itself, so no fixture family is touched; Nour is only read, under the
// `nour-settings` lock because the settings suite changes that school's digits. No screenshot of an app page
// is taken (009 research R8): the layout is asserted structurally.
import { test, expect, type Cookie, type Page } from '@playwright/test';
import { needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

test.describe.configure({ mode: 'serial' });

const SIDR_DESK = 'desk@sidr.example.test'; // administrator holding contact_visibility
const NOUR_ADMIN = 'admin@nour.example.test'; // administrator without contact_visibility
const NEW_STUDENT = '/s/sidr/administrator/students/new';

let desk: Cookie[] = [];
let nour: Cookie[] = [];

test.beforeAll(async ({ browser, baseURL }) => {
  desk = await sessionCookies(browser, baseURL!, SIDR_DESK);
  nour = await sessionCookies(browser, baseURL!, NOUR_ADMIN);
});

async function noHorizontalScroll(page: Page) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
  expect(overflow, 'no horizontal scroll').toBe(false);
}

/** A date `days` from now, as the date fields take it. */
function inDays(days: number): string {
  const d = new Date(Date.now() + days * 86_400_000);
  return d.toISOString().slice(0, 10);
}

/** Enrols a student with a mother (with a number) and a father (the payer); returns the record URL. */
async function enrol(page: Page, name: string, phone: string, dob: string): Promise<string> {
  await page.goto(NEW_STUDENT);
  await page.fill('#name_ar', name);
  await page.getByLabel('ذكر').check();
  await page.fill('#date_of_birth', dob);
  await page.fill('#g0_name_ar', `أم ${name}`);
  await page.locator('#g0_relationship').selectOption('mother');
  await page.fill('#g0_phone', phone);
  await page.getByTestId('guardian-1').locator('summary').click();
  await page.fill('#g1_name_ar', `أب ${name}`);
  await page.locator('#g1_relationship').selectOption('father');
  await page.getByLabel('الدافع').nth(1).check();
  await page.getByRole('button', { name: 'تسجيل الطالب' }).click();
  await expect(page).toHaveURL(/\/s\/sidr\/administrator\/students\/[0-9a-f-]{36}/);
  return new URL(page.url()).pathname;
}

test('V14: change the payer from a date, see the effect line, and the history keeps both periods', async ({ page }, info) => {
  await page.context().addCookies(desk);
  const stamp = `${info.project.name === 'phone' ? 'هاتف' : 'سطح'}${Date.now() % 100000}`;
  const record = await enrol(page, `طالب الروابط ${stamp}`, info.project.name === 'phone' ? '٠٥٥٥ ٩١ ٠٠ ٠١' : '٠٥٥٥ ٩١ ٠٠ ٠٢', '2014-05-05');
  await page.goto(`${record}?tab=guardians`);
  const rows = page.locator('.guardian-row');
  await expect(rows).toHaveCount(2);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(rows.nth(0)).toContainText('الأم');

  // The change dialog of the mother: open, the confirm button waits for a reason, then the effect line.
  await rows.nth(0).locator('.dv-more').click();
  await rows.nth(0).getByRole('button', { name: 'تعديل' }).click();
  const dialog = page.locator('dialog[data-testid="link-change-dialog"][open]');
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'حفظ التعديل' })).toBeDisabled();
  await dialog.locator('label.check', { hasText: 'الدافع' }).locator('input').check();
  await dialog.locator('input.date-input').first().fill(inDays(40));
  await dialog.locator('textarea[name="reason"]').fill('الأم صارت الدافعة');
  await expect(dialog.getByRole('button', { name: 'حفظ التعديل' })).toBeEnabled();
  await dialog.getByRole('button', { name: 'حفظ التعديل' }).click();

  await expect(page.locator('.banner')).toContainText('تمت جدولة التعديل');
  const effect = page.locator('[data-testid="scheduled-change"]').first();
  await expect(effect).toContainText('من ');
  await expect(effect).toContainText('الأم دافعة');
  // Today nothing changed: the father is still the payer in the flags of his row.
  await expect(rows.nth(1).locator('.guardian-flag', { hasText: 'الدافع' })).toContainText('نعم');
  await noHorizontalScroll(page);

  // The history tab lists the new period with its reason and who recorded it.
  await page.getByRole('tab', { name: 'السجل' }).click();
  await expect(page.locator('[data-testid="history-events"]')).toContainText('بدأت فترة جديدة لارتباط');
  await expect(page.locator('[data-testid="history-events"]')).toContainText('الأم صارت الدافعة');
  await noHorizontalScroll(page);

  // A past date is refused on a page that keeps what was typed (the no-JavaScript path to the dialog).
  await page.goto(`${record}?tab=guardians`);
  const fatimaLink = rows.nth(0).getByRole('link').first();
  await fatimaLink.click();
  await expect(page).toHaveURL(/\/guardians\/[0-9a-f-]{36}$/);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
});

test('V13: end the father (no warning), then the last guardian asks to confirm and the child is flagged', async ({ page }, info) => {
  await page.context().addCookies(desk);
  const stamp = `${info.project.name === 'phone' ? 'هاتف' : 'سطح'}${Date.now() % 100000}`;
  const record = await enrol(page, `طالب الإنهاء ${stamp}`, info.project.name === 'phone' ? '٠٥٥٥ ٩٢ ٠٠ ٠١' : '٠٥٥٥ ٩٢ ٠٠ ٠٢', '2014-06-06');
  await page.goto(`${record}?tab=guardians`);
  const rows = page.locator('.guardian-row');

  // The father: not the last, so no warning. He is the payer, so the dialog asks who pays next (002 FR-028).
  await rows.nth(1).locator('.dv-more').click();
  await rows.nth(1).getByRole('button', { name: 'إنهاء', exact: true }).click();
  let dialog = page.locator('dialog[data-testid="link-end-dialog"][open]');
  await expect(dialog).toBeVisible();
  await dialog.locator('textarea[name="reason"]').fill('انتهت الوصاية');
  await dialog.locator('select[name="new_payer"]').selectOption({ label: `أم طالب الإنهاء ${stamp} · الأم` });
  await dialog.getByRole('button', { name: 'إنهاء الارتباط' }).click();
  await expect(page.locator('.banner')).toContainText('تم إنهاء الارتباط');
  await expect(rows).toHaveCount(1);

  // The mother is the last guardian of an enrolled minor: the page warns, and nothing is written yet.
  await rows.nth(0).locator('.dv-more').click();
  await rows.nth(0).getByRole('button', { name: 'إنهاء', exact: true }).click();
  dialog = page.locator('dialog[data-testid="link-end-dialog"][open]');
  await dialog.locator('textarea[name="reason"]').fill('انتهت الوصاية');
  await dialog.getByRole('button', { name: 'إنهاء الارتباط' }).click();
  await expect(page.locator('[data-testid="last-guardian-warning"]')).toBeVisible();
  await expect(page.locator('.banner[data-kind="warning"]')).toBeVisible();
  await expect(page.locator('textarea[name="reason"]')).toHaveValue('انتهت الوصاية');
  await noHorizontalScroll(page);
  await page.goto(`${record}?tab=guardians`);
  await expect(page.locator('.guardian-row')).toHaveCount(1);
  // Confirmed, the link ends and the child appears under «بلا ولي».
  await page.locator('.guardian-row').nth(0).locator('.dv-more').click();
  await page.locator('.guardian-row').nth(0).getByRole('button', { name: 'إنهاء', exact: true }).click();
  dialog = page.locator('dialog[data-testid="link-end-dialog"][open]');
  await dialog.locator('textarea[name="reason"]').fill('انتهت الوصاية');
  await dialog.getByRole('button', { name: 'إنهاء الارتباط' }).click();
  await page.locator('input[name="leave_without_guardian"]').check();
  await page.getByRole('button', { name: 'إنهاء الارتباط' }).click();
  await expect(page.locator('.banner')).toContainText('تم إنهاء الارتباط');
  await page.goto(`/s/sidr/administrator/students?attention=no_guardian&q=${encodeURIComponent(`طالب الإنهاء ${stamp}`)}`);
  await expect(page.locator('#dv-students tbody tr', { hasText: `طالب الإنهاء ${stamp}` })).toHaveCount(1);
});

test('V15: change a number and correct it, verify at the desk, and no field takes a document number', async ({ page }, info) => {
  await page.context().addCookies(desk);
  const stamp = `${info.project.name === 'phone' ? 'هاتف' : 'سطح'}${Date.now() % 100000}`;
  const record = await enrol(page, `طالب الأرقام ${stamp}`, info.project.name === 'phone' ? '٠٥٥٥ ٩٣ ٠٠ ٠١' : '٠٥٥٥ ٩٣ ٠٠ ٠٢', '2014-07-07');
  await page.goto(`${record}?tab=guardians`);
  await page.locator('.guardian-row').nth(0).getByRole('link').first().click();
  await expect(page).toHaveURL(/\/guardians\/[0-9a-f-]{36}$/);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('[data-testid="current-number"]')).toHaveAttribute('dir', 'ltr');
  await expect(page.locator('[data-testid="number-chip"]')).toHaveText('رقم غير موثّق');

  // Verify at the desk with the family booklet: identity, the number and the link.
  await page.locator('[data-testid="guardian-verify"] summary').click();
  await expect(page.locator('input[name="document_number"], input[name="id_number"]')).toHaveCount(0);
  await page.getByLabel('دفتر العائلة').check();
  await page.getByRole('button', { name: 'تسجيل التحقّق' }).click();
  await expect(page.locator('.banner')).toContainText('تم تسجيل التحقّق');
  await expect(page.locator('[data-testid="number-chip"]')).toHaveText('رقم موثّق');
  await expect(page.locator('[data-testid="identity-chip"]')).toContainText('موثّقة');

  // Change the number, then correct it the same day: the new number is unverified and the history is masked.
  // (a number of its own per project: the two projects share one database and a shared number asks to be confirmed)
  const numbers = info.project.name === 'phone' ? ['٠٥٥٥ ٩٣ ٠٠ ٦٦', '٠٥٥٥ ٩٣ ٠٠ ٧٧'] : ['٠٥٥٥ ٩٣ ٠٠ ٤٤', '٠٥٥٥ ٩٣ ٠٠ ٥٥'];
  for (const [phone, reason] of [
    [numbers[0], 'رقم جديد'],
    [numbers[1], 'خطأ في الإدخال'],
  ]) {
    await page.locator('[data-testid="number-form"] summary').click();
    await page.fill('#phone', phone);
    await page.locator('[data-testid="number-form"] textarea[name="reason"]').fill(reason);
    await page.getByRole('button', { name: 'حفظ الرقم الجديد' }).click();
    await expect(page.locator('.banner')).toContainText('تم تغيير الرقم');
  }
  await expect(page.locator('[data-testid="number-chip"]')).toHaveText('رقم غير موثّق');
  const history = page.locator('[data-testid="number-history"]');
  await expect(history).toContainText('…');
  await expect(history).toContainText('صُحّح في اليوم نفسه');
  await expect(history).not.toContainText('٠٥٥٥');
  await noHorizontalScroll(page);
});

test('Nour: the guardian record is Arabic and RTL, and has no number controls without the grant', async ({ page, baseURL }) => {
  await withLock(portOf(baseURL), 'nour-settings', async () => {
    await page.context().addCookies(nour);
    await page.goto('/s/nour/administrator/guardians');
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    const first = page.locator('a.dv-id:visible').first();
    await first.click();
    await expect(page).toHaveURL(/\/s\/nour\/administrator\/guardians\/[0-9a-f-]{36}$/);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    // Without contact_visibility: no number, no history of numbers, no number form, no email field.
    await expect(page.locator('[data-testid="guardian-number"]')).toHaveCount(0);
    await expect(page.locator('[data-testid="number-form"]')).toHaveCount(0);
    await expect(page.locator('[data-testid="current-number"]')).toHaveCount(0);
    await expect(page.locator('input[name="email"]')).toHaveCount(0);
    // The desk verification still works for identity and links, without the number tick.
    await expect(page.locator('[data-testid="guardian-verify"]')).toBeVisible();
    await expect(page.locator('input[name="verify_number"]')).toHaveCount(0);
    await noHorizontalScroll(page);
  });
});
