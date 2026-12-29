// Sensitive permission grants (feature 001 T075 to T077; US6; FR-017; quickstart V12).
//
// Each test invites its own people, so the desktop and phone projects never grant each other's
// permissions, and the fixture people stay as they were. Runs against the devserver with a fresh seeded
// database; the invitation links are read from the dev mailer. The director signs in through the shared
// sign-in cache (auth/support.ts), never on its own. Fictional data only.
import { test, expect, type Page } from '@playwright/test';
import { confirmRow, rowAction } from '../rows';
import { withLock, portOf } from '../locks';
import { DIRECTOR, inviteAndAccept, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);
test.setTimeout(90_000);

const REASON = 'مسؤولة عن الرسوم هذا الفصل';

/** Picks who receives the grant and waits for the permissions of their role, which replace the select. */
async function chooseHolder(page: Page, membership: string) {
  // htmx wires the form once its deferred script has run; a choice made before raises no request.
  await page.waitForFunction(() => (document.querySelector('#grant-permission') as any)?.['htmx-internal-data']?.initHash);
  const reloaded = page.waitForResponse((r) => r.url().includes('membership_id=') && r.request().method() === 'GET');
  await page.locator('#membership_id').selectOption(membership);
  await reloaded;
  await expect(page.locator('#grant-permission.htmx-settling')).toHaveCount(0);
}

/** The director's grants page: grants `permission` to the person named `name`. */
async function grant(page: Page, name: string, permission: string, reason: string) {
  await page.goto('/s/sidr/director/admin/grants');
  await page.locator('.band-actions a[href="#new-grant"]').click();
  const option = page.locator('#membership_id option', { hasText: name }).first();
  await chooseHolder(page, (await option.getAttribute('value'))!);
  await page.locator('#permission').selectOption(permission);
  await page.locator('#reason').fill(reason);
  await page.getByRole('button', { name: 'منح الصلاحية' }).click();
}

test('V12: tuition without salary visibility opens the tuition area only, and revoking closes it', async ({
  browser,
  baseURL,
  page,
}, info) => {
  const stamp = `${info.project.name}${Date.now()}`;
  const director = await sessionCookies(browser, baseURL!, DIRECTOR);
  const person = await inviteAndAccept(browser, baseURL!, director, stamp, ['administrator'], info.project.use);
  const tuition = '/s/sidr/administrator/finance/tuition';
  const pay = '/s/sidr/administrator/finance/pay';

  // Before any grant: both areas are refused, and the refusal shows nothing of the area.
  expect((await person.page.goto(tuition))?.status()).toBe(403);
  await expect(person.page.getByTestId('data-view')).toHaveCount(0);

  await page.context().addCookies(director);
  // A reason is required: the form answers with its Arabic message and grants nothing.
  await page.goto('/s/sidr/director/admin/grants');
  await page.locator('.band-actions a[href="#new-grant"]').click();
  const option = page.locator('#membership_id option', { hasText: person.name }).first();
  await chooseHolder(page, (await option.getAttribute('value'))!);
  await page.locator('#permission').selectOption('tuition');
  await page.getByRole('button', { name: 'منح الصلاحية' }).click();
  await expect(page.locator('[data-kind="error"], .fmsg[data-kind="error"]').first()).toBeVisible();
  expect((await person.page.goto(tuition))?.status()).toBe(403);

  // Tuition without salary visibility: tuition opens, teacher pay stays refused.
  await grant(page, person.name, 'tuition', REASON);
  await expect(page.locator('.banner')).toContainText('مُنحت الصلاحية');
  const row = page.getByTestId('grant').filter({ hasText: person.name });
  await expect(row).toContainText('التعامل مع الرسوم الدراسية');
  await expect(row).toHaveAttribute('data-state', 'present');
  await rowAction(row, 'التفاصيل');
  await expect(page.locator('dialog[open]')).toContainText(REASON);

  expect((await person.page.goto(tuition))?.status()).toBe(200);
  await expect(person.page.getByTestId('data-view')).toBeVisible();
  expect((await person.page.goto(pay))?.status()).toBe(403);
  await expect(person.page.getByRole('heading', { name: 'تعذّر فتح هذه الصفحة' })).toBeVisible();
  await person.page.goto('/s/sidr/administrator/');
  // 006 + 012 FR-050: the home shows the tuition block and links nothing about teacher pay.
  await expect(person.page.locator('[data-block="tuition"]')).toBeVisible();
  await expect(person.page.locator('#home-live a[href$="/finance/pay"]')).toHaveCount(0);

  // Revoking needs a reason (the confirm button waits for it) and closes the area at the next request.
  await page.goto('/s/sidr/director/admin/grants');
  await confirmRow(row.and(page.locator('[data-state="present"]')), 'إبطال الصلاحية', 'انتهت مهمة الرسوم');
  await expect(page.locator('.banner')).toContainText('أُبطلت الصلاحية');
  await expect(row).toHaveAttribute('data-state', 'absent');
  expect((await person.page.goto(tuition))?.status()).toBe(403);

  // Both events are in the audit trail with their reasons.
  await page.goto('/s/sidr/director/admin/audit?action=grant.revoked');
  await expect(page.locator('[data-testid="audit-rows"]')).toContainText('انتهت مهمة الرسوم');
  await page.goto('/s/sidr/director/admin/audit?action=grant.created');
  await expect(page.locator('[data-testid="audit-rows"]')).toContainText(REASON);
  await person.context.close();
});

