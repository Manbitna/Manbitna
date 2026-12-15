// Feature 006 receipts milestone (quickstart scenarios 10-13; FR-008, FR-009): a desk payment issues a
// numbered receipt, the page is A5 landscape right to left, the desk prints it once as the original,
// and the payer opens a copy from their statement. Numbering, freezing and access rules are covered
// over HTTP in crates/app/tests/tuition_receipts.rs and tests/access/tests/tuition_receipts.rs.
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

const BASE = '/s/sidr/director/finance/tuition';
const KARIM = 'karim.benali@example.test';

test.beforeEach(() => needsDatabase(test.skip));

test('a payment gives a numbered receipt the desk prints and the payer reads as a copy', async ({ browser, baseURL }) => {
  const desk = await browser.newContext({ baseURL: baseURL! });
  await desk.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await desk.newPage();

  // A charge and a payment for the fixtures' Benali family, as the desk does it.
  await page.goto(`${BASE}/charges/new`);
  await page.fill('#q', 'أمين');
  await page.locator('[data-testid="charge-student-results"] a').first().click();
  const payer = page.locator('select[name="payer"]');
  await payer.selectOption((await payer.locator('option', { hasText: 'كريم' }).getAttribute('value'))!);
  await page.locator('select[name="kind"]').selectOption('tuition');
  await page.fill('input[name="description"]', `رسوم ${Date.now()}`);
  await page.fill('input[name="month"]', '2026-11');
  await page.fill('input[name="amount"]', '8500');
  await page.fill('input[name="due_on"]', '2026-11-05');
  await page.locator('[data-testid="charge-form"] button[type="submit"]').click();
  const charge = new URL(page.url()).pathname.split('/charges/')[1];
  await page.locator('main a[href*="/payers/"]').first().click();
  const account = new URL(page.url()).pathname;
  await page.goto(`${account}/payments/new`);
  await page.fill('input[name="received_on"]', '2026-12-03');
  await page.fill('input[name="amount"]', '8500');
  await page.fill(`input[name="alloc_${charge}"]`, '8500');
  await page.locator('main form button[type="submit"]').last().click();

  // The account offers the new receipt; the page is right to left with the approved fields.
  await page.locator('[data-testid="print-new-receipt"]').click();
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  const receipt = page.locator('[data-testid="receipt"]');
  await expect(receipt).toBeVisible();
  await expect(page.locator('[data-testid="receipt-charge"]')).toContainText('حقوق التمدرس لشهر نوفمبر');
  await expect(page.locator('[data-testid="receipt-words"]')).toContainText('ثمانية آلاف وخمسمائة دينار جزائري');
  // Viewing is a copy.
  await expect(page.locator('[data-testid="receipt-mark"]')).toContainText('نسخة');
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow).toBeLessThanOrEqual(0);

  // The desk print is the original: no copy mark. The page, not a redirect, so a reload cannot reprint.
  await page.evaluate(() => { window.print = () => {}; });
  await page.locator('[data-testid="receipt-print"]').click();
  await expect(page.locator('[data-testid="receipt"]')).toBeVisible();
  await expect(page.locator('[data-testid="receipt-mark"]')).toHaveCount(0);

  // The payer opens a copy from their statement.
  const family = await browser.newContext({ baseURL: baseURL! });
  await family.addCookies(await sessionCookies(browser, baseURL!, KARIM));
  const statement = await family.newPage();
  await statement.goto('/s/sidr/guardian/statement');
  await statement.locator('a[href*="/statement/receipts/"]').first().click();
  await expect(statement.locator('[data-testid="receipt"]')).toBeVisible();
  await expect(statement.locator('[data-testid="receipt-mark"]')).toContainText('نسخة');
  await desk.close();
  await family.close();
});
