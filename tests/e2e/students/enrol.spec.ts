// Enrol a student with guardians (feature 002 T032; quickstart V1 to V4 and V18; US1).
//
// Runs against the devserver with a fresh seeded database (MANBITNA_FRESH_DATABASE, switched on by
// playwright.config.ts when DATABASE_URL_OWNER is set) and its dev mailer: the sign-in code is read
// from /dev/outbox. Sidr's desk administrator (who holds contact_visibility and reads Arabic) and Nour's
// administrator (who does not) sign in once each per project. Fictional data only. Without
// DATABASE_URL_OWNER the suite skips, unless MANBITNA_REQUIRE_DB=1 (CI), which makes a missing
// database a failure.
import AxeBuilder from '@axe-core/playwright';
import { test, expect, type Cookie, type Page } from '@playwright/test';
import { needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

test.describe.configure({ mode: 'serial' });

const SIDR_ADMIN = 'desk@sidr.example.test';
const NOUR_ADMIN = 'admin@nour.example.test';

// The one sign-in cache of the run (auth/support.ts): a fixture person never signs in on their own,
// because sign-in codes are limited to 3 per address per 15 minutes.
let sidrCookies: Cookie[] = [];
let nourCookies: Cookie[] = [];

test.beforeAll(async ({ browser, baseURL }) => {
  sidrCookies = await sessionCookies(browser, baseURL!, SIDR_ADMIN);
  nourCookies = await sessionCookies(browser, baseURL!, NOUR_ADMIN);
});

const SIDR_NEW = '/s/sidr/administrator/students/new';
const NOUR_NEW = '/s/nour/administrator/students/new';

/** The student fields every case fills: the name, the sex, the date of birth. */
async function fillStudent(page: Page, name: string, dob: string) {
  await page.fill('#name_ar', name);
  await page.getByLabel('ذكر').check();
  await page.fill('#date_of_birth', dob);
}

async function noHorizontalScroll(page: Page) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
  expect(overflow, 'no horizontal scroll').toBe(false);
}

test('the form in Sidr: Arabic and RTL, matches while typing, digits of the school, single column on a phone', async ({ page }, info) => {
  await page.context().addCookies(sidrCookies);
  await page.goto(SIDR_NEW);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  // 002 FR-021: one enrolment form; the separate search step is only the no-script fallback, and the name
  // fields surface school-local matches while typing.
  await expect(page.getByRole('heading', { name: 'ابحث قبل الإضافة' })).toHaveCount(0);
  await expect(page.locator('#q')).toHaveCount(0);
  await page.fill('#g0_name_ar', 'فاطمة');
  await expect(page.locator('#guardian-matches-0')).toContainText('فاطمة بن علي');
  await expect(page.locator('#guardian-matches-0 [data-guardian-id]').first()).toBeVisible();
  // Sidr writes digits as 1, 2, 3; the desk administrator holds contact_visibility, so the number field is there.
  await expect(page.getByText('وليّ الأمر 1')).toBeVisible();
  await expect(page.locator('#g0_phone')).toBeVisible();
  await expect(page.locator('#g0_phone')).toHaveAttribute('dir', 'ltr');
  await noHorizontalScroll(page);

  if (info.project.name === 'phone') {
    // One column: the two name fields are stacked at the same start edge.
    const a = await page.locator('#name_ar').boundingBox();
    const b = await page.locator('#name_latin').boundingBox();
    expect(Math.abs(a!.x - b!.x)).toBeLessThan(2);
    expect(b!.y).toBeGreaterThan(a!.y);
  }
  // Pixel baselines cover only the static /design reference (009 research R8): app pages show
  // live data (today's date, generated numbers), so this spec asserts structure and behaviour.
});

