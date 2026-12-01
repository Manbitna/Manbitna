// FR-003, FR-007, FR-009, FR-018 and FR-019. Fictional data only.
import { test, expect, type Locator, type Page } from '@playwright/test';
import { DIRECTOR, mailTo, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

async function newDraft(page: Page) {
  await page.goto('/s/sidr/director/inbox/drafts');
  await page.locator('form[action$="/drafts"] button').click();
  await expect(page).toHaveURL(/\/inbox\/drafts\/[0-9a-f-]{36}$/);
  return new URL(page.url()).pathname;
}

async function checkInView(checkbox: Locator) {
  await checkbox.evaluate((element) => element.scrollIntoView({ block: 'center' }));
  await checkbox.check();
}

test('reopens an encrypted pending draft in the same session and keeps Arabic RTL', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();
  const path = await newDraft(page);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  const contents = 'الموعد التجريبي 14:30 في الغرفة B2';
  await context.setOffline(true);
  await page.locator('#inbox-body').fill(contents);
  await expect.poll(() => page.evaluate(() => {
    const key = Object.keys(localStorage).find((key) => key.startsWith('manbitna.inbox-draft.'));
    return key ? JSON.parse(localStorage.getItem(key)!).cipher : undefined;
  })).toMatch(/^[a-zA-Z0-9+/]+=*$/);
  expect(await page.evaluate(() => JSON.stringify(localStorage))).not.toContain(contents);
  await page.close();

  await context.setOffline(false);
  const reopened = await context.newPage();
  await reopened.goto(path);
  await expect(reopened.locator('#inbox-body')).toHaveValue(contents);
  await expect(reopened.locator('[data-inbox-draft-status]')).toHaveText('حُفظت المسودة');
  await reopened.reload();
  await expect(reopened.locator('#inbox-body')).toHaveValue(contents);
  await context.close();
});

test('sign-in resumes a scoped email link and opening stays separate from acknowledgement', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined, javaScriptEnabled: false });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();
  await page.goto('/s/sidr/director/inbox/preferences');
  const enable = page.locator('button[name="enabled"][value="true"]');
  if (await enable.count()) await enable.click();
  const previous = await context.request.get('/dev/outbox').then((r) => r.json());
  const oldAlerts = new Set(previous.map((email: { text: string }) => email.text));
  await newDraft(page);
  const text = `إعلان تجريبي ${info.project.name}`;
  await page.locator('#inbox-body').fill(text);
  await page.locator('#inbox-mode').selectOption('selected_staff');
  await page.locator('label').filter({ hasText: /مدير/ }).filter({ has: page.locator('input[name="staff"]') }).first().locator('input').check();
  await checkInView(page.locator('input[name="request_acknowledgement"]'));
  await page.locator('button[value="preview"]').click();
  await expect(page.getByTestId('inbox-preview')).toBeVisible();
  await page.locator('[data-inbox-publish] button').click();
  await expect(page.getByTestId('inbox-notice')).toContainText(text);
  const notice = new URL(page.url()).pathname;
  const alert = /(\/inbox\/open\/[A-Za-z0-9_-]{43})/;
  let locator: string | undefined;
  await expect.poll(async () => {
    const outbox = await context.request.get('/dev/outbox').then((r) => r.json());
    const next = outbox.find((email: { to: string; text: string }) =>
      email.to === DIRECTOR && !oldAlerts.has(email.text) && alert.test(email.text));
    locator = next && alert.exec(next.text)?.[1];
    return locator;
  }).toMatch(alert);
  const fresh = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined, javaScriptEnabled: false });
  const reader = await fresh.newPage();
  await reader.goto(locator!);
  await expect(reader).toHaveURL(/\/sign-in$/);
  await reader.locator('#email').fill(DIRECTOR);
  await reader.locator('form button[type="submit"]').click();
  await expect(reader).toHaveURL(/\/sign-in\/code\?email=/);
  const [, code] = await mailTo(fresh.request, DIRECTOR, /\b(\d{6})\b/);
  await reader.locator('#code').fill(code);
  await reader.locator('form button[type="submit"]').click();
  await expect(reader).toHaveURL(new URL(notice, baseURL!).href);
  await expect(reader.locator('form[action$="/acknowledgements"]')).toHaveCount(0);
  await page.goto(`${notice}/recipients`);
  await page.locator('form[action$="/reminders"] button').click();
  await reader.reload();
  await expect(reader.getByTestId('inbox-notice')).toContainText('أُرسل تذكير');
  await reader.locator('form[action$="/opened"] button').click();
  await reader.locator('form[action$="/acknowledgements"] button').click();
  await expect(reader.getByTestId('inbox-notice').getByRole('status')).toContainText('تم تأكيد الاطّلاع');
  await reader.goto(`${notice}/history`);
  const corrected = `${text}، تغيّر الموعد`;
  await reader.locator('#correction-body').fill(corrected);
  await reader.locator('#correction-reason').fill('تحديث تجريبي');
  await checkInView(reader.locator('input[name="significant"]'));
  await checkInView(reader.locator('input[name="fresh_acknowledgement"]'));
  await reader.locator('form[action$="/corrections"] button').click();
  await expect(reader.locator('.inbox-message-body').filter({ hasText: text }).last()).toHaveText(text);
  await expect(reader.locator('.inbox-message-body').filter({ hasText: corrected })).toHaveText(corrected);
  await reader.goto(notice);
  await expect(reader.locator('form[action$="/opened"] button')).toBeVisible();
  await reader.goto(`${notice}/history`);
  await reader.locator('#archive-reason').fill('انتهى الإعلان التجريبي');
  const archive = reader.locator('form[action$="/archive"] button');
  await archive.evaluate((element) => element.scrollIntoView({ block: 'center' }));
  await archive.click();
  await expect(reader.locator('.inbox-message-body').filter({ hasText: corrected })).toHaveText(corrected);
  await reader.goto(notice);
  await expect(reader.locator('form[action$="/opened"]')).toHaveCount(0);
  await fresh.close();
  await context.close();
});
