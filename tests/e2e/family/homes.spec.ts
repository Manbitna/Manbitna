// Guardian and student homes (feature 001 T059; US3; FR-015, FR-016; quickstart V3).
//
// A guardian lands on the child chooser and sees only the children they are linked to; a child they
// are not linked to is refused with 403, and nothing of it is on the page. A student sees only their
// own space. Runs against the devserver with a fresh seeded database (feature 002's fictional
// families); sign-ins go through the shared cache (auth/support.ts), never on their own.
import { test, expect } from '@playwright/test';
import { portOf, withLock } from '../locks';
import { AMINA, DIRECTOR, mailTo, needsDatabase, pickPerson, sessionCookies } from '../auth/support';

needsDatabase(test.skip);
test.setTimeout(90_000);

// The seeded ids of tools/seed/src/students.rs (`ids::STUDENT_*`).
const AMINE = '01930000-0000-7000-8000-000000090041'; // أمين بن علي: the Benali family, not Amina's
const SALMA = '01930000-0000-7000-8000-000000090045'; // سلمى بوزيد: Amina's daughter
const UNKNOWN = '01930000-0000-7000-8000-0000000fffff';

test('a guardian lands on the child chooser, opens a linked child, and is refused an unlinked one', async ({
  browser,
  baseURL,
}, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  await context.addCookies(await sessionCookies(browser, baseURL!, AMINA));
  const page = await context.newPage();

  // 012 US3: the home opens on her one linked child's day (no switcher for a single child).
  const home = await page.goto('/s/sidr/guardian/');
  expect(home?.status()).toBe(200);
  const chooser = page.locator('[data-block="today"]');
  await expect(chooser).toContainText('سلمى بوزيد');
  await expect(page.locator('.kids')).toHaveCount(0);
  await expect(page.locator('body')).not.toContainText('أمين بن علي');
  await expect(page.locator('body')).not.toContainText('ليلى سعدي');

  // The child page: her details, the notices section, and the statement because Amina is the payer.
  await chooser.getByRole('link', { name: 'البيانات' }).click();
  await expect(page).toHaveURL(new RegExp(`/s/sidr/guardian/child/${SALMA}$`));
  await expect(page.locator('h1')).toContainText('سلمى بوزيد');
  await expect(page.locator('[data-section="child-profile"]')).toContainText('S26-');
  await expect(page.locator('[data-section="child-notices"]')).toBeVisible();
  await expect(page.locator('[data-section="child-statement"]')).toBeVisible();
  // Nobody else of the family is named on it.
  await expect(page.locator('body')).not.toContainText('فاطمة');

  // A child of another family, one that does not exist, and a role that is not a guardian's: 403,
  // with nothing of the child on the page.
  for (const id of [AMINE, UNKNOWN]) {
    const refused = await page.goto(`/s/sidr/guardian/child/${id}`);
    expect(refused?.status(), id).toBe(403);
    await expect(page.locator('body')).not.toContainText('أمين بن علي');
    await expect(page.locator('body')).not.toContainText('بن علي');
  }
  // The office's record page is not a guardian's to open either.
  expect((await page.goto(`/s/sidr/guardian/students/${SALMA}`))?.status()).toBe(403);
  await context.close();
});

test('a student sees only their own space', async ({ browser, baseURL }, info) => {
  // The adult learner has no account until the office invites them; one invitation per database, so
  // the desktop run makes it and the phone run has nothing to add (the page is the same).
  test.skip(info.project.name !== 'desktop', 'the student account is made once, by the desktop run');
  const port = portOf(baseURL);
  const email = `omar.cherif.${Date.now()}@example.test`;

  const link = await withLock(port, 'omar-student', async () => {
    const staff = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
    await staff.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
    const office = await staff.newPage();
    // The person picker lists students on request (the people list defaults to staff).
    await office.goto('/s/sidr/director/admin/people?show=students&q=' + encodeURIComponent('عمر الشريف'));
    const row = office.locator('tr[data-testid=row]', { hasText: 'عمر الشريف' });
    await expect(row).toHaveCount(1);
    // 056 FR-020: access status is off until chosen.
    await office.locator('.dv [popovertarget^="dv-c-"]').first().click();
    await office.locator('.dv-cols form:visible').getByLabel('حالة الوصول').check();
    await office.locator('.dv-cols form:visible').getByRole('button', { name: 'حفظ' }).click();
    if (await row.getByText(/حساب مرتبط|دعوة/).count()) {
      return null; // an earlier run on this database already invited him
    }
    // No email yet: the office is told one is needed, adds it, then invites.
    await row.locator('a.dv-id').click();
    await office.locator('#person-editor input[name="email"]').fill(email);
    await office.locator('#person-editor').getByRole('button', { name: 'حفظ التغييرات' }).click();
    await expect(office.locator('.banner').first()).toBeVisible();
    await pickPerson(office, 'عمر الشريف', 'students');
    await office.locator('#role').selectOption('student');
    await office.getByRole('button', { name: 'إرسال الدعوة' }).click();
    await expect(office.locator('.banner')).toContainText('أُرسلت الدعوة');
    const [, path] = await mailTo(staff.request, email, /https?:\/\/[^/\s]+(\/i\/[A-Za-z0-9_-]{43})/);
    await staff.close();
    return path;
  });
  test.skip(link === null, 'the student account was made by an earlier run on this database');

  const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  const page = await context.newPage();
  await page.goto(link!);
  await page.getByRole('button', { name: 'قبول الدعوة' }).click();
  await page.waitForURL(/\/s\/sidr\/student\/$/);

  // His own record, and the sections of the student's home.
  await expect(page.locator('[data-section="my_record"]')).toContainText('عمر الشريف');
  await expect(page.locator('[data-section="my_record"]')).toContainText('S26-');
  for (const id of ['todays_classes', 'notices', 'my_attendance']) {
    await expect(page.locator(`[data-section="${id}"]`)).toBeVisible();
  }
  // Nobody else's name is on his page, and no other student's pages open.
  for (const other of ['سلمى بوزيد', 'أمين بن علي', 'ليلى سعدي']) {
    await expect(page.locator('body')).not.toContainText(other);
  }
  for (const path of [`/s/sidr/guardian/child/${SALMA}`, `/s/sidr/student/students/${SALMA}`, '/s/sidr/director/']) {
    expect((await page.goto(path))?.status(), path).toBe(403);
  }
  await context.close();
});