test('V12: a director never sees pay by default, and salary visibility is a separate grant', async ({
  browser,
  baseURL,
  page,
}) => {
  // The Nour director: the director defaults (manage roles, tuition, contact numbers) and no salary.
  // Shared fixture, so the test takes a lock and puts the grant back.
  const nour = await sessionCookies(browser, baseURL!, 'director@nour.example.test');
  await withLock(portOf(baseURL), 'nour-salary', async () => {
    await page.context().addCookies(nour);
    await page.goto('/s/nour/director/');
    await expect(page.locator('[data-block="tuition"]')).toBeVisible();
    await expect(page.locator('#home-live a[href$="/finance/pay"]')).toHaveCount(0);
    expect((await page.goto('/s/nour/director/finance/pay'))?.status()).toBe(403);

    await page.goto('/s/nour/director/admin/grants');
    await page.locator('.band-actions a[href="#new-grant"]').click();
    const option = page.locator('#membership_id option', { hasText: 'كريم الحداد' }).first();
    await chooseHolder(page, (await option.getAttribute('value'))!);
    await page.locator('#permission').selectOption('salary_visibility');
    await page.locator('#reason').fill('اطّلاع على الرواتب لإعداد الشهر');
    await page.getByRole('button', { name: 'منح الصلاحية' }).click();
    await expect(page.locator('.banner')).toContainText('مُنحت الصلاحية');
    try {
      await page.goto('/s/nour/director/');
      // The grant opens the page, but the home still links nothing: 007 is not built (012 FR-050).
      await expect(page.locator('#home-live a[href$="/finance/pay"]')).toHaveCount(0);
      expect((await page.goto('/s/nour/director/finance/pay'))?.status()).toBe(200);
      await expect(page.locator('[data-area="pay"]')).toContainText('متابعة أجور المعلّمين غير متاحة في هذا الإصدار');
    } finally {
      await page.goto('/s/nour/director/admin/grants');
      const row = page.locator('[data-testid="grant"][data-state="present"]', { hasText: 'الاطّلاع على الرواتب' });
      await confirmRow(row, 'إبطال الصلاحية', 'انتهى إعداد الشهر');
      await expect(page.locator('.banner')).toContainText('أُبطلت الصلاحية');
    }
    expect((await page.goto('/s/nour/director/finance/pay'))?.status()).toBe(403);
  });
});

test('the grants and support pages are refused to an administrator without manage_roles', async ({ browser, baseURL }, info) => {
  const stamp = `${info.project.name}${Date.now()}`;
  const director = await sessionCookies(browser, baseURL!, DIRECTOR);
  const admin = await inviteAndAccept(browser, baseURL!, director, stamp, ['administrator'], info.project.use);
  for (const path of ['grants', 'support', 'people', 'audit']) {
    expect((await admin.page.goto(`/s/sidr/administrator/admin/${path}`))?.status(), path).toBe(403);
  }
  await admin.context.close();
});
