// The student directory (feature 002 T052; quickstart V6 and V17; US2): search as you type, the status
// and attention filters, rows below 600 px, the empty state, and the RTL structure of the directory
// and the record in both fixture schools.
//
// Runs against the devserver with a fresh seeded database and its dev mailer (see enrol.spec.ts). The
// fixture people sign in through `sessionCookies` of auth/support.ts, which signs each address in once per
// run; this spec never signs anyone in itself. It only reads: other suites enrol students into the same
// database at the same time, so no assertion counts the school's students. Nour is read under the
// `nour-settings` lock, because the settings suite changes that school's digits and name. Pixel
// baselines cover only the static /design reference (009 research R8): this spec asserts the structure
// and behaviour of app pages, whose data is live, and takes no screenshot of them.
import AxeBuilder from '@axe-core/playwright';
import { test, expect, type Cookie, type Page } from '@playwright/test';
import { needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

const SIDR_DESK = 'desk@sidr.example.test'; // administrator holding contact_visibility
const NOUR_ADMIN = 'admin@nour.example.test'; // administrator without contact_visibility
const SIDR_TEACHER2 = 'teacher2@sidr.example.test'; // a teacher with no group yet

const SIDR = '/s/sidr/administrator/students';
const NOUR = '/s/nour/administrator/students';

let desk: Cookie[] = [];
let nour: Cookie[] = [];
let teacher: Cookie[] = [];

test.beforeAll(async ({ browser, baseURL }) => {
  desk = await sessionCookies(browser, baseURL!, SIDR_DESK);
  nour = await sessionCookies(browser, baseURL!, NOUR_ADMIN);
  teacher = await sessionCookies(browser, baseURL!, SIDR_TEACHER2);
});

async function noHorizontalScroll(page: Page) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
  expect(overflow, 'no horizontal scroll').toBe(false);
}

const rows = (page: Page) => page.locator('#student-list table.table tbody tr:visible, #student-list li.row:visible');

/**
 * Searches the way a person does: types in the field. With htmx on the page the rows follow after 250 ms
 * (`hx-trigger="input changed delay:250ms"`); without it (htmx is not vendored yet) the same GET form is
 * submitted with Enter and the page reloads with the query. Either way the caller then waits for rows.
 */
async function search(page: Page, text: string) {
  await page.fill('#q', text);
  if (await page.evaluate(() => 'htmx' in window)) return;
  await Promise.all([page.waitForURL((u) => u.searchParams.get('q') === text), page.press('#q', 'Enter')]);
}

test('search: the rows follow the query, with or without vowel marks, by Latin spelling, guardian and number', async ({ page }) => {
  await page.context().addCookies(desk);
  await page.goto(SIDR);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(rows(page).first()).toBeVisible();
  const before = await rows(page).count();
  expect(before).toBeGreaterThan(0);
  expect(before).toBeLessThanOrEqual(25);

  // The form carries the htmx enhancement of the contract, and is a plain GET form besides.
  const form = page.locator('form.directory-form');
  await expect(form).toHaveAttribute('method', 'get');
  await expect(form).toHaveAttribute('hx-trigger', /input changed delay:250ms/);
  await expect(form).toHaveAttribute('hx-target', '#student-list');

  // `إِيمَان` without its marks and with a bare alef. With htmx, typing is the whole interaction and the
  // page is not navigated; the marker survives only then.
  const live = await page.evaluate(() => 'htmx' in window);
  const marker = await page.evaluate(() => ((window as unknown as { __kept: number }).__kept = 42));
  await search(page, 'ايمان');
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toContainText('إِيمَان');
  if (live) expect(await page.evaluate(() => (window as unknown as { __kept?: number }).__kept)).toBe(marker);
  await expect(page).toHaveURL(/[?&]q=/);

  // The Latin spelling and a school ID.
  await search(page, 'Mohamed');
  await expect(rows(page).first()).toContainText('مُحَمَّد أَمِين');
  await expect(rows(page).first()).toContainText('S26-');

  // A guardian's name: the row says through whom.
  await search(page, 'فاطمة بن علي');
  await expect(rows(page).first().locator('.row-secondary, .cell-sub')).toContainText('عبر: الأم فاطمة بن علي');

  // This administrator holds contact_visibility: the last digits of a number find the children, and the
  // number itself is never in the rows.
  await search(page, '112233');
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).first().locator('.row-secondary, .cell-sub')).toContainText('عبر رقم:');
  await expect(page.locator('#student-list')).not.toContainText('0555');
  await expect(page.locator('#student-list')).not.toContainText('+213');
  await noHorizontalScroll(page);
});

