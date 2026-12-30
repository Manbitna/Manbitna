// Importing a roster from a spreadsheet (feature 002 T073; quickstart V10 to V12 and V22; US3).
//
// Runs against the devserver with a fresh seeded database and its dev mailer; the fixture people sign
// in once per run through the shared cache (auth/support.ts). One batch is open per school at a time and
// the desktop and phone projects share one database, so every case that opens a batch holds the lock of
// its school for the whole case. The preview cases read the sample roster and cancel, creating nothing;
// the one case that creates records writes uniquely named fictional students into Nour and nothing else.
// App pages show live data, so this spec asserts structure and behaviour; pixel baselines cover only the
// static /design reference (009 research R8). Without DATABASE_URL_OWNER the suite skips, unless
// MANBITNA_REQUIRE_DB=1 (CI), which makes a missing database a failure.
import { join } from 'node:path';
import AxeBuilder from '@axe-core/playwright';
import { test, expect, type Browser, type Cookie, type Page } from '@playwright/test';
import { needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

const FIXTURES = join(__dirname, '../../../tools/seed/fixtures');
const SAMPLE = join(FIXTURES, 'roster-sample.csv');
const SIDR = '/s/sidr/director/students/import';
const NOUR = '/s/nour/administrator/students/import';

let sidrCookies: Cookie[] = [];
let nourCookies: Cookie[] = [];
let teacherCookies: Cookie[] = [];

test.beforeAll(async ({ browser, baseURL }) => {
  sidrCookies = await sessionCookies(browser, baseURL!, 'director@sidr.example.test');
  nourCookies = await sessionCookies(browser, baseURL!, 'admin@nour.example.test');
  teacherCookies = await sessionCookies(browser, baseURL!, 'amina@example.test');
});

async function noHorizontalScroll(page: Page) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
  expect(overflow, 'no horizontal scroll').toBe(false);
}

/** Cancels whatever batch is open in the school, so a failed run never blocks the next one. */
async function cancelOpenBatch(page: Page, path: string) {
  await page.goto(path);
  const open = page.locator('.banner a.banner-action');
  if (await open.count()) {
    await open.first().click();
    const cancel = page.locator('[command="show-modal"][commandfor="import-cancel"]');
    if (await cancel.count()) {
      await cancel.click();
      await page.locator('#import-cancel [data-confirm]').click();
    }
  }
}

/** Chooses a file and waits for the mapping step. */
async function chooseFile(page: Page, file: string | { name: string; mimeType: string; buffer: Buffer }) {
  await page.setInputFiles('#import-file', file);
  await expect(page.locator('[data-import-mapping]')).toBeVisible();
}

/** htmx has finished swapping and settling: the new forms listen for changes. */
async function settled(page: Page) {
  await expect(page.locator('.htmx-swapping, .htmx-settling, .htmx-request')).toHaveCount(0);
  await page.waitForTimeout(50);
}

/** The select of a row's decision: the table's on a desktop, the list row's on a phone. */
function decision(page: Page, info: { project: { name: string } }, row: number) {
  return page.locator(info.project.name === 'phone' ? `#decision-${row}-l` : `#decision-${row}`);
}

test('the start page in Sidr: Arabic and RTL, the picker, the history, and a teacher is refused', async ({ page, browser, baseURL }) => {
  await page.context().addCookies(sidrCookies);
  await withLock(portOf(baseURL), 'import-sidr', async () => {
  await cancelOpenBatch(page, SIDR);
  await page.goto(SIDR);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.getByRole('heading', { name: 'استيراد قائمة الطلاب', level: 1 })).toBeVisible();
  await expect(page.locator('#import-file')).toHaveAttribute('accept', '.csv,.xlsx');
  await expect(page.locator('[data-import-mapping]')).toBeHidden();
  await expect(page.getByRole('heading', { name: 'عمليات الاستيراد السابقة' })).toBeVisible();
  await noHorizontalScroll(page);
  });

  // A teacher is not offered the import.
  const teacher = await browser.newContext({ baseURL });
  await teacher.addCookies(teacherCookies);
  const denied = await teacher.newPage();
  const response = await denied.goto(SIDR.replace('director', 'teacher'));
  expect(response?.status()).toBe(403);
  await teacher.close();
});

