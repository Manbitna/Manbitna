// Feature 006 receipts milestone (T057; quickstart scenarios 10-16; FR-008, FR-009, FR-011):
// single-month A5 landscape PDF, split payment with credit, multi-page continuation, guardian
// statement copy (desktop + phone), and the second fixture school (Arabic-Indic digits, EUR).
import { expect, test, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

const BASE = '/s/sidr/director/finance/tuition';
const NOUR_BASE = '/s/nour/director/finance/tuition';
const NOUR_DIRECTOR = 'director@nour.example.test';
const KARIM = 'karim.benali@example.test';

test.beforeEach(() => needsDatabase(test.skip));

/** The receipt's PDF: the devserver's fake renderer answers the document's HTML behind a PDF marker (045). */
async function printed(page: Page, path: string, desk: boolean): Promise<string> {
  const headers = { Origin: new URL(page.url()).origin };
  const response = desk ? await page.request.post(path, { headers }) : await page.request.get(path);
  expect(response.status()).toBe(200);
  expect(response.headers()['content-type']).toBe('application/pdf');
  return response.text();
}

const halves = (document: string) => document.match(/<article class="rc">/g)?.length ?? 0;

async function createCharge(
  page: Page,
  base: string,
  studentQuery: string,
  payerText: string,
  month: string,
  amount: string,
  dueOn: string,
): Promise<{ chargeId: string; accountPath: string }> {
  await page.goto(`${base}/charges/new`);
  await page.fill('#q', studentQuery);
  await page.locator('[data-testid="charge-student-results"] a').first().click();
  const payer = page.locator('select[name="payer"]');
  const opt = payerText ? payer.locator('option', { hasText: payerText }).first() : payer.locator('option[value]:not([value=""])').first();
  await payer.selectOption((await opt.getAttribute('value'))!);
  await page.locator('select[name="kind"]').selectOption('tuition');
  await page.fill('input[name="description"]', `رسوم ${month} ${Date.now()}`);
  await page.fill('input[name="month"]', month);
  await page.fill('input[name="amount"]', amount);
  await page.fill('input[name="due_on"]', dueOn);
  await page.locator('[data-testid="charge-form"] button[type="submit"]').click();
  await expect(page).toHaveURL(/\/charges\/[0-9a-f-]{36}/);
  const chargeId = new URL(page.url()).pathname.split('/charges/')[1];
  await page.locator('main a[href*="/payers/"]').first().click();
  await expect(page).toHaveURL(/\/payers\/[0-9a-f-]{36}/);
  return { chargeId, accountPath: new URL(page.url()).pathname };
}

test('single-month payment prints with the school copy and the payer reads theirs', async ({ browser, baseURL }, testInfo) => {
  const desk = await browser.newContext({ baseURL: baseURL! });
  await desk.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await desk.newPage();

  const { chargeId, accountPath } = await createCharge(page, BASE, 'أمين', 'كريم', '2026-11', '8500', '2026-11-05');
  if (testInfo.project.name === 'desktop') {
    // Follow-up Pay action opens the payment form pre-filled for this charge.
    await page.goto(BASE);
    await page.locator(`[data-testid="row"]:has(input[value="${chargeId}"]):visible a[href*="/payments/new?charge=${chargeId}"]`).click();
    await expect(page.locator('input[name="amount"]')).toHaveValue('8500.00');
    await expect(page.locator(`input[name="alloc_${chargeId}"]`)).toHaveValue('8500.00');
  } else {
    // Typing the amount fills the charge it came for (FR-007).
    await page.goto(`${accountPath}/payments/new?charge=${chargeId}`);
    await page.fill('input[name="amount"]', '');
    await expect(page.locator(`input[name="alloc_${chargeId}"]`)).toHaveValue('');
    await page.locator('input[name="amount"]').pressSequentially('8500');
    await expect(page.locator(`input[name="alloc_${chargeId}"]`)).toHaveValue('8500.00');
  }
  await page.fill('input[name="received_on"]', '2026-12-03');
  await page.locator('[data-testid="record-and-receipt"]').click();

  await expect(page).toHaveURL(/\/receipts\/[0-9a-f-]{36}/);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('[data-testid="receipt"]')).toBeVisible();
  await expect(page.locator('[data-testid="receipt-sheet"]')).toContainText('حقوق التمدرس لشهر');
  await expect(page.locator('[data-testid="receipt-charge"]')).toContainText('نوفمبر');
  await expect(page.locator('[data-testid="receipt-words"]')).toContainText('ثمانية آلاف وخمسمائة دينار جزائري');
  await expect(page.locator('[data-testid="receipt-mark"]')).toHaveCount(0);
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(overflow).toBeLessThanOrEqual(0);

  // Desk print: the guardian's sheet with the school's copy under it, one A4 page.
  const action = await page.locator('form:has([data-testid="receipt-print"])').getAttribute('action');
  const document = await printed(page, action!, true);
  expect(halves(document)).toBe(2);
  expect(document).toContain('نسخة للمدرسة');
  expect(document).toContain('ثمانية آلاف وخمسمائة دينار جزائري');

  // Reconciliation (FR-015) and paid follow-up rows link directly to the receipt.
  await page.goto(`${BASE}/reconciliation?from=2026-12-03&to=2026-12-03`);
  await expect(page.locator('a[href*="/receipts/"]:visible').first()).toBeVisible();
  if (testInfo.project.name === 'desktop') {
    await page.goto(`${BASE}?status=paid`);
    await expect(page.locator(`[data-testid="row"]:has(input[value="${chargeId}"]):visible a[href*="/receipts/"]`).first()).toBeVisible();
  }

  // Payer opens a copy from their statement (tested on both desktop and phone projects).
  const family = await browser.newContext({ baseURL: baseURL! });
  await family.addCookies(await sessionCookies(browser, baseURL!, KARIM));
  const statement = await family.newPage();
  await statement.goto('/s/sidr/guardian/statement?view=all');
  await statement.locator('a[href*="/statement/receipts/"]:visible').first().click();
  await expect(statement.locator('[data-testid="receipt"]')).toBeVisible();
  await expect(statement.locator('[data-testid="receipt-mark"]')).toHaveCount(0);
  const familyOverflow = await statement.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(familyOverflow).toBeLessThanOrEqual(0);
  const href = await statement.locator('[data-testid="receipt-print"]').getAttribute('href');
  // One copy of each receipt of the payment (the newest one may be the split payment below).
  const sheets = await statement.locator('[data-testid="receipt-sheet"]').count();
  expect(halves(await printed(statement, href!, false))).toBe(sheets);

  await desk.close();
  await family.close();
});

