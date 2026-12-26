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
  // 050: email is chosen per category; a plain announcement is «school_notices».
  await page.locator('form:has(input[value="school_notices"]):has(input[value="email"]) button').click();
  await page.goto(`${inbox}/drafts`);
  await page.locator('form[method="post"][action$="/drafts"] > button').click();
  const text = 'هذا النص التجريبي خاص بصندوق المدرسة';
  await page.locator('#inbox-body').fill(text);
  const audience = page.locator('#inbox-audience');
  // Groups, pupils (005 US8), all staff, teachers only, all guardians; selected staff sits under all staff.
  await expect(audience.locator('option')).toHaveCount(5);
  await expect(page.locator('[data-inbox-groups]')).toBeHidden();
  await expect(page.locator('[data-inbox-staff]')).toBeHidden();
  await audience.selectOption('groups');
  await expect(page.locator('[data-inbox-groups]')).toBeVisible();
  const groupSearch = page.locator('#inbox-group-search');
  await groupSearch.fill('لا توجد مجموعة بهذا الاسم');
  await expect(page.locator('#inbox-group-no-results')).toBeVisible();
  await groupSearch.clear();
  await expect(page.locator('#inbox-group-options input').first()).toBeVisible();
  await groupSearch.press('Enter');
  await expect(page.locator('[data-inbox-groups] [data-picker-selected] input')).toBeChecked();
  await expect(page.locator('[data-inbox-staff-scope]')).toBeHidden();
  await audience.selectOption('all_staff');
  await expect(page.locator('[data-inbox-groups]')).toBeHidden();
  await page.locator('#inbox-staff-scope').selectOption('selected_staff');
  await expect(page.locator('[data-inbox-staff]')).toBeVisible();
  const staffSearch = page.locator('#inbox-staff-search');
  await staffSearch.fill('لا يوجد موظف بهذا الاسم');
  await expect(page.locator('#inbox-staff-no-results')).toBeVisible();
  await staffSearch.clear();
  await staffSearch.press('Enter');
  await expect(page.locator('[data-inbox-staff] [data-picker-selected] input')).toBeChecked();
  await expect(page.locator('[data-inbox-draft-status]')).toHaveText('حُفظت المسودة');
  await page.reload();
  await expect(page.locator('#inbox-audience')).toHaveValue('all_staff');
  await expect(page.locator('#inbox-staff-scope')).toHaveValue('selected_staff');
  await expect(page.locator('[data-inbox-staff] [data-picker-selected] input')).toBeChecked();
  await page.locator('#inbox-staff-scope').selectOption('all_staff');
  await expect(page.locator('[data-inbox-staff]')).toBeHidden();
  await page.locator('button[value="preview"]').click();
  await expect(page.getByTestId('inbox-preview')).toBeVisible();
  // Preview must include the last audience change and stay publishable while autosave settles (005 FR-007a).
  await expect(page.locator('[data-inbox-publish] button')).toBeEnabled();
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