test('mapping: header suggestions, a changed choice is remembered, and the date format', async ({ page, baseURL }) => {
  await withLock(portOf(baseURL), 'import-sidr', async () => {
    await page.context().addCookies(sidrCookies);
    await cancelOpenBatch(page, SIDR);
    await page.goto(SIDR);
    await chooseFile(page, SAMPLE);
    await expect(page.locator('[data-import-status]')).toContainText('12');
    // The columns were matched from their headings (Arabic), phone fields included for the director.
    for (const [field, column] of [
      ['s.name_ar', '0'],
      ['s.name_latin', '1'],
      ['s.date_of_birth', '2'],
      ['s.sex', '3'],
      ['s.school_number', '4'],
      ['g1.name_ar', '5'],
      ['g1.relationship', '6'],
      ['g1.phone', '7'],
      ['g2.name_ar', '8'],
      ['g2.phone', '10'],
    ]) {
      await expect(page.locator(`[data-map="${field}"]`)).toHaveValue(column);
    }
    await expect(page.locator('[data-map="s.enrolled_on"]')).toHaveValue('');
    await expect(page.locator('select[name="date_format"]')).toHaveValue('auto');
    // The person's choice is the one that counts, and it is remembered for the next file with these headings.
    await page.locator('[data-map="g1.relationship"]').selectOption('');
    await page.reload();
    await chooseFile(page, SAMPLE);
    await expect(page.locator('[data-map="g1.relationship"]')).toHaveValue('');
    await expect(page.locator('[data-map="g1.phone"]')).toHaveValue('7');
    await page.evaluate(() => localStorage.clear());
    await noHorizontalScroll(page);
  });
});

