// FR-027. Publish through the web UI and consume both channels in the in-process devserver.
import { test, expect } from '@playwright/test';
import { needsDatabase } from '../auth/support';

needsDatabase(test.skip);

test('inbox push and fallback email appear in the publishing copy and reset clears them', async ({ page, browser, baseURL }, info) => {
  await page.goto('/');
  await page.getByTestId('persona-teacher').click();
  await page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/teacher\/$/);
  const slug = new URL(page.url()).pathname.split('/')[2];
  await page.goto(`/s/${slug}/teacher/inbox/preferences`);
  await page.locator('form[action$="/preferences/push"] button').click();
  await expect(page.locator('form[action*="/preferences/push/"] button')).toBeVisible();

  const role = await page.request.post('/demo/role', {
    form: { persona: 'director', lang: 'ar' }, headers: { 'sec-fetch-site': 'same-origin' },
  });
  expect(role.ok()).toBeTruthy();
  const inbox = `/s/${slug}/director/inbox`;
  await page.goto(`${inbox}/preferences`);
  await page.locator('button[name="enabled"][value="true"]').click();
  await page.goto(`${inbox}/drafts`);
  await page.locator('form[action$="/drafts"] button').click();
  const text = 'هذا النص التجريبي خاص بصندوق المدرسة';
  await page.locator('#inbox-body').fill(text);
  await expect(page.locator('#inbox-mode option')).toHaveCount(5);
  await page.locator('#inbox-mode').selectOption('all_staff');
  await page.locator('button[value="preview"]').click();
  await expect(page.getByTestId('inbox-preview')).toBeVisible();
  await page.locator('[data-inbox-publish] button').click();
  await expect(page.getByTestId('inbox-notice')).toContainText(text);

  const readMailbox = () => page.request.get('/demo/mailbox').then((r) => r.text());
  await expect.poll(readMailbox, { timeout: 10000 }).toContain('إشعار دفع');
  await expect.poll(readMailbox).toContain('بريد صندوق الرسائل');
  await page.goto('/demo/mailbox');
  const push = page.getByTestId('demo-mailbox-row').filter({ hasText: 'إشعار دفع' });
  await expect(push).toHaveCount(1);
  await push.click();
  const sheet = page.locator('#demo-message-sheet[open]');
  await expect(sheet.getByTestId('demo-message-link')).toHaveAttribute('href', /^\/inbox\/open\/[A-Za-z0-9_-]{43}$/);
  await expect(sheet).not.toContainText(text);

  const other = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  const otherPage = await other.newPage();
  await otherPage.goto('/');
  await otherPage.getByTestId('persona-director').click();
  await otherPage.waitForURL(/\/director\/$/);
  await otherPage.goto('/demo/mailbox');
  await expect(otherPage.getByTestId('demo-mailbox-empty')).toBeVisible();
  await other.close();

  const reset = await page.request.post('/demo/start-over', {
    form: { persona: 'director', lang: 'ar' }, headers: { 'sec-fetch-site': 'same-origin' },
  });
  expect(reset.ok()).toBeTruthy();
  await page.goto('/demo/mailbox');
  await expect(page.getByTestId('demo-mailbox-empty')).toBeVisible();
  expect((await page.request.get('/dev/outbox')).status()).toBe(404);
});
