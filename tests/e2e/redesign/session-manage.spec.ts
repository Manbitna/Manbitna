// The office manages one dated session from its page: one confirmed step, refused when the page is stale
// (feature 027 T021; FR-009). A one-off session keeps the cancellation out of the shared fixtures.
import { expect, test } from '@playwright/test';
import { needsDatabase } from '../auth/support';
import { withOneOffRegister } from '../attendance-support';

test.describe('027 US2: session management', () => {
  test.setTimeout(120_000);
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('cancelling needs a reason, shows on the session page, and a stale page is refused', async ({ browser, baseURL }, info) => {
    const url = baseURL ?? 'http://localhost:8787';
    const start = info.project.name === 'phone' ? '00:50' : '00:35';
    await withOneOffRegister(browser, await (await browser.newContext({ baseURL: url })).newPage(), url, start, async ({ href, officeCookies }) => {
      const id = href.match(/sessions\/([0-9a-f-]+)\/register/)![1];
      const director = '/s/nour/director';
      const open = async (path: string) => {
        const ctx = await browser.newContext({ baseURL: url });
        await ctx.addCookies(officeCookies!);
        const page = await ctx.newPage();
        await page.goto(`${director}/${path}`);
        return page;
      };
      const stale = await open(`sessions/${id}/cancel`);
      // 038 FR-047: the change page links to the one confirmation in place of a cancel option of its own.
      const page = await open(`office/sessions/${id}/change`);
      await expect(page.locator('input[name=kind][value=cancel]')).toHaveCount(0);
      await page.getByTestId('session-cancel-link').click();

      // The reason is required: the confirmation answers on the field and keeps the session as it was.
      await page.getByTestId('btn-confirm-cancel').click();
      await expect(page.getByTestId('session-cancel-reasons').locator('.fmsg[data-kind=error]')).toBeVisible();

      await page.locator('input[name=reason][value=other]').check();
      await page.locator('input[name=reason_text]').fill('تعطّل التدفئة في القاعة');
      // Calling the guardians is its own journey, on the guardians' answers page.
      for (const box of await page.locator('input[name=ask_guardians]').all()) await box.uncheck();
      await page.getByTestId('btn-confirm-cancel').click();
      await expect(page).toHaveURL(new RegExp(`sessions/${id}/register`));
      await expect(page.getByTestId('session-cancelled')).toBeVisible();
      await expect(page.locator('.banner').first()).toContainText('أُلغيت الحصة');

      // The page opened before the cancellation is refused and names the situation.
      await stale.locator('input[name=reason][value=other]').check();
      await stale.locator('input[name=reason_text]').fill('محاولة ثانية');
      await stale.getByTestId('btn-confirm-cancel').click();
      await expect(stale.locator('.banner').first()).toContainText('ملغاة');
      await expect(stale.getByTestId('session-cancel-form')).toHaveCount(0);
    });
  });
});
