// FR-003, FR-007, FR-009, FR-018 and FR-019. Fictional data only.
import { randomUUID } from 'node:crypto';
import { test, expect, type Locator, type Page } from '@playwright/test';
import { DIRECTOR, inviteAndAccept, mailTo, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

// 005 FR-038: the composer opens on nothing; the first text makes the draft and the address becomes its own.
async function newDraft(page: Page) {
  await page.goto('/s/sidr/director/inbox/compose');
  await page.locator('#inbox-body').fill('مسودة');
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
  await expect.poll(() => page.evaluate(() => navigator.onLine)).toBe(false);
  await page.locator('#inbox-body').fill(contents);
  await expect.poll(() => page.evaluate(() => {
    const key = Object.keys(localStorage).find((key) => key.startsWith('manbitna.inbox-draft.'));
    return key ? JSON.parse(localStorage.getItem(key)!).cipher : undefined;
  })).toMatch(/^[a-zA-Z0-9+/]+=*$/);
  expect(await page.evaluate(() => JSON.stringify(localStorage))).not.toContain(contents);
  const pendingEdit = await page.evaluate(() => Object.entries(localStorage)
    .find(([key]) => key.startsWith('manbitna.inbox-draft.'))!);
  await page.close();

  await context.setOffline(false);
  const reopened = await context.newPage();
  await reopened.goto(path);
  await expect(reopened.locator('#inbox-body')).toHaveValue(contents);
  await expect(reopened.locator('[data-inbox-draft-status]')).toHaveText('حُفظت المسودة');
  expect(await context.request.get(path).then((response) => response.text())).toContain(contents);

  // The pending copy may survive when the server saves but the response is lost.
  await reopened.evaluate(([key, value]) => localStorage.setItem(key, value), pendingEdit);
  await reopened.reload();
  await expect(reopened.locator('#inbox-body')).toHaveValue(contents);
  await expect(reopened.locator('[data-inbox-draft-status]')).toHaveText('حُفظت المسودة');
  expect(await reopened.evaluate(([key]) => localStorage.getItem(key), pendingEdit)).toBeNull();
  await context.close();
});

test('sign-in resumes a scoped email link and opening stays separate from acknowledgement', async ({ browser, baseURL }, info) => {
  const use = { ...info.project.use, storageState: undefined, javaScriptEnabled: false };
  const director = await sessionCookies(browser, baseURL!, DIRECTOR);
  const recipient = await inviteAndAccept(browser, baseURL!, director, randomUUID(), ['teacher'], use);
  await recipient.page.goto('/s/sidr/teacher/inbox/preferences');
  // 050: email is chosen per category; a plain announcement is «school_notices».
  await recipient.page.locator('form:has(input[value="school_notices"]):has(input[value="email"]) button').click();
  await recipient.context.close();

  const context = await browser.newContext({ ...use, baseURL });
  await context.addCookies(director);
  const page = await context.newPage();
  await page.goto('/s/sidr/director/inbox/compose');
  const text = `إعلان تجريبي ${info.project.name}`;
  await page.locator('#inbox-body').fill(text);
  await page.locator('#inbox-mode').selectOption('selected_staff');
  await page.getByRole('checkbox', { name: recipient.name }).check();
  await checkInView(page.locator('input[name="request_acknowledgement"]'));
  await page.locator('button[value="preview"]').click();
  await expect(page.getByTestId('inbox-preview')).toBeVisible();
  await page.locator('[data-inbox-publish] button').click();
  await expect(page.getByTestId('inbox-notice')).toContainText(text);
  const notice = new URL(page.url()).pathname;
  const recipientNotice = notice.replace('/director/', '/teacher/');
  const [, locator] = await mailTo(context.request, recipient.email, /(\/inbox\/open\/[A-Za-z0-9_-]{43})/);
  const fresh = await browser.newContext({ ...use, baseURL });
  const reader = await fresh.newPage();
  await reader.goto(locator);
  await expect(reader).toHaveURL(/\/sign-in$/);
  await reader.locator('#email').fill(recipient.email);
  await reader.locator('form button[type="submit"]').click();
  await expect(reader).toHaveURL(/\/sign-in\/code\?email=/);
  const [, code] = await mailTo(fresh.request, recipient.email, /\b(\d{6})\b/);
  await reader.locator('#code').fill(code);
  await reader.locator('form[action="/sign-in/code"] button[type="submit"]').click();
  await expect(reader).toHaveURL(new URL(recipientNotice, baseURL!).href);
  const acknowledge = reader.locator('form[action$="/acknowledgements"] button');
  await expect(acknowledge).toBeVisible();
  await expect(reader.locator('form[action$="/opened"]')).toHaveCount(0);
  await page.goto(`${notice}/recipients?view=all`);
  const recipientRow = page.getByRole('row').filter({ hasText: recipient.name });
  await expect(recipientRow).toContainText('تم فتحه');
  await page.locator('form[action$="/reminders"] button').click();
  await reader.reload();
  await expect(reader.getByTestId('inbox-notice')).toContainText('أُرسل تذكير');
  await acknowledge.click();
  await expect(reader.getByTestId('inbox-notice').getByRole('status')).toContainText('تم تأكيد الاطّلاع');
  await page.goto(`${notice}/recipients?view=all`);
  await expect(recipientRow).toContainText('تم تأكيد الاطّلاع');
  // 005 FR-044: correcting and archiving are on the notice.
  await page.goto(notice);
  await page.locator('[commandfor="notice-correct-sheet"]').click();
  const corrected = `${text}، تغيّر الموعد`;
  await page.locator('#correction-body').fill(corrected);
  await page.locator('#correction-reason').fill('تحديث تجريبي');
  await checkInView(page.locator('input[name="significant"]'));
  await checkInView(page.locator('input[name="fresh_acknowledgement"]'));
  await page.locator('form[action$="/corrections"] button').click();
  await page.goto(`${notice}/history`);
  await expect(page.locator('.inbox-message-body').filter({ hasText: text }).last()).toHaveText(text);
  await expect(page.locator('.inbox-message-body').filter({ hasText: corrected })).toHaveText(corrected);
  await reader.goto(recipientNotice);
  await expect(acknowledge).toBeVisible();
  await expect(reader.locator('form[action$="/opened"]')).toHaveCount(0);
  await page.goto(notice);
  await page.locator('[commandfor="notice-archive-sheet"]').click();
  await page.locator('#archive-reason').fill('انتهى الإعلان التجريبي');
  const archive = page.locator('form[action$="/archive"] button');
  await archive.evaluate((element) => element.scrollIntoView({ block: 'center' }));
  await archive.click();
  await expect(page.locator('.inbox-message-body').filter({ hasText: corrected })).toHaveText(corrected);
  await reader.goto(recipientNotice);
  await expect(reader.locator('form[action$="/opened"]')).toHaveCount(0);
  await expect(acknowledge).toHaveCount(0);
  await fresh.close();
  await context.close();
});
