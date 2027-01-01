// Feature 006 (T037; quickstart scenarios 1, 3, 5; SC-002): the desk journey in a real browser, at
// phone and desktop widths (the two projects), right to left. The ledger rules and the other
// scenarios are covered over HTTP in crates/app/tests/tuition_*.rs.
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

const BASE = '/s/sidr/director/finance/tuition';
// The fixtures' Benali family: كريم pays for أمين.

test.beforeEach(() => needsDatabase(test.skip));

test('a charge, the follow-up, a desk payment and the new balance', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL: baseURL! });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();

  await page.goto(`${BASE}/charges/new`);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await page.fill('#q', 'أمين');
  await expect(page.locator('[data-testid="charge-student-results"]')).toContainText('أمين');
  await page.locator('[data-testid="charge-student-results"] a').first().click();
  const stamp = `رسوم ${Date.now()}`;
  const payer = page.locator('select[name="payer"]');
  await expect(payer.locator('option', { hasText: 'كريم' })).toHaveCount(1);
  await payer.selectOption((await payer.locator('option', { hasText: 'كريم' }).getAttribute('value'))!);
  await page.locator('select[name="kind"]').selectOption('tuition');
  await page.fill('input[name="description"]', stamp);
  await page.fill('input[name="month"]', '2026-10');
  await page.fill('input[name="amount"]', '12000');
  await page.fill('input[name="due_on"]', '2026-10-05');
  await page.locator('[data-testid="charge-form"] button[type="submit"]').click();
  await expect(page).toHaveURL(/\/charges\/[0-9a-f-]{36}/);
  const charge = new URL(page.url()).pathname.split('/charges/')[1];

  // Overdue, and listed on the follow-up.
  await page.goto(BASE);
  await expect(page.locator(`[data-testid="row"]:has(input[value="${charge}"]):visible`)).toHaveCount(1);

  // SC-002: from the payer's account to the new balance.
  const started = Date.now();
  // The row opens the charge (on a phone it is the row's only link), and the charge its payer.
  await page.locator(`[data-testid="row"]:has(input[value="${charge}"]):visible a[href*="/charges/"]`).first().click();
  await page.locator('main a[href*="/payers/"]').first().click();
  await expect(page).toHaveURL(/\/payers\/[0-9a-f-]{36}/);
  const account = new URL(page.url()).pathname;
  await page.goto(`${account}/payments/new?charge=${charge}`);
  await page.fill('input[name="received_on"]', '2026-10-03');
  await page.fill('input[name="amount"]', '4000');
  await expect(page.locator(`input[name="alloc_${charge}"]`)).toHaveValue('4000.00');
  // The form is used once: Back leads to the account, not to a second payment (FR-018).
  const form = page.url();
  await page.locator('main form button[type="submit"]').last().click();
  await expect(page).toHaveURL(new RegExp(`${account}(\\?|$)`));
  await expect(page.locator('main')).toContainText('8 000.00');
  await page.goto(form);
  await expect(page).toHaveURL(new RegExp(`${account}(\\?|$)`));
  expect(Date.now() - started).toBeLessThan(120_000);

  // Nothing scrolls sideways.
  for (const url of [BASE, account, `${BASE}/reconciliation?from=2026-10-01&to=2026-10-31`]) {
    await page.goto(url);
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow, url).toBeLessThanOrEqual(0);
  }
  await expect(page.locator('[data-testid^="recon-"]').first()).toBeVisible();
  await context.close();
});

test('finance pickers refresh and clear as the query changes', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL: baseURL! });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();

  await page.goto(`${BASE}/charges/new`);
  await page.fill('#q', 'أمين');
  await expect(page.locator('#charge-search-results')).toContainText('أمين');
  await page.fill('#q', 'لايوجدمطابق');
  await expect(page.locator('#charge-search-results')).not.toContainText('أمين');
  await page.fill('#q', '');
  await expect(page.locator('[data-testid="charge-student-results"]')).toHaveCount(0);

  // Everyone: whether كريم owes anything depends on the test above.
  await page.goto(`${BASE}/payers?view=all`);
  await page.fill('#dv-q-payers', 'كريم');
  await expect(page.locator('#dv-payers')).toContainText('كريم');
  await page.fill('#dv-q-payers', 'لايوجدمطابق');
  await expect(page.locator('#dv-payers')).not.toContainText('كريم');
  await context.close();
});
