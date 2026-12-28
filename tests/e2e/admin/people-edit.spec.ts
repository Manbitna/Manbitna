import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { DIRECTOR, needsDatabase, sessionCookies, INVITE_ACTION } from '../auth/support';

needsDatabase(test.skip);
test.setTimeout(120_000);

test('013 directory has one list, atomic editing, retained errors and context', async ({ browser, baseURL }, info) => {
  const cookies = await sessionCookies(browser, baseURL!, DIRECTOR);
  const context = await browser.newContext({ ...info.project.use, baseURL });
  await context.addCookies(cookies);
  const name = `شخص تعديل ${Date.now()} ${info.project.name}`;
  const response = await context.request.post('/s/sidr/director/admin/people', {
    headers: { 'sec-fetch-site': 'same-origin' }, form: { name_ar: name }, maxRedirects: 0,
  });
  expect(response.status()).toBe(303);
  const page = await context.newPage();
  await page.goto('/s/sidr/director/admin/people?show=all&q=' + encodeURIComponent(name));
  const row = page.getByTestId('row');
  await expect(row).toHaveCount(1);
  await expect(page.locator('.people-cards')).toHaveCount(0);
  // 056 FR-020: access status is off until chosen.
  await page.locator('.dv [popovertarget^="dv-c-"]').first().click();
  await page.locator('.dv-cols form:visible').getByLabel('حالة الوصول').check();
  await page.locator('.dv-cols form:visible').getByRole('button', { name: 'حفظ' }).click();
  await expect(row).toContainText('بلا حساب');
  const opener = row.locator('a.dv-id');
  await opener.click();
  const dialog = page.locator('#person-editor');
  await expect(dialog).toBeVisible();
  await expect(dialog).not.toContainText('عنوان الدخول');
  await page.keyboard.press('Escape');
  await expect(opener).toBeFocused();
  await opener.click();
  await dialog.locator('[name="email"]').fill('broken');
  await dialog.locator('[name="form_of_address"]').selectOption('f');
  await dialog.getByRole('button', { name: 'حفظ التغييرات' }).click();
  await expect(dialog.locator('[name="email"]')).toHaveValue('broken');
  await expect(dialog.locator('[name="email"]')).toBeFocused();
  await expect(dialog.locator('[name="form_of_address"]')).toHaveValue('f');
  await expect(dialog).toContainText('أدخل بريدًا إلكترونيًا صحيحًا');
  await dialog.locator('[name="email"]').fill(`edit.${Date.now()}@example.test`);
  await dialog.getByRole('button', { name: 'حفظ التغييرات' }).click();
  await expect(page).toHaveURL(/notice=contact-saved/);
  await expect(page.locator('.dv input[type=search]')).toHaveValue(name);
  await expect(page.locator('.banner')).toContainText(name);
  // The list has no form of address column (049), so the editor shows that it was saved.
  await page.getByTestId('row').locator('a.dv-id').click();
  await expect(dialog.locator('[name="form_of_address"]')).toHaveValue('f');
  await page.keyboard.press('Escape');
  const results = await new AxeBuilder({ page }).analyze();
  expect(results.violations).toEqual([]);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await context.close();
});

test('013 actions and person editing work with JavaScript disabled', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL, javaScriptEnabled: false });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();
  await page.goto('/s/sidr/director/admin/people?q=' + encodeURIComponent('أمينة'));
  await page.locator(INVITE_ACTION).click();
  await expect(page.locator('#invite-sheet')).toBeVisible();
  await expect(page.locator('#invite-sheet input[name="grants"]:checked')).toHaveCount(0);
  // Without JavaScript the form is a page of its own: go back to the list.
  await page.goto('/s/sidr/director/admin/people?q=' + encodeURIComponent('أمينة'));
  await page.getByTestId('row').locator('a.dv-id').click();
  await expect(page).toHaveURL(/\/edit/);
  await expect(page.getByText('عنوان الدخول', { exact: false })).toBeVisible();
  await page.locator('#edit-email').fill('broken');
  await page.getByRole('button', { name: 'حفظ التغييرات' }).click();
  await expect(page.locator('#edit-email')).toHaveValue('broken');
  await expect(page.locator('#edit-email')).toHaveAttribute('aria-invalid', 'true');
  await context.close();
});
