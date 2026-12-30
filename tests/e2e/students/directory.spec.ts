// The student directory (feature 002 T052; quickstart V6 and V17; US2): search as you type, the views
// and filters of the data view (046), rows below 600 px, the empty state, and the RTL structure of the directory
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

const list = (page: Page) => page.locator('#dv-students');
const rows = (page: Page) => page.locator('#dv-students [data-testid="row"]:visible');

/** Searches the way a person does: types in the field, and the list follows after 250 ms. */
async function search(page: Page, text: string) {
  await page.fill('#dv-q-students', text);
  await expect.poll(() => new URL(page.url()).searchParams.get('q')).toBe(text);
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
  const form = page.locator('form.dv-bar');
  await expect(form).toHaveAttribute('method', 'get');
  await expect(form).toHaveAttribute('hx-trigger', /input delay:250ms/);
  await expect(form).toHaveAttribute('hx-target', '#dv-students');

  // `إِيمَان` without its marks and with a bare alef. With htmx, typing is the whole interaction and the
  // page is not navigated; the marker survives only then.
  const marker = await page.evaluate(() => ((window as unknown as { __kept: number }).__kept = 42));
  await search(page, 'ايمان');
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toContainText('إِيمَان');
  expect(await page.evaluate(() => (window as unknown as { __kept?: number }).__kept)).toBe(marker);
  await expect(page).toHaveURL(/[?&]q=/);

  // The Latin spelling. The school ID is optional on the row (056 FR-003), so it is not asserted.
  await search(page, 'Mohamed');
  await expect(rows(page).first()).toContainText('مُحَمَّد أَمِين');

  // A guardian's name: the row says through whom.
  await search(page, 'فاطمة بن علي');
  await expect(rows(page).first()).toContainText('عبر: الأم فاطمة بن علي');

  // This administrator holds contact_visibility: the last digits of a number find the children, and the
  // number itself is never in the rows.
  await search(page, '112233');
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).first()).toContainText('عبر رقم:');
  await expect(list(page).locator('tbody')).not.toContainText('0555');
  await expect(list(page).locator('tbody')).not.toContainText('+213');
  await noHorizontalScroll(page);
});

test('without JavaScript the same form is a plain GET and the rows come with the page', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  await context.addCookies(desk);
  const page = await context.newPage();
  await page.goto(`${SIDR}?q=${encodeURIComponent('إيمان')}`);
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toContainText('إِيمَان');
  // The form is a GET: Enter sends it.
  await expect(page.locator('form.dv-bar')).toHaveAttribute('method', 'get');
  await page.fill('#dv-q-students', 'محمد');
  await Promise.all([page.waitForURL(/q=%D9%85%D8%AD%D9%85%D8%AF/), page.press('#dv-q-students', 'Enter')]);
  await expect(rows(page).first()).toContainText('مُحَمَّد أَمِين');
  await context.close();
});

test('the views and the guardian filter list what the office has to do', async ({ page }) => {
  await page.context().addCookies(desk);
  await page.goto(SIDR);
  const views = page.locator('.dv-views a');
  await expect(views.first()).toHaveAttribute('aria-current', 'page');
  await expect(views).toHaveCount(4);

  // The guardian filter is the office's: in the bar when there is room, else behind «تصفية».
  const open = page.locator('.dv-fbtn');
  if (await open.isVisible()) await open.click();
  await page.locator('select[name="guardian"]').selectOption('unverified');
  if (await page.locator('.dv-apply').isVisible()) await page.locator('.dv-apply').click();
  await expect(page).toHaveURL(/guardian=unverified/);
  await expect(rows(page).first()).toBeVisible();

  // An older link still filters, by the reason it names.
  await page.goto(`${SIDR}?attention=unverified_phone`);
  await expect(page.locator('.dv-view[aria-current]')).toHaveCount(1);
  await expect(rows(page).first()).toBeVisible();

  // Nobody is archived in the fixtures (a second suite may have changed that).
  await page.goto(SIDR);
  await page.locator('.dv-view[href*="view=archived"]').click();
  await expect(page).toHaveURL(/view=archived/);
  if ((await rows(page).count()) === 0) await expect(list(page).locator('.dv-empty')).toBeVisible();
});

