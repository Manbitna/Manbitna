// The demo mailbox (feature 010 T038; quickstart V10; US4, FR-012, SC-005). The director invites a
// teacher at an address of a person added for the purpose; the invitation is listed in the demo mailbox,
// opens in a sheet with JavaScript and as its own page without it, and nothing is sent: the demo
// devserver has no outbox, and the link in the message leads to an invitation page that says accepting
// is not available in the demo. Every test works in a fresh copy of its own. Desktop and phone. No
// `toHaveScreenshot` on app pages (009 research R8). Fictional data only.
import { test, expect, type Browser } from '@playwright/test';
import { needsDatabase, pickPerson } from '../auth/support';
import { openBar } from './support';

needsDatabase(test.skip);

/** A new visitor who picked the director's role. */
async function director(browser: Browser, baseURL: string | undefined, use: object) {
  const context = await browser.newContext({ ...use, baseURL, storageState: undefined });
  const page = await context.newPage();
  await page.goto('/');
  await page.getByTestId('persona-director').click();
  await page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/director\/$/);
  const slug = new URL(page.url()).pathname.split('/')[2];
  return { context, page, slug };
}

test('V10: an invitation is readable in the demo mailbox, in a sheet and as a page, and nothing is sent', async ({ browser, baseURL, request }, info) => {
  const { context, page, slug } = await director(browser, baseURL, info.project.use);
  const stamp = `${info.project.name}${Date.now()}`;
  const name = `معلمة ${stamp}`;
  const email = `teacher.${stamp}@example.test`;

  // The empty mailbox says where messages appear; the bar leads to it.
  await openBar(page);
  await page.getByTestId('demo-mailbox-bar').click();
  await expect(page).toHaveURL(/\/demo\/mailbox$/);
  await expect(page.getByTestId('demo-mailbox-empty')).toContainText('لا توجد رسائل بعد');
  await expect(page.getByTestId('demo-bar')).toBeVisible();

  // The director adds a person and invites them as a teacher.
  await page.goto(`/s/${slug}/director/admin/people`);
  // 013 FR-016/FR-017: the header action opens the add-person sheet.
  await page.locator('.band-actions a[href="#add-person"]').click();
  const addPerson = page.locator('#add-person');
  await expect(addPerson).toBeVisible();
  await addPerson.locator('#name_ar').fill(name);
  await addPerson.locator('#email').fill(email);
  await addPerson.getByRole('button', { name: 'إضافة شخص' }).click();
  await expect(page.locator('.banner')).toContainText('تمت إضافة الشخص');
  await pickPerson(page, name);
  await page.locator('#role').selectOption('teacher');
  await page.getByRole('button', { name: 'إرسال الدعوة' }).click();
  await expect(page.locator('.banner')).toContainText('أُرسلت الدعوة');

  // The mailbox lists it; the row opens the message in the sheet.
  await page.goto('/demo/mailbox');
  const row = page.getByTestId('demo-mailbox-row');
  await expect(row).toHaveCount(1);
  await expect(row).toContainText(email);
  await row.click();
  const sheet = page.locator('dialog#demo-message-sheet[open]');
  await expect(sheet).toBeVisible();
  await expect(sheet.getByTestId('demo-message-to')).toHaveText(email);
  await expect(sheet.getByTestId('demo-message-subject')).toContainText('دعوة');
  const link = sheet.getByTestId('demo-message-link');
  await expect(link).toHaveAttribute('href', /\/i\/[A-Za-z0-9_-]{43}$/);
  const href = (await link.getAttribute('href'))!;
  await sheet.getByRole('button', { name: 'إغلاق' }).click();
  await expect(sheet).toBeHidden();

  // Without JavaScript the same row is a link to the message's own page.
  const plain = await browser.newContext({ ...info.project.use, baseURL, storageState: await context.storageState(), javaScriptEnabled: false });
  const flat = await plain.newPage();
  await flat.goto('/demo/mailbox');
  await flat.getByTestId('demo-mailbox-row').click();
  await expect(flat).toHaveURL(/\/demo\/mailbox\/[0-9a-f-]{36}$/);
  await expect(flat.getByTestId('demo-message-to')).toHaveText(email);
  await expect(flat.getByTestId('demo-message-body')).toContainText('/i/');
  await expect(flat.getByTestId('demo-bar')).toBeVisible();
  await plain.close();

  // The link in the message opens the invitation, which cannot be accepted in the demo.
  await page.goto(new URL(href, baseURL).pathname);
  await expect(page.locator('main')).toContainText('قبول الدعوات غير متاح في المدرسة التجريبية');
  await expect(page.getByRole('button', { name: /قبول الدعوة/ })).toHaveCount(0);

  // Nothing leaves: the demo devserver has no dev outbox to read an email from.
  expect((await request.get('/dev/outbox')).status()).toBe(404);
  await context.close();
});
