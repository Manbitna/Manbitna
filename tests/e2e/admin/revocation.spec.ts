// Ending a role, the last-manager guard, ending sessions and the audit trail (feature 001 T070; US5,
// FR-010, FR-018, FR-019, FR-020; quickstart V10, V11, V13; component #35 dialog).
//
// Each test invites its own people, so the desktop and phone projects never end each other's roles.
// Runs against the devserver with a fresh seeded database; the invitation links are read from the dev
// mailer. Fictional data only.
import { test, expect } from '@playwright/test';
import { DIRECTOR, inviteAndAccept, needsDatabase, peopleFor, personRow, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

test('V10: the end-role dialog needs a reason, the role is refused on the next request and the other role keeps working', async ({
  browser,
  baseURL,
  page,
}, info) => {
  const stamp = `${info.project.name}${Date.now()}`;
  const director = await sessionCookies(browser, baseURL!, DIRECTOR);
  // A person with two roles at Sidr: a teacher and a finance officer.
  const person = await inviteAndAccept(browser, baseURL!, director, stamp, ['teacher', 'finance_officer'], info.project.use);
  expect(person.page.url()).toMatch(/\/s\/sidr\/finance_officer\/$/);
  await person.page.goto('/s/sidr/teacher/');
  await expect(person.page.locator('[data-section="next_session"]')).toBeVisible();

  await page.context().addCookies(director);
  await page.goto(peopleFor(person.name));
  const row = (await personRow(page, person.name)).locator('.person-membership', { hasText: 'المعلّم' });
  await row.getByRole('button', { name: 'إنهاء الدور' }).click();
  const dialog = page.locator('dialog[id^="end-"]:visible');
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('سيفقد الشخص الوصول المرتبط بهذا الدور');
  // The reason is required: the confirm button waits for it (009 #35), whatever the browser does.
  const confirm = dialog.locator('[data-confirm]');
  await expect(confirm).toBeDisabled();
  await dialog.locator('textarea[name="reason"]').fill('ab');
  await expect(confirm).toBeDisabled();
  await dialog.locator('textarea[name="reason"]').fill('انتهاء العقد في نهاية الفصل');
  await expect(confirm).toBeEnabled();
  await confirm.click();
  await expect(page.locator('.banner')).toContainText('انتهى الدور.');
  await page.goto(peopleFor(person.name)); // the redirect lands on the first page of the list
  await expect((await personRow(page, person.name)).locator('.person-membership', { hasText: 'المعلّم' })).toContainText('منتهٍ');

  // The next request of the teacher is refused with the Arabic page and nothing of the home...
  const refused = await person.page.goto('/s/sidr/teacher/');
  expect(refused?.status()).toBe(403);
  await expect(person.page.getByRole('heading', { name: 'تعذّر فتح هذه الصفحة' })).toBeVisible();
  await expect(person.page.locator('body')).not.toContainText('الحصة القادمة');
  // ...while the other role of the same person works, and the way back leads to it.
  expect((await person.page.goto('/s/sidr/finance_officer/'))?.status()).toBe(200);
  await person.page.goto('/s/sidr/teacher/');
  await person.page.getByRole('link', { name: 'العودة إلى الرئيسية' }).click();
  await expect(person.page).toHaveURL(/\/s\/sidr\/finance_officer\/$/);

  // V13: the trail lists who, when, to whom and why.
  await page.goto('/s/sidr/director/admin/audit?action=membership.ended');
  const entry = page.locator('[data-testid="audit-rows"]');
  await expect(entry).toContainText('إنهاء دور');
  await expect(entry).toContainText('ليلى بن علي');
  await expect(entry).toContainText(person.name);
  await expect(entry).toContainText('انتهاء العقد في نهاية الفصل');
  await person.context.close();
});

test('V11: the last manager cannot be removed, and the page explains why in Arabic', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  await page.goto(peopleFor('ليلى بن علي'));
  const row = (await personRow(page, 'ليلى بن علي')).locator('.person-membership', { hasText: 'مدير المدرسة' });
  await row.getByRole('button', { name: 'إنهاء الدور' }).click();
  const dialog = page.locator('dialog[id^="end-"]:visible');
  await dialog.locator('textarea[name="reason"]').fill('محاولة إنهاء دور المديرة');
  await dialog.locator('[data-confirm]').click();
  await expect(page.locator('.banner[data-kind="error"]')).toContainText(
    'لا يمكن إنهاء هذا الدور لأن المدرسة تحتاج دائمًا إلى من يدير الأدوار',
  );
  // Nothing changed: the director still has the school.
  expect((await page.goto('/s/sidr/director/'))?.status()).toBe(200);
  await page.goto('/s/sidr/director/admin/audit?action=membership.ended');
  await expect(page.locator('[data-testid="audit-rows"]')).not.toContainText('محاولة إنهاء دور المديرة');
});

test('ending all sessions of a person signs them out on the next request', async ({ browser, baseURL, page }, info) => {
  const stamp = `${info.project.name}${Date.now()}`;
  const director = await sessionCookies(browser, baseURL!, DIRECTOR);
  const person = await inviteAndAccept(browser, baseURL!, director, stamp, ['teacher'], info.project.use);
  expect((await person.page.goto('/s/sidr/teacher/'))?.status()).toBe(200);

  await page.context().addCookies(director);
  await page.goto(peopleFor(person.name));
  const row = (await personRow(page, person.name)).locator('.person-membership', { hasText: 'المعلّم' });
  await row.getByRole('button', { name: 'إنهاء جلسات الشخص' }).click();
  const dialog = page.locator('dialog[id^="sessions-"]:visible');
  await expect(dialog.locator('[data-confirm]')).toBeDisabled();
  await dialog.locator('textarea[name="reason"]').fill('فقدان الهاتف');
  await dialog.locator('[data-confirm]').click();
  await expect(page.locator('.banner')).toContainText('أُنهيت جلسات الشخص');

  await person.page.goto('/s/sidr/teacher/');
  await expect(person.page).toHaveURL(/\/sign-in$/);
  // The role itself is untouched: signing in again would work. Only the sessions ended.
  await page.goto('/s/sidr/director/admin/audit?action=sessions.revoked');
  await expect(page.locator('[data-testid="audit-rows"]')).toContainText('فقدان الهاتف');
  await person.context.close();
});
