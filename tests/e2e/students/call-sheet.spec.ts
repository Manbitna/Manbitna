// The call sheet (feature 002 T053; quickstart V7 and V17; US2-2, SC-004, research R11): from the
// student record, two taps reach the call sheet and its `tel:+E164` link; the guardian's name and
// relationship are on screen before anything is dialled; the no-JavaScript `:target` fallback works;
// the unverified chip shows; and an administrator without contact_visibility gets no markup for the
// action at all. Nothing is placed or recorded by the server: the `tel:` link is read, never followed.
//
// Runs against the devserver with a fresh seeded database (see enrol.spec.ts). Sign-in goes through
// `sessionCookies` of auth/support.ts. Read-only, except that Nour is read under the `nour-settings`
// lock, because the settings suite changes that school's digits. No screenshot of an app page is taken
// (009 research R8).
import { test, expect, type Cookie, type Page } from '@playwright/test';
import { needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

const SIDR_DESK = 'desk@sidr.example.test'; // administrator holding contact_visibility
const NOUR_ADMIN = 'admin@nour.example.test'; // administrator without contact_visibility

// The fixture ids of tools/seed (fictional): أمين بن علي at Sidr, and Nour's first student.
const AMINE = '01930000-0000-7000-8000-000000090041';
const NOUR_FIRST = '01930000-0000-7000-8000-000000090061';
const RECORD = `/s/sidr/administrator/students/${AMINE}?tab=guardians`;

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

test('two taps from the record: the guardian row, then the call link; the name comes before the number', async ({ page }) => {
  await page.context().addCookies(desk);
  await page.goto(RECORD);
  await expect(page.locator('.guardian-row')).toHaveCount(2);
  // No dialog is open on arrival and no number is on the rows themselves.
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  for (const row of await page.locator('.guardian-row').all()) await expect(row).not.toContainText('0555');

  // Tap 1: the call action of فاطمة's row.
  const open = page.getByRole('link', { name: 'الاتصال بـفاطمة بن علي' });
  await expect(open).toBeVisible();
  await open.click();
  const sheet = page.locator('dialog.sheet[open]');
  await expect(sheet).toBeVisible();

  // Before dialling: who, which relationship, the number, the verified state.
  const who = sheet.locator('.call-sheet-who');
  const number = sheet.locator('.call-sheet-number bdi');
  await expect(who).toHaveText('الأم — فاطمة بن علي');
  await expect(number).toHaveText('0555 11 22 33');
  await expect(number).toHaveAttribute('dir', 'ltr');
  await expect(sheet.locator('.verified-chip')).toHaveText('رقم غير موثّق');
  await expect(sheet.locator('.verified-chip')).toHaveAttribute('data-verified', 'false');
  const a = (await who.boundingBox())!;
  const b = (await number.boundingBox())!;
  expect(a.y).toBeLessThan(b.y);

  // Tap 2: a plain `tel:` link with the number in E.164. It is the only way out of the sheet, and
  // 002 places and records nothing.
  const dial = sheet.getByRole('link', { name: 'اتصال' });
  await expect(dial).toBeVisible();
  await expect(dial).toHaveAttribute('href', 'tel:+213555112233');
  await expect(sheet.locator('a[href^="tel:"]')).toHaveCount(1);
  const box = (await dial.boundingBox())!;
  expect(box.height).toBeGreaterThanOrEqual(44);
  await noHorizontalScroll(page);

  // Escape closes the sheet and the page is as it was.
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog[open]')).toHaveCount(0);

  // The father's row opens his own sheet, with his own number.
  await page.getByRole('link', { name: 'الاتصال بـكريم بن علي' }).click();
  const second = page.locator('dialog.sheet[open]');
  await expect(second.locator('.call-sheet-who')).toHaveText('الأب — كريم بن علي');
  await expect(second.getByRole('link', { name: 'اتصال' })).toHaveAttribute('href', 'tel:+213555445566');
  await second.getByRole('button', { name: 'إغلاق' }).click();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
});

test('without JavaScript the row links to the sheet and the :target rule shows it', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  await context.addCookies(desk);
  const page = await context.newPage();
  await page.goto(RECORD);
  await expect(page.locator('dialog.sheet[id^="call-"]').first()).toBeHidden();

  await page.getByRole('link', { name: 'الاتصال بـفاطمة بن علي' }).click();
  await expect(page).toHaveURL(/#call-/);
  const sheet = page.locator('dialog.sheet:target');
  await expect(sheet).toBeVisible();
  await expect(sheet.locator('.call-sheet-who')).toHaveText('الأم — فاطمة بن علي');
  await expect(sheet.locator('.call-sheet-number bdi')).toHaveText('0555 11 22 33');
  await expect(sheet.getByRole('link', { name: 'اتصال' })).toHaveAttribute('href', 'tel:+213555112233');
  await expect(sheet.locator('.verified-chip')).toHaveText('رقم غير موثّق');

  // The close link goes back to the guardian's row; the sheet is hidden again.
  await sheet.getByRole('link', { name: 'إغلاق' }).click();
  await expect(page).toHaveURL(/#guardian-/);
  await expect(page.locator('dialog.sheet[id^="call-"]').first()).toBeHidden();
  await context.close();
});

test('the guardians are listed in priority order with the word of their desk check', async ({ page }) => {
  await page.context().addCookies(desk);
  await page.goto(RECORD);
  // Priority order: the mother (1) before the father (2), each row with its relationship.
  const rows = page.locator('.guardian-row');
  await expect(rows.nth(0)).toContainText('فاطمة بن علي');
  await expect(rows.nth(0)).toContainText('الأم');
  await expect(rows.nth(1)).toContainText('كريم بن علي');
  await expect(rows.nth(1)).toContainText('الأب');
  // Both fixture numbers are unverified: the row shows the word, never colour alone.
  await expect(rows.nth(0).locator('.verified-chip')).toHaveText('صلة غير موثّقة');
});

test('an administrator without contact_visibility gets no number, no email and no markup for the action', async ({ page, baseURL }) => {
  await withLock(portOf(baseURL), 'nour-settings', async () => {
    await page.context().addCookies(nour);
    await page.goto(`/s/nour/administrator/students/${NOUR_FIRST}?tab=guardians`);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    // Names and relationships are there.
    await expect(page.locator('.guardian-row')).toHaveCount(1);
    await expect(page.locator('.guardian-row').first()).toContainText('جميلة بن سالم');
    // The markup for the action is not emitted at all (not hidden by CSS).
    await expect(page.locator('[data-call-open]')).toHaveCount(0);
    await expect(page.locator('a[href^="tel:"]')).toHaveCount(0);
    await expect(page.locator('dialog.sheet[id^="call-"]')).toHaveCount(0);
    await expect(page.locator('.call-sheet')).toHaveCount(0);
    const html = await page.content();
    expect(html).not.toContain('tel:');
    expect(html).not.toContain('+213');
    expect(html).not.toContain('@example.test');
    await noHorizontalScroll(page);
  });
});

test('another school never shows a Sidr guardian, and a Sidr record is not found from Nour', async ({ page, baseURL }) => {
  await withLock(portOf(baseURL), 'nour-settings', async () => {
    await page.context().addCookies(nour);
    const response = await page.goto(`/s/nour/administrator/students/${AMINE}`);
    expect(response!.status()).toBe(404);
    await expect(page.locator('body')).not.toContainText('أمين بن علي');
    await expect(page.locator('body')).not.toContainText('فاطمة بن علي');
  });
});
