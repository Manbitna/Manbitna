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

test('a filtered directory prints as one RTL document with the school identity', async ({ browser, page, baseURL }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));

  for (const [directory, title, filter] of [
    [teachers, 'المعلّمون', 'أمينة بوزيد'],
    [employees, 'الموظفون', 'ليلى بن علي'],
    [`${office}/students`, 'الطلاب', ''],
  ]) {
    // The devserver's fake renderer answers the document's HTML behind a PDF marker (045).
    const response = await page.request.post(`${directory}/print`, { form: { q: filter }, headers: { Origin: new URL(baseURL!).origin } });
    expect(response.status()).toBe(200);
    expect(response.headers()['content-type']).toBe('application/pdf');
    const document = await response.text();
    expect(document).toContain('dir="rtl"');
    expect(document).toContain('مدرسة السدر');
    expect(document).toContain(`<h1>${title}</h1>`);
    if (filter) {
      expect(document.match(/<td class="n">/g)).toHaveLength(1);
      expect(document).toContain(filter);
    }
    expect(document).not.toContain('+213');
  }

  await page.goto(`${office}/admin/audit`);
  await expect(page.getByTestId('audit-rows')
    .getByText('تجهيز قائمة للطباعة', { exact: true }).filter({ visible: true }).first()).toBeVisible();
});

test('a teacher cannot prepare office print batches, and prints their own students', async ({ browser, page, baseURL }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, AMINA));
  for (const [directory, status] of [['students', 200], ['students/print-cards', 403], ['office/staff', 403], ['admin/employees', 403]] as const) {
    const response = await page.request.post(`/s/sidr/teacher/${directory}${directory.endsWith('print-cards') ? '' : '/print'}`, {
      form: { q: '' },
      headers: { Origin: new URL(baseURL!).origin },
    });
    expect(response.status(), directory).toBe(status);
  }
});
