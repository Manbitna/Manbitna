// The invitation form's person picker and the people list's audience filter (feature 001 follow-up
// to T044/T047; FR-006).
//
// A school of feature 002 has hundreds of students and guardians among its people, so the invite
// form (057) suggests at most eight names and the people list holds 25 to a page, staff first. Runs
// against the devserver with a fresh seeded database. The director signs in through the shared cache
// (auth/support.ts). Fictional data.
import { test, expect } from '@playwright/test';
import { DIRECTOR, needsDatabase, openInvite, sessionCookies } from '../auth/support';

needsDatabase(test.skip);
test.setTimeout(120_000);

test('the picker searches by name, the list shows 25 staff to a page, and it works without JavaScript', async ({
  browser,
  baseURL,
}, info) => {
  // It adds 32 people to the shared database: once is enough.
  test.skip(info.project.name !== 'desktop', 'the desktop run adds the people');
  const director = await sessionCookies(browser, baseURL!, DIRECTOR);
  const stamp = String(Date.now());
  const name = (n: number) => `مرشحة اختبار ${stamp}-${String(n).padStart(2, '0')}`;

  const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  await context.addCookies(director);
  const add = (fields: Record<string, string>) =>
    context.request.post('/s/sidr/director/admin/people', {
      headers: { 'sec-fetch-site': 'same-origin' },
      form: fields,
      maxRedirects: 0,
    });
  for (let n = 1; n <= 31; n++) {
    expect((await add({ name_ar: name(n), email: `picker.${stamp}.${n}@example.test` })).status()).toBe(303);
  }
  const noEmail = `مرشحة بلا بريد ${stamp}`;
  expect((await add({ name_ar: noEmail })).status()).toBe(303);

  const page = await context.newPage();

  // Default: staff, 25 to a page, a link to the next page.
  await page.goto('/s/sidr/director/admin/people');
  await expect(page.locator('tr[data-testid=row]')).toHaveCount(25);
  await expect(page.locator('.dv [name=show] option:checked').first()).toHaveText('الموظفون');
  await expect(page.locator('.dv a[href*="cursor="]').first()).toBeVisible();

  // 057 FR-014: one type-ahead field, at most eight names.
  const sheet = await openInvite(page);
  const choices = sheet.locator('.invite-choice');
  await sheet.locator('#invite-q').fill(`مرشحة اختبار ${stamp}`);
  await expect(choices).toHaveCount(8);
  // Found with or without diacritics (crates/arabic).
  await sheet.locator('#invite-q').fill(`مُرشَّحة اختبار ${stamp}-17`);
  await expect(choices).toHaveCount(1);
  await expect(choices).toContainText(name(17));
  // A person without an email is marked: no account can be made until one is added.
  await sheet.locator('#invite-q').fill(noEmail);
  await expect(choices).toContainText('بلا بريد');

  // The family is not among the staff: the Benali and Bouzid children never drown the list.
  await page.goto('/s/sidr/director/admin/people?q=' + encodeURIComponent('سلمى بوزيد'));
  await expect(page.locator('tr[data-testid=row]')).toHaveCount(0);
  await page.goto('/s/sidr/director/admin/people?show=students&q=' + encodeURIComponent('سلمى بوزيد'));
  await expect(page.locator('tr[data-testid=row]', { hasText: 'سلمى بوزيد' })).toHaveCount(1);
  await page.goto('/s/sidr/director/admin/people?show=guardians&q=' + encodeURIComponent('بن علي'));
  await expect(page.locator('tr[data-testid=row]', { hasText: 'فاطمة بن علي' })).toHaveCount(1);

  await context.close();

  // Without JavaScript: the row's invite link is a page of its own with the person chosen (057 R6).
  const plain = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined, javaScriptEnabled: false });
  await plain.addCookies(director);
  const p = await plain.newPage();
  await p.goto('/s/sidr/director/admin/people?q=' + encodeURIComponent(name(5)));
  const invite = p.locator('tr[data-testid=row] a[href*="/invite?person="]').first();
  await p.goto((await invite.getAttribute('href'))!);
  await p.locator('#role').selectOption('teacher');
  await p.getByRole('button', { name: 'إرسال الدعوة' }).click();
  await expect(p.locator('.banner')).toContainText('أُرسلت الدعوة');
  await plain.close();
});
