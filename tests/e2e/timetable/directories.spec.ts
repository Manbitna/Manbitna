import { expect, test } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

const office = '/s/sidr/director';
const teachers = `${office}/office/staff`;
const employees = `${office}/admin/employees`;

test('teacher and employee listings open profiles from their own section', async ({ browser, page, baseURL }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  await page.goto(teachers);
  await expect(page.getByRole('heading', { level: 1, name: 'المعلّمون' })).toBeVisible();
  await expect(page.locator('[data-testid="staff-row"]:visible', { hasText: 'أمينة بوزيد' })).toHaveCount(1);
  await expect(page.locator('[data-testid="staff-row"]', { hasText: 'ليلى بن علي' })).toHaveCount(0);

  await page.goto(employees);
  await expect(page.getByRole('heading', { level: 1, name: 'الموظفون' })).toBeVisible();
  await expect(page.locator('[data-testid="staff-row"]', { hasText: 'أمينة بوزيد' })).toHaveCount(0);
  await page.locator('[data-testid="staff-row"]:visible').getByRole('link', { name: /ليلى بن علي/ }).click();
  await expect(page).toHaveURL(/\/office\/staff\/[\da-f-]+$/);
  await expect(page.getByRole('heading', { level: 1, name: 'ليلى بن علي' })).toBeVisible();
  await expect(page.locator(`main a[href="${employees}"]`).first()).toBeVisible();

  await page.goto(`${office}/office/groups`);
  await page.locator('a[href*="/office/groups/"]:visible').filter({ hasText: /.+/ }).first().click();
  const student = page.locator('[data-testid="roster-row"] a[href*="/students/"]:visible').first();
  const profile = await student.getAttribute('href');
  expect(profile).toMatch(/\/students\/[\da-f-]+$/);
  await student.click();
  await expect(page).toHaveURL(new URL(profile!, baseURL).toString());
});

test('filtered print batches contain directory rows and school identity in RTL', async ({ browser, page, baseURL }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));

  for (const [directory, title, filter] of [
    [teachers, 'المعلّمون', 'أمينة بوزيد'],
    [employees, 'الموظفون', 'ليلى بن علي'],
    [`${office}/students`, '', ''],
  ]) {
    await page.goto(directory);
    if (filter) await page.locator('#q').fill(filter);
    await page.getByRole('button', { name: 'طباعة القائمة' }).click();
    await expect(page).toHaveURL(`${directory}/print`);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.locator('.directory-print h1')).toBeVisible();
    if (title) await expect(page.locator('.directory-print h1')).toHaveText(title);
    const rows = page.locator('.directory-print tbody tr');
    if (filter) {
      await expect(rows).toHaveCount(1);
      await expect(rows.first()).toContainText(filter);
    } else {
      await expect(rows.first()).toBeVisible();
    }
    await expect(page.locator('.directory-print')).not.toContainText('+213');
    await expect(page.locator('.app-rail')).toHaveCount(1);
    await page.emulateMedia({ media: 'print' });
    await expect(page.locator('.app-rail')).toBeHidden();
    await expect(page.locator('[data-directory-print]')).toBeHidden();
    await expect(page.locator('.directory-print thead')).toHaveCSS('display', 'table-header-group');
    await page.emulateMedia({ media: 'screen' });
  }

  await page.goto(`${office}/admin/audit`);
  await expect(page.getByTestId('audit-rows')
    .getByText('تجهيز قائمة للطباعة', { exact: true }).filter({ visible: true }).first()).toBeVisible();
});

test('a teacher cannot prepare office print batches', async ({ browser, page, baseURL }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, AMINA));
  for (const directory of ['students', 'office/staff', 'admin/employees']) {
    const response = await page.request.post(`/s/sidr/teacher/${directory}/print`, {
      form: { q: '' },
      headers: { Origin: new URL(baseURL!).origin },
    });
    expect(response.status()).toBe(403);
  }
});