test('split payment with credit prints one page per student plus one for credit', async ({ browser, baseURL }, testInfo) => {
  // Run once on desktop to keep the suite fast while still exercising multi-sheet print layout.
  test.skip(testInfo.project.name !== 'desktop', 'print sheet check runs on desktop');

  const desk = await browser.newContext({ baseURL: baseURL! });
  await desk.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await desk.newPage();

  // Split payment with unapplied credit (scenario 6: 5000 + 3500 for Amine + 500 credit = 9000 DA).
  const c1 = await createCharge(page, BASE, 'أمين', 'كريم', '2026-09', '5000', '2026-09-05');
  const c2 = await createCharge(page, BASE, 'أمين', 'كريم', '2026-10', '3500', '2026-10-05');
  await page.goto(`${c1.accountPath}/payments/new`);
  await page.fill('input[name="received_on"]', '2026-12-04');
  const filled = page.waitForResponse(/payments\/new\?.*amount=9000/);
  await page.fill('input[name="amount"]', '9000');
  await filled;
  // The spread may reach a charge another suite left open: this payment names its own two.
  for (const line of await page.locator('input[name^="alloc_"]').all()) await line.fill('');
  await page.fill(`input[name="alloc_${c1.chargeId}"]`, '5000');
  await page.fill(`input[name="alloc_${c2.chargeId}"]`, '3500');
  const sent = page.waitForResponse((r) => r.request().method() === 'POST');
  await page.locator('[data-testid="record-and-receipt"]').click();
  // Another suite may have left a charge of كريم open: the 500 DA kept as credit is then confirmed.
  if ((await sent).status() === 422) {
    await page.locator('input[name="keep_credit"]').check();
    await page.locator('[data-testid="record-and-receipt"]').click();
  }
  await expect(page).toHaveURL(/\/receipts\/[0-9a-f-]{36}/);

  // Two separately numbered receipts (student 8 500 + credit 500), no "(1/2)" suffix, printed 2-up on 1 A4 portrait page.
  await expect(page.locator('[data-testid="receipt-sheet"]')).toHaveCount(2);
  await expect(page.locator('[data-testid="receipt-credit"]')).toBeVisible();
  const nums = await page.locator('[data-testid="receipt-number"]').allInnerTexts();
  expect(nums).toHaveLength(2);
  expect(nums[0]).not.toBe(nums[1]);
  expect(nums[0]).not.toContain('/');
  expect(nums[1]).not.toContain('/');
  await expect(page.locator('[data-testid="receipt-words"]').first()).toContainText('ثمانية آلاف وخمسمائة دينار جزائري');

  const action = await page.locator('form:has([data-testid="receipt-print"])').getAttribute('action');
  expect((await printed(page, action!, true)).match(/<section class="receipt"/g)).toHaveLength(2);
  await desk.close();
});

test('second fixture school (Nour) prints in Arabic-Indic digits and EUR', async ({ browser, baseURL }, testInfo) => {
  test.skip(testInfo.project.name !== 'desktop', 'second-school print check runs on desktop');

  const desk = await browser.newContext({ baseURL: baseURL! });
  await desk.addCookies(await sessionCookies(browser, baseURL!, NOUR_DIRECTOR));
  const page = await desk.newPage();

  const { chargeId, accountPath } = await createCharge(page, NOUR_BASE, 'تلميذ', '', '2026-11', '120', '2026-11-05');
  await page.goto(`${accountPath}/payments/new?charge=${chargeId}`);
  await page.fill('input[name="received_on"]', '2026-12-03');
  await page.fill('input[name="amount"]', '120');
  await expect(page.locator(`input[name="alloc_${chargeId}"]`)).toHaveValue(/^120/);
  await page.locator('[data-testid="record-and-receipt"]').click();
  await expect(page).toHaveURL(/\/receipts\/[0-9a-f-]{36}/);

  await expect(page.locator('[data-testid="receipt"]')).toContainText('مدرسة النور');
  const numText = await page.locator('[data-testid="receipt-number"]').innerText();
  const amtText = await page.locator('[data-testid="receipt-amount"]').innerText();
  expect(numText).toMatch(/[٠-٩]/);
  expect(numText).not.toMatch(/[0-9]/);
  expect(amtText).toMatch(/[٠-٩]/);
  await expect(page.locator('[data-testid="receipt-words"]')).toContainText('يورو');

  const action = await page.locator('form:has([data-testid="receipt-print"])').getAttribute('action');
  expect(await printed(page, action!, true)).toContain('مدرسة النور');
  await desk.close();
});