test('without JavaScript the same form is a plain GET and the rows come with the page', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  await context.addCookies(desk);
  const page = await context.newPage();
  await page.goto(`${SIDR}?q=${encodeURIComponent('إيمان')}`);
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toContainText('إِيمَان');
  // The apply button is there and the form is a GET.
  await expect(page.locator('form.directory-form')).toHaveAttribute('method', 'get');
  await page.fill('#q', 'محمد');
  await Promise.all([page.waitForURL(/q=/), page.locator('form.directory-form button[type="submit"]').click()]);
  await expect(rows(page).first()).toContainText('مُحَمَّد أَمِين');
  await context.close();
});

test('the status and attention filters list what the office has to do', async ({ page }) => {
  await page.context().addCookies(desk);
  await page.goto(SIDR);
  // The attention filter exists for the office, with the five reasons in Arabic.
  const attention = page.locator('#attention');
  await expect(attention).toBeVisible();
  await expect(attention.locator('option')).toHaveText(['كل الطلاب', 'بلا وليّ أمر', 'بلا رقم', 'رقم غير موثّق', 'صلة غير موثّقة', 'بلا دافع']);
  await attention.selectOption('unverified_phone');
  await expect(page).toHaveURL(/attention=unverified_phone/);
  await expect(rows(page).first()).toBeVisible();
  for (const text of await rows(page).locator('.row-secondary, .cell-sub').allTextContents()) {
    expect(text).toContain('رقم غير موثّق');
  }

  // The status filter is a segmented control: current by default, archived and all.
  await page.goto(SIDR);
  const seg = page.getByRole('radiogroup');
  await expect(seg.getByLabel('الحاليون')).toBeChecked();
  await seg.getByRole('radio', { name: 'المؤرشفون' }).check();
  await expect(page).toHaveURL(/status=archived/);
  // Nobody is archived in the fixtures: the empty state says so (a second suite may have changed that).
  const archived = await rows(page).count();
  if (archived === 0) await expect(page.locator('#student-list .empty')).toContainText('لا طلاب بهذه الحالة');
  await seg.getByRole('radio', { name: 'الكل' }).check();
  await expect(rows(page).first()).toBeVisible();
});

test('responsive rows: aligned desktop columns and full-width list targets below 600 px', async ({ page }, info) => {
  await page.context().addCookies(desk);
  await page.goto(SIDR);
  await expect(rows(page).first()).toBeVisible();
  const width = page.viewportSize()!.width;
  if (info.project.name === 'phone') {
    expect(width).toBeLessThan(600);
    await expect(page.locator('#student-list .table-wrap')).toBeHidden();
    const row = rows(page).first().locator('.row-main');
    const box = (await row.boundingBox())!;
    expect(box.height).toBeGreaterThanOrEqual(44);
    expect(box.width).toBeGreaterThan(width * 0.85);
    await expect(rows(page).first().locator('.row-primary')).toBeVisible();
  } else {
    await expect(page.locator('#student-list .table-wrap')).toBeVisible();
    await expect(page.locator('#student-list .table-wrap')).toHaveAttribute('data-full', 'true');
    await expect(page.locator('#student-list ul.table-list')).toBeHidden();
    await expect(page.locator('#student-list table thead th')).toHaveCount(3);
    await expect(rows(page).first().locator('.cell-link')).toBeVisible();
    await expect(rows(page).first().locator('bdi.ltr')).toHaveCSS('direction', 'ltr');
  }
  await noHorizontalScroll(page);
  // The name is the row's first line; the school ID is isolated inside the Arabic line.
  await expect(rows(page).first()).toContainText(/S26-\d{3}/);
});

