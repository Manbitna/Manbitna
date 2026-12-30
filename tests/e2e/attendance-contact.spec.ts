// Absent pupils list, call sheet page, phone numbers inside <bdi> and contact.js (feature 004 US6 T135; V26;
// 015 FR-027, FR-028): the list links to the call sheet as a normal page; the call script belongs to that page
// alone; and a dial and its chosen outcome are one attempt, recorded under the one call id the page gave both.
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from './auth/support';
import { portOf, withLock } from './locks';

// أمين بن علي at Sidr (tools/seed, fictional): his guardians فاطمة and كريم have numbers on file.
const AMINE = '01930000-0000-7000-8000-000000090041';
const CALL_SHEET = `/s/sidr/director/students/${AMINE}/contact`;

test.describe('004 US6: absent pupils and call sheet', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('the absent list carries no call script and every call link is a plain page link', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const page = await ctx.newPage();
    await page.goto('/s/sidr/director/attendance/absent');
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    // The island belongs to the page that dials; nothing is loaded into the list.
    await expect(page.locator('script[src="/js/contact.js"]')).toHaveCount(0);
    await expect(page.getByTestId('call-sheet-host')).toHaveCount(0);
    for (const link of await page.locator('tbody .dv-r a[href*="/contact?date="]').all()) {
      await expect(link).toHaveAttribute('href', /\/students\/[0-9a-f-]{36}\/contact\?date=\d{4}-\d{2}-\d{2}&mark=[0-9a-f-]{36}$/);
      await expect(link).not.toHaveAttribute('hx-get', /.*/);
    }
    // When the day has absent pupils, the first link is a navigation: the sheet is a page with the script.
    const first = page.locator('tbody .dv-r a[href*="/contact?date="]:visible').first();
    if (await first.count()) {
      await first.click();
      await expect(page).toHaveURL(/\/students\/[0-9a-f-]{36}\/contact\?date=/);
      await expect(page.locator('script[src="/js/contact.js"]')).toHaveCount(1);
      await page.goBack();
      await expect(page.locator('tbody .dv-r').first()).toBeVisible();
    }
    await ctx.close();
  });

  test('a dial and its chosen outcome are one attempt under one call id', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const page = await ctx.newPage();
    // The desktop and phone projects share one database and this test writes to it.
    await withLock(portOf(url), 'attendance-contact', async () => {
      await page.goto(CALL_SHEET);
      await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
      await expect(page.locator('script[src="/js/contact.js"]')).toHaveCount(1);

      // The row reads like the student record's call sheet: who, the number left-to-right, verification.
      const row = page.getByTestId('call-sheet-guardian').first();
      await expect(row.getByTestId('call-who')).toContainText('—');
      await expect(row.getByTestId('call-number')).toHaveAttribute('dir', 'ltr');
      await expect(row.getByTestId('call-number')).not.toContainText('+');

      // The dial link and the outcome form carry the same call id, and no outcome is preselected.
      const dial = row.getByTestId('btn-dial');
      const callId = (await dial.getAttribute('data-client'))!;
      expect(callId).toMatch(/^[0-9a-f-]{36}$/);
      await expect(row.locator('input[name="client_id"]')).toHaveValue(callId);
      await expect(row.locator('select[name="outcome"]')).toHaveValue('');
      const before = await page.getByTestId('contact-attempt-row').count();

      // Tapping Call sends one beacon under that id (the tel: link itself is not followed here) and opens the form.
      await dial.evaluate((link) => link.addEventListener('click', (event) => event.preventDefault()));
      const beacon = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/contact-attempts'));
      await dial.click();
      expect((await beacon).postData()).toContain(`client_id=${callId}`);
      await expect(row.getByTestId('call-outcome')).toHaveAttribute('open', '');

      // Choosing the outcome records it on that attempt: one more row in the history, not two.
      await row.locator('select[name="outcome"]').selectOption('no_answer');
      await row.getByTestId('call-outcome-form').getByRole('button', { name: 'حفظ النتيجة' }).click();
      await expect(page).toHaveURL(/contact\?notice=contact-saved-toast&date=/);
      await expect(page.getByTestId('contact-attempt-row')).toHaveCount(before + 1);
      await expect(page.getByTestId('contact-attempt-row').first()).toContainText('لا رد');
      // Dialling again later is a new call with a new id.
      const next = (await page.getByTestId('call-sheet-guardian').first().getByTestId('btn-dial').getAttribute('data-client'))!;
      expect(next).not.toBe(callId);
    });
    await ctx.close();
  });
});