test('one row height of 56 px from 600 px, rows of 72 px or more below, the name always first', async ({ page }) => {
  await page.context().addCookies(desk);
  await page.goto(SIDR);
  await expect(rows(page).first()).toBeVisible();
  const phone = page.viewportSize()!.width < 600;
  const heights = await rows(page).evaluateAll((all) => [...new Set(all.map((r) => Math.round(r.getBoundingClientRect().height)))]);
  if (phone) {
    // 009 FR-040: two lines of details, and the status and the button under them, but no more.
    expect(Math.min(...heights)).toBeGreaterThanOrEqual(71);
    expect(Math.max(...heights)).toBeLessThanOrEqual(119);
  } else {
    expect(heights).toHaveLength(1);
    expect(Math.abs(heights[0] - 56)).toBeLessThanOrEqual(1);
  }
  await expect(rows(page).first().locator('.dv-second')).toBeVisible({ visible: phone });
  await noHorizontalScroll(page);
});

test('the empty state names the query and gives a hint; a teacher sees only the students of her group', async ({ page, browser, baseURL }) => {
  await page.context().addCookies(desk);
  await page.goto(`${SIDR}?q=${encodeURIComponent('لا أحد بهذا الاسم')}`);
  await expect(rows(page)).toHaveCount(0);
  await expect(list(page).locator('.dv-empty')).toContainText('لا نتائج مطابقة لـ«لا أحد بهذا الاسم»');
  await expect(list(page).locator('.dv-empty')).toContainText('من غير تشكيل');

  const context = await browser.newContext({ baseURL });
  await context.addCookies(teacher);
  const t = await context.newPage();
  await t.goto('/s/sidr/teacher/students');
  // The second teacher teaches «الثانية ب» (003's group fixtures): its twelve students, and nobody else.
  await expect(rows(t)).toHaveCount(12);
  await expect(list(t)).toContainText('سلمى بوزيد');
  await expect(list(t)).not.toContainText('مُحَمَّد أَمِين');
  await expect(t.locator('select[name="guardian"]')).toHaveCount(0); // work lists are the office's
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
  await expect(rows(page).first().locator('.dv-id')).toHaveCSS('direction', 'rtl');
  // Sidr writes Latin digits; the search field is the first control and the rows follow it.
  const field = (await page.locator('#dv-q-students').boundingBox())!;
  const first = (await rows(page).first().boundingBox())!;
  expect(field.y).toBeLessThan(first.y);
  const results = await new AxeBuilder({ page }).include('main').analyze();
  expect(results.violations.map((v) => `${v.id}: ${v.help}`)).toEqual([]);

  // The record: header, tabs, the school ID as a left-to-right isolate.
  await search(page, 'أمين بن علي');
  await expect(rows(page)).toHaveCount(1);
  await rows(page).first().locator('a.dv-id').click();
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
    await expect(list(page).locator('.dv-empty')).toBeVisible();
    // Nour's students and their Arabic-Indic digits (the school's setting; the settings suite restores it).
    await search(page, 'تلميذ');
    await expect(rows(page).first()).toContainText('تلميذ ٠١');
    await expect(rows(page).first()).toContainText(/N26-\d{3}|٠|١/);
    // One of its guardians has the same number as a Sidr guardian. This administrator holds no
    // contact_visibility, so the number finds nothing and the field does not offer it.
    await search(page, '112233');
    await expect(list(page).locator('.dv-empty')).toBeVisible();
    await expect(page.locator('#dv-q-students')).not.toHaveAttribute('aria-label', /رقم هاتفه/);
    await expect(page.locator('body')).not.toContainText('+213');
    await noHorizontalScroll(page);
  });
});
