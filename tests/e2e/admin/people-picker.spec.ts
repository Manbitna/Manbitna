// The invitation form's person picker and the people list's audience filter (feature 001 follow-up
// to T044/T047; FR-006).
//
// A school of feature 002 has hundreds of students and guardians among its people, so the picker
// is a search (a plain GET form that works without JavaScript) instead of a list of the page; the
// people list holds 25 to a page and shows staff first. Runs against the devserver with a fresh
// seeded database. The director signs in through the shared cache (auth/support.ts). Fictional data.
import { test, expect } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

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

  // Default: staff, 25 to a page, a link to the next page; the picker offers 30 and says there are more.
  await page.goto('/s/sidr/director/admin/people');
  await expect(page.locator('tr[data-testid=row]')).toHaveCount(25);
  await expect(page.locator('.dv [name=show] option:checked').first()).toHaveText('الموظفون');
  await expect(page.locator('.dv a[href*="cursor="]').first()).toBeVisible();
  expect(await page.locator('#person_id option').count()).toBe(31); // the placeholder and 30 people
  await page.locator('.band-actions a[href="#invite-person"]').click();
  await expect(page.locator('#invite-person .person-hint').first()).toContainText('حدّد البحث');
  await page.locator('#role').selectOption('teacher');
  await page.locator('#pq').fill(name(17));
  await expect(page.locator('#person_id option').nth(1)).toHaveText(name(17));
  await expect(page.locator('#role')).toHaveValue('teacher');
  await page.locator('#pq').fill(name(18));
  await expect(page.locator('#person_id option').nth(1)).toHaveText(name(18));

  // The family is not among the staff: the Benali and Bouzid children never drown the list.
  await page.goto('/s/sidr/director/admin/people?q=' + encodeURIComponent('سلمى بوزيد'));
  await expect(page.locator('tr[data-testid=row]')).toHaveCount(0);
  await page.goto('/s/sidr/director/admin/people?show=students&q=' + encodeURIComponent('سلمى بوزيد'));
  await expect(page.locator('tr[data-testid=row]', { hasText: 'سلمى بوزيد' })).toHaveCount(1);
  await page.goto('/s/sidr/director/admin/people?show=guardians&q=' + encodeURIComponent('بن علي'));
  await expect(page.locator('tr[data-testid=row]', { hasText: 'فاطمة بن علي' })).toHaveCount(1);

  // The picker finds one person by name, with or without diacritics (crates/arabic), and offers only her.
  const search = (q: string, show = 'staff') =>
    `/s/sidr/director/admin/people?pq=${encodeURIComponent(q)}&pshow=${show}`;
  await page.goto(search(`مُرشَّحة اختبار ${stamp}-17`));
  await expect(page.locator('#person_id option')).toHaveCount(2);
  await expect(page.locator('#person_id option').nth(1)).toHaveText(name(17));
  // A person without an email is marked: no account can be made until one is added (FR-008).
  await page.goto(search(noEmail));
  await expect(page.locator('#person_id option').nth(1)).toContainText('بلا بريد إلكتروني');
  // Students are found by asking for students.
  await page.goto(search('سلمى بوزيد'));
  await expect(page.locator('#person_id option')).toHaveCount(1);
  await page.goto(search('سلمى بوزيد', 'students'));
  await expect(page.locator('#person_id option').nth(1)).toContainText('سلمى بوزيد');
  await context.close();

  // Without JavaScript: search, choose, send.
  const plain = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined, javaScriptEnabled: false });
  await plain.addCookies(director);
  const p = await plain.newPage();
  await p.goto('/s/sidr/director/admin/people');
  await p.locator('.band-actions a[href="#invite-person"]').click();
  await p.locator('#pq').fill(name(5));
  await Promise.all([p.waitForURL(/[?&]pq=/), p.locator('form.picker').getByRole('button', { name: 'بحث' }).click()]);
  await p.locator('#person_id').selectOption({ label: name(5) });
  await p.locator('#role').selectOption('teacher');
  await p.getByRole('button', { name: 'إرسال الدعوة' }).click();
  await expect(p.locator('.banner')).toContainText('أُرسلت الدعوة');
  await plain.close();
});