test('the empty state names the query and gives a hint; a teacher sees only the students of her group', async ({ page, browser, baseURL }) => {
  await page.context().addCookies(desk);
  await page.goto(`${SIDR}?q=${encodeURIComponent('لا أحد بهذا الاسم')}`);
  await expect(rows(page)).toHaveCount(0);
  await expect(page.locator('#student-list .empty')).toContainText('لا نتائج مطابقة لـ«لا أحد بهذا الاسم»');
  await expect(page.locator('#student-list .empty')).toContainText('من غير تشكيل');

  const context = await browser.newContext({ baseURL });
  await context.addCookies(teacher);
  const t = await context.newPage();
  await t.goto('/s/sidr/teacher/students');
  // The second teacher teaches «الثانية ب» (003's group fixtures): its twelve students, and nobody else.
  await expect(rows(t)).toHaveCount(12);
  await expect(t.locator('#student-list')).toContainText('سلمى بوزيد');
  await expect(t.locator('#student-list')).not.toContainText('مُحَمَّد أَمِين');
  await expect(t.locator('#attention')).toHaveCount(0); // work lists are the office's
  await expect(t.getByRole('link', { name: 'تسجيل طالب' })).toHaveCount(0);
  // A student's record outside her reach is the Arabic 403 with no data.
  await t.goto(`${SIDR}/01930000-0000-7000-8000-000000091019`.replace('administrator', 'teacher'));
  await expect(t.locator('[data-page="forbidden"]')).toBeVisible();
  await expect(t.locator('body')).not.toContainText('مُحَمَّد أَمِين');
  await context.close();
});

test('RTL structure of the directory and the record in Sidr', async ({ page }) => {
  await page.context().addCookies(desk);
  await page.goto(SIDR);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('html')).toHaveAttribute('lang', 'ar');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('الطلاب');
  await expect(rows(page).first().locator('.row-primary, .cell-link')).toHaveCSS('direction', 'rtl');
  // Sidr writes Latin digits; the search field is the first control and the rows follow it.
  const field = (await page.locator('#q').boundingBox())!;
  const first = (await rows(page).first().boundingBox())!;
  expect(field.y).toBeLessThan(first.y);
  const results = await new AxeBuilder({ page }).include('main').analyze();
  expect(results.violations.map((v) => `${v.id}: ${v.help}`)).toEqual([]);

  // The record: header, tabs, the school ID as a left-to-right isolate.
  await search(page, 'أمين بن علي');
  await expect(rows(page)).toHaveCount(1);
  await rows(page).first().locator('a.row-main, a.cell-link').click();
  await expect(page).toHaveURL(/\/students\/[0-9a-f-]{36}/);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('أمين بن علي');
  await expect(page.locator('.student-id').first()).toHaveCSS('direction', 'ltr');
  await page.getByRole('tab', { name: 'أولياء الأمور' }).click();
  await expect(page.locator('.guardian-row')).toHaveCount(2);
  await noHorizontalScroll(page);
});

test('the second school: its own students, its own digits, and no number search without the grant', async ({ page, baseURL }) => {
  await withLock(portOf(baseURL), 'nour-settings', async () => {
    await page.context().addCookies(nour);
    await page.goto(NOUR);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(rows(page).first()).toBeVisible();
    // Nothing of Sidr: a Sidr student's name finds nobody here.
    await search(page, 'أمين بن علي');
    await expect(page.locator('#student-list .empty')).toBeVisible();
    // Nour's students and their Arabic-Indic digits (the school's setting; the settings suite restores it).
    await search(page, 'تلميذ');
    await expect(rows(page).first()).toContainText('تلميذ ٠١');
    await expect(rows(page).first()).toContainText(/N26-\d{3}|٠|١/);
    // One of its guardians has the same number as a Sidr guardian. This administrator holds no
    // contact_visibility, so the number finds nothing and the field does not offer it.
    await search(page, '112233');
    await expect(page.locator('#student-list .empty')).toBeVisible();
    await expect(page.locator('label[for="q"]')).not.toContainText('رقم هاتفه');
    await expect(page.locator('body')).not.toContainText('+213');
    await noHorizontalScroll(page);
  });
});
