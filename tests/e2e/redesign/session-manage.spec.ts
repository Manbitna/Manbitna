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
    const start = info.project.name === 'phone' ? '00:05' : '00:35';
    await withOneOffRegister(browser, await (await browser.newContext({ baseURL: url })).newPage(), url, start, async ({ href, officeCookies }) => {
      const id = href.match(/sessions\/([0-9a-f-]+)\/register/)![1];
      const dialog = `/s/nour/director/office/sessions/${id}/change`;
      const open = async () => {
        const ctx = await browser.newContext({ baseURL: url });
        await ctx.addCookies(officeCookies!);
        const page = await ctx.newPage();
        await page.goto(dialog);
        return page;
      };
      const stale = await open();
      const page = await open();

      // The reason is required: the dialog answers on the field and keeps the session as it was.
      await page.locator('input[name=kind][value=cancel]').check();
      await page.getByTestId('apply-note').waitFor();
      await page.getByRole('button', { name: 'تأكيد التغيير' }).click();
      await expect(page.locator('[data-testid=change-form]')).toContainText('مطلوب');

      await page.locator('input[name=kind][value=cancel]').check();
      await page.locator('textarea[name=reason]').fill('تعطّل التدفئة في القاعة');
      await page.getByRole('button', { name: 'تأكيد التغيير' }).click();
      await expect(page).toHaveURL(new RegExp(`sessions/${id}/register`));
      await expect(page.getByTestId('session-cancelled')).toBeVisible();
      await expect(page.locator('.banner').first()).toContainText('تم تطبيق التغيير');

      // The page opened before the cancellation is refused and names the situation.
      await stale.locator('input[name=kind][value=cancel]').check();
      await stale.locator('textarea[name=reason]').fill('محاولة ثانية');
      await stale.getByRole('button', { name: 'تأكيد التغيير' }).click();
      await expect(stale.locator('.banner').first()).toContainText('تغيّرت الحصة');
    });
  });
});