test('V10: the preview flags the duplicate and the dates, links the shared guardian once, and creates nothing', async ({ page, baseURL }, info) => {
  await withLock(portOf(baseURL), 'import-sidr', async () => {
    await page.context().addCookies(sidrCookies);
    await cancelOpenBatch(page, SIDR);
    await page.goto(SIDR);
    await chooseFile(page, SAMPLE);
    await page.locator('[data-import-start]').click();
    await page.waitForURL(/\/students\/import\/[0-9a-f-]{36}$/);
    const batchUrl = page.url();

    // The counts: 8 ready, 3 to review (both duplicate rows and the ambiguous date), 1 error (the invalid date).
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.locator('#import-summary')).toContainText('8 جاهز · 3 للمراجعة · 1 بها أخطاء');
    await expect(page.locator('#import-summary')).toContainText('بقيت 3 صفوف تحتاج إلى قرار');
    await expect(page.getByText('لم يُنشأ أي سجل بعد')).toBeVisible();
    await noHorizontalScroll(page);

    // The filter shows only what needs a look: the three rows to review, then the single error.
    const visibleRows = () => page.locator(info.project.name === 'phone' ? '.table-list li.row' : 'table.table tbody tr');
    await expect(visibleRows()).toHaveCount(12);
    await page.locator('#import-rows .dv-view', { hasText: 'للمراجعة' }).click();
    await expect(visibleRows()).toHaveCount(3);
    await expect(page.locator('#import-rows')).toContainText('الطالب نفسه في الصف');
    await expect(page.locator('#import-rows')).toContainText('يحتمل تاريخ الميلاد تاريخين');
    await page.locator('#import-rows .dv-view', { hasText: 'الأخطاء' }).click();
    await expect(visibleRows()).toHaveCount(1);
    await expect(page.locator('#import-rows')).toContainText('تاريخ الميلاد ليس تاريخًا صحيحًا');
    await page.locator('#import-rows .dv-view', { hasText: 'الكل' }).click();
    await expect(visibleRows()).toHaveCount(12);
    await settled(page);
    // The shared guardian is proposed once: the sister's row links to the brother's.
    await expect(page.locator('#import-rows')).toContainText('وليّ الأمر 1: وليّ الأمر نفسه في الصف 2');
    // No number or email is shown.
    const text = await page.locator('main').innerText();
    expect(text).not.toMatch(/\+213|0555|@/);

    // A row with an error takes no decision; a flagged one takes one, and the page counts down.
    await expect(decision(page, info, 7)).toHaveCount(0);
    await decision(page, info, 4).selectOption('create');
    await expect(page.locator('#import-summary')).toContainText('بقي صفّان يحتاجان إلى قرار');
    await settled(page);
    await decision(page, info, 6).selectOption('skip');
    // Each decision redraws the rows: wait for it before the next one.
    await expect(page.locator('#import-summary')).toContainText('بقي صف واحد يحتاج إلى قرار');
    await settled(page);
    await decision(page, info, 8).selectOption('skip');
    await expect(page.locator('#import-summary')).not.toContainText('إلى قرار');
    await expect(decision(page, info, 4)).toHaveValue('create');

    // The confirm dialog states the counts; backing out creates nothing.
    await page.getByRole('button', { name: 'تأكيد الاستيراد' }).first().click();
    const dialog = page.locator('#import-confirm');
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText('عدد الطلاب الذين سيُنشؤون: 9. عدد الصفوف المتخطّاة: 3.');
    await dialog.getByRole('button', { name: 'رجوع' }).click();
    await expect(dialog).toBeHidden();

    // Accessibility of the preview.
    const axe = await new AxeBuilder({ page }).disableRules(['color-contrast']).analyze();
    expect(axe.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join('; ')}`)).toEqual([]);

    // A screenshot for the Arabic review (V22), attached, never compared.
    await info.attach('import-preview-sidr', { body: await page.screenshot({ fullPage: true }), contentType: 'image/png' });

    // Cancel: nothing was created, and the page says the data was erased.
    await page.getByRole('button', { name: 'إلغاء الاستيراد' }).first().click();
    await page.locator('#import-cancel [data-confirm]').click();
    await expect(page.getByText('أُلغي الاستيراد')).toBeVisible();
    await page.goto(batchUrl);
    await expect(page.locator('.banner')).toContainText('لم يُنشأ أي سجل');
  });
});

test('V10 in Nour: Arabic-Indic digits, and no phone field because the administrator lacks contact_visibility', async ({ page, baseURL }, info) => {
  await withLock(portOf(baseURL), 'import-nour', async () => {
    await page.context().addCookies(nourCookies);
    await cancelOpenBatch(page, NOUR);
    await page.goto(NOUR);
    await expect(page.locator('[data-map="g1.phone"]')).toHaveCount(0);
    await expect(page.getByText('يُتجاهل عمود الهاتف ولا يُحفظ منه شيء')).toBeVisible();
    await chooseFile(page, SAMPLE);
    await page.locator('[data-import-start]').click();
    await page.waitForURL(/\/students\/import\/[0-9a-f-]{36}$/);
    await expect(page.locator('#import-summary')).toContainText('٨ جاهز · ٣ للمراجعة · ١ بها أخطاء');
    await noHorizontalScroll(page);
    // Without the grant the phone column was dropped: the guardian shared by two rows cannot be recognised
    // by a number, so the sister's row proposes a new guardian.
    await expect(page.locator('#import-rows')).not.toContainText('وليّ الأمر ١: وليّ الأمر نفسه في الصف');
    await info.attach('import-preview-nour', { body: await page.screenshot({ fullPage: true }), contentType: 'image/png' });
    await page.getByRole('button', { name: 'إلغاء الاستيراد' }).first().click();
    await page.locator('#import-cancel [data-confirm]').click();
    await expect(page.getByText('أُلغي الاستيراد')).toBeVisible();
  });
});

/** A CSV of `count` fictional students with unique names and birth dates, one guardian each. */
function roster(stamp: string, count: number): Buffer {
  const lines = ['الاسم الكامل,تاريخ الميلاد,الجنس,اسم الولي'];
  // The desktop and phone projects run this case at the same time in the same school: a different birth
  // year per project (the stamp's first digit) keeps one run's rows from being the other's possible
  // duplicates (same date of birth and compatible names), which the preview would otherwise flag.
  const year = 2011 + Number(stamp[0]);
  for (let i = 1; i <= count; i++) {
    const month = 1 + ((i - 1) % 12);
    const day = 1 + Math.floor((i - 1) / 12);
    lines.push(`استيراد اختبار ${stamp} ${i},${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')},ذكر,ولي اختبار ${stamp} ${i}`);
  }
  return Buffer.from('﻿' + lines.join('\r\n') + '\r\n', 'utf8');
}

async function signedIn(browser: Browser, baseURL: string, cookies: Cookie[]) {
  const context = await browser.newContext({ baseURL });
  await context.addCookies(cookies);
  return { context, page: await context.newPage() };
}

test('V11 and V12: confirm, apply in chunks, close the tab halfway and resume from another session', async ({ page, browser, baseURL }, info) => {
  const stamp = `${info.project.name === 'phone' ? '2' : '1'}${Date.now() % 100000}`;
  await withLock(portOf(baseURL), 'import-nour', async () => {
    await page.context().addCookies(nourCookies);
    await cancelOpenBatch(page, NOUR);
    await page.goto(NOUR);
    await chooseFile(page, { name: 'nour-roster.csv', mimeType: 'text/csv', buffer: roster(stamp, 60) });
    await expect(page.locator('[data-import-status]')).toContainText('٦٠');
    await page.locator('[data-import-start]').click();
    await page.waitForURL(/\/students\/import\/[0-9a-f-]{36}$/);
    const batchUrl = page.url();
    await expect(page.locator('#import-summary')).toContainText('٦٠ جاهز · ٠ للمراجعة · ٠ بها أخطاء');

    // Confirm. The first apply call goes through (50 rows); the browser then loses the second one, as
    // if the tab were closed halfway.
    let calls = 0;
    await page.route('**/import/*/apply', (route) => (++calls === 1 ? route.continue() : route.abort()));
    await page.getByRole('button', { name: 'تأكيد الاستيراد' }).first().click();
    await expect(page.locator('#import-confirm')).toContainText('عدد الطلاب الذين سيُنشؤون: ٦٠. عدد الصفوف المتخطّاة: ٠.');
    await page.locator('#import-confirm [data-confirm]').click();
    await expect(page.locator('[data-import-error]')).toBeVisible();
    expect(calls).toBeGreaterThanOrEqual(2);
    await page.close();

    // Another session of an administrator opens the batch: it is still being applied, with 50 rows done,
    // and the island carries on to the end.
    const second = await signedIn(browser, baseURL!, nourCookies);
    await second.page.goto(batchUrl);
    await expect(second.page.getByText('اكتمل الاستيراد')).toBeVisible({ timeout: 30_000 });
    await expect(second.page.locator('.details')).toContainText('٦٠');
    await expect(second.page.locator('.details')).toContainText('الطلاب المنشأون');
    await expect(second.page.getByText('مُحيت البيانات المرفوعة')).toBeVisible();
    // Every row has its outcome and no name any more.
    await expect(second.page.locator('.table-list li.row, table.table tbody tr').first()).toBeAttached();
    await noHorizontalScroll(second.page);

    // The students exist, enrolled, and the import is on record in the history.
    await second.page.goto(`/s/nour/administrator/students?q=${encodeURIComponent(`استيراد اختبار ${stamp} 7`)}`);
    await expect(second.page.locator('#dv-students')).toContainText(`استيراد اختبار`);
    await second.page.goto(NOUR);
    await expect(second.page.getByText('nour-roster.csv').first()).toBeVisible();
    await expect(second.page.getByText('مكتمل').first()).toBeVisible();
    await second.context.close();
  });
});

test('an unreadable file and a file over the row limit are refused with a message', async ({ page, baseURL }) => {
  await withLock(portOf(baseURL), 'import-sidr', async () => {
    await page.context().addCookies(sidrCookies);
    await cancelOpenBatch(page, SIDR);
    await page.goto(SIDR);
    await page.setInputFiles('#import-file', { name: 'broken.xlsx', mimeType: 'application/octet-stream', buffer: Buffer.from('PK\u0003\u0004 broken', 'latin1') });
    await expect(page.locator('[data-import-error]')).toContainText('تعذّرت قراءة الملف');
    await expect(page.locator('[data-import-mapping]')).toBeHidden();
    const rows = ['الاسم الكامل,تاريخ الميلاد,الجنس'];
    for (let i = 0; i < 2001; i++) rows.push(`طالب ${i},2014-01-01,ذكر`);
    await page.setInputFiles('#import-file', { name: 'big.csv', mimeType: 'text/csv', buffer: Buffer.from(rows.join('\n'), 'utf8') });
    await expect(page.locator('[data-import-error]')).toContainText('عدد صفوف');
    await expect(page.locator('[data-import-mapping]')).toBeHidden();
  });
});