test('the form in Nour: Arabic-Indic digits, and no number field without contact_visibility', async ({ page, baseURL }, info) => {
  // The settings suites change Nour's digits for a moment.
  await withLock(portOf(baseURL), 'nour-settings', async () => {
    await page.context().addCookies(nourCookies);
    await page.goto(NOUR_NEW);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.getByText('وليّ الأمر ١')).toBeVisible();
    await expect(page.locator('#g0_name_ar')).toBeVisible();
    await expect(page.locator('#g0_phone')).toHaveCount(0);
    await expect(page.locator('body')).not.toContainText('رقم الهاتف');
    await noHorizontalScroll(page);
    // Pixel baselines cover only the static /design reference (009 research R8): app pages show
    // live data (today's date, generated numbers), so this spec asserts structure and behaviour.
  });
});

test('V1 and V2: a name with diacritics survives the round trip and the record shows the guardians in order', async ({ page }, info) => {
  await page.context().addCookies(sidrCookies);
  await page.goto(SIDR_NEW);
  const phone = info.project.name === 'phone';
  // A later failure retries the entire serial group against the already populated database.
  const attempt = info.retry ? ` إعادة ${info.retry}` : '';
  // Not «أمين»: the suites that search for the seeded one would find this pupil first.
  const name = `مُحَمَّد نَبِيلٌ ${phone ? 'الهَاتِف' : 'السَّطْح'}${attempt}`;
  const suffix = 1 + Number(!phone) + info.retry * 2;
  const guardianPhone = `0555 90 00 ${String(suffix).padStart(2, '0')}`.replace(/\d/g, digit => '٠١٢٣٤٥٦٧٨٩'[Number(digit)]);
  await fillStudent(page, name, phone ? '2014-04-04' : '2013-03-03');
  await page.fill('#g0_name_ar', 'هُدَى الجَزَائِرِي');
  await page.locator('#g0_relationship').selectOption('mother');
  await page.fill('#g0_phone', guardianPhone);
  await page.getByTestId('guardian-1').locator('summary').click();
  await page.fill('#g1_name_ar', 'عُمَر الجَزَائِرِي');
  await page.locator('#g1_relationship').selectOption('father');
  await page.getByLabel('الدافع').nth(1).check();
  await page.getByRole('button', { name: 'تسجيل الطالب' }).click();

  await expect(page).toHaveURL(/\/s\/sidr\/administrator\/students\/[0-9a-f-]{36}/);
  await expect(page.locator('.banner')).toContainText('تم تسجيل الطالب');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('.student-id')).toHaveCSS('direction', 'ltr');
  // 048 FR-015, FR-024: the pupil's other pages, beside the details; on a phone, in the header.
  const followUp = page.locator(phone ? '.record-hero .page-actions' : '[data-testid=student-follow-up]');
  await expect(followUp.locator('a[href$="/timetable"]')).toBeVisible();
  await expect(followUp.getByRole('link')).not.toHaveCount(0);
  await page.getByRole('tab', { name: 'أولياء الأمور' }).click();
  const rows = page.locator('.guardian-row');
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toContainText('هُدَى الجَزَائِرِي');
  await expect(rows.nth(0)).toContainText('الأم');
  await expect(rows.nth(1)).toContainText('عُمَر الجَزَائِرِي');
  await expect(rows.nth(1)).toContainText('الأب');
  // The desk administrator holds contact_visibility, so the call sheet of user story 2 is there (call-sheet.spec.ts
  // covers it); the rows themselves never show a number, and the sheet is closed until the row's action opens it.
  await expect(rows.nth(0)).not.toContainText('0555');
  await expect(rows.nth(0)).not.toContainText('٠٥٥٥');
  await expect(page.locator('dialog.sheet[id^="call-"][open]')).toHaveCount(0);
  await noHorizontalScroll(page);
  // Pixel baselines cover only the static /design reference (009 research R8): app pages show
  // live data (today's date, generated numbers), so this spec asserts structure and behaviour.
});

test('V18: a third نور الدين asks for the confirmation, and nothing is saved before it', async ({ page }) => {
  await page.context().addCookies(sidrCookies);
  await page.goto(SIDR_NEW);
  await fillStudent(page, 'نور الدين', '2014-09-09');
  await page.fill('#g0_name_ar', 'وليّ الثالث');
  await page.locator('#g0_relationship').selectOption('father');
  await page.getByRole('button', { name: 'تسجيل الطالب' }).click();

  await expect(page).toHaveURL(/\/students$/);
  await expect(page.locator('.banner[data-kind="warning"]')).toContainText('يوجد طالب بالاسم نفسه');
  await expect(page.locator('input[name="confirm_distinct"]')).toBeVisible();
  await expect(page.getByLabel('ليسا الشخص نفسه')).toBeVisible();
  await expect(page.locator('#name_ar')).toHaveValue('نور الدين');
  await expect(page.locator('#g0_name_ar')).toHaveValue('وليّ الثالث');
  await page.getByLabel('ليسا الشخص نفسه').check();
  await page.getByRole('button', { name: 'تسجيل الطالب' }).click();
  await expect(page).toHaveURL(/\/s\/sidr\/administrator\/students\/[0-9a-f-]{36}/);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('نور الدين');
});

test('the submit works without JavaScript', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL, javaScriptEnabled: false, storageState: undefined });
  await context.addCookies(sidrCookies);
  const page = await context.newPage();
  await page.goto(SIDR_NEW);
  const name = `طالب بلا سكربت ${info.project.name}`;
  await page.fill('#name_ar', name);
  await page.getByLabel('أنثى').check();
  await page.fill('#date_of_birth', '2015-05-05'); // the native date input: an ISO value
  await page.fill('#g0_name_ar', 'وليّة بلا سكربت');
  await page.locator('#g0_relationship').selectOption('mother');
  await page.getByRole('button', { name: 'تسجيل الطالب' }).click();
  await expect(page).toHaveURL(/\/s\/sidr\/administrator\/students\/[0-9a-f-]{36}/);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
  await expect(page.locator('body')).toContainText('مسجَّلة'); // the status word follows the student's sex
  await context.close();
});

// Accessibility of the pages of this story: axe over the form (both schools), the conflict page and
// the record, with the same rules as the /design suite.
async function axeViolations(page: Page) {
  const results = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  return results.violations.map((v) => `${v.id} (${v.impact}): ${v.help}\n   ` + v.nodes.slice(0, 6).map((n) => n.target.join(' ')).join('\n   '));
}

test('axe finds nothing on the form, the conflict page and the record', async ({ page, browser, baseURL }, info) => {
  await page.context().addCookies(sidrCookies);
  await page.goto(SIDR_NEW);
  let found = await axeViolations(page);
  expect(found, found.join('\n')).toEqual([]);

  await fillStudent(page, 'نور الدين', '2014-09-09');
  await page.fill('#g0_name_ar', `وليّ الفحص ${info.project.name}`);
  await page.locator('#g0_relationship').selectOption('father');
  await page.getByRole('button', { name: 'تسجيل الطالب' }).click();
  await expect(page.locator('.banner[data-kind="warning"]')).toBeVisible();
  found = await axeViolations(page);
  expect(found, found.join('\n')).toEqual([]);

  await page.getByLabel('ليسا الشخص نفسه').check();
  await page.getByRole('button', { name: 'تسجيل الطالب' }).click();
  await expect(page).toHaveURL(/\/students\/[0-9a-f-]{36}/);
  for (const tab of ['', '?tab=guardians']) {
    await page.goto(page.url().split('?')[0] + tab);
    found = await axeViolations(page);
    expect(found, found.join('\n')).toEqual([]);
  }

  const nour = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  await nour.addCookies(nourCookies);
  const tab = await nour.newPage();
  await tab.goto(NOUR_NEW);
  found = await axeViolations(tab);
  expect(found, found.join('\n')).toEqual([]);
  await nour.close();
});
