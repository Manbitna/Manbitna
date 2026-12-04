// Platform support with a school-approved, time-limited grant, and the operator console (feature 001
// T079 to T081, T084 usage page; US7; FR-021, FR-022; quickstart V14).
//
// The operator and the director sign in through the shared sign-in cache (auth/support.ts). The
// operator's access to Sidr is shared state, so the test holds a lock for the whole run on this port
// (the desktop and phone projects take turns) and ends with the grant revoked. Fictional data only.
import { test, expect } from '@playwright/test';
import { withLock } from '../locks';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);
test.setTimeout(120_000);

const OPERATOR = 'operator@example.test';
const SIDR_ID = '01930000-0000-7000-8000-000000000101';
const PURPOSE = 'مساعدة في استيراد البيانات';

test('V14: refused without a grant, allowed and audited under one, refused after it is revoked', async ({
  browser,
  baseURL,
  page,
}, info) => {
  const port = new URL(baseURL!).port;
  const operatorCookies = await sessionCookies(browser, baseURL!, OPERATOR);
  const directorCookies = await sessionCookies(browser, baseURL!, DIRECTOR);

  await withLock(port, 'support', async () => {
    const operator = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
    await operator.addCookies(operatorCookies);
    const ops = await operator.newPage();
    await page.context().addCookies(directorCookies);

    // The console lists schools from metadata: names and status, no person of any school.
    await ops.goto('/ops/');
    await expect(ops.getByRole('heading', { name: 'المدارس' })).toBeVisible();
    await expect(ops.locator('[data-testid="schools"]')).toContainText('مدرسة السدر');
    await expect(ops.locator('[data-testid="schools"]')).toContainText('مدرسة النور');
    await expect(ops.locator('body')).not.toContainText('أمينة بوزيد');
    await ops.getByRole('link', { name: /مدرسة السدر/ }).click();
    await expect(ops.locator('body')).toContainText('لا يمكنك الاطّلاع على سجلّات هذه المدرسة');
    await expect(ops.locator('[data-testid="records-link"]')).toHaveCount(0);

    // Opening a record without a grant is refused, in Arabic, with nothing of the school in it.
    const refused = await ops.goto(`/ops/schools/${SIDR_ID}/people`);
    expect(refused?.status()).toBe(403);
    await expect(ops.locator('body')).not.toContainText('أمينة بوزيد');

    // The director grants two hours for a stated purpose.
    await page.goto('/s/sidr/director/admin/support');
    await page.locator('.band-actions a[href="#new-support"]').click();
    await expect(page.getByRole('heading', { name: 'وصول الدعم', level: 1 })).toBeVisible();
    const option = page.locator('#operator option', { hasText: OPERATOR });
    await page.locator('#operator').selectOption((await option.getAttribute('value'))!);
    await page.locator('#duration').selectOption('2h');
    // A purpose is required.
    await page.getByRole('button', { name: 'منح الوصول' }).click();
    await expect(page.locator('.fmsg[data-kind="error"]').first()).toBeVisible();
    await page.locator('#purpose').fill(PURPOSE);
    await page.locator('#operator').selectOption((await option.getAttribute('value'))!);
    await page.getByRole('button', { name: 'منح الوصول' }).click();
    await expect(page.locator('.banner')).toContainText('مُنح الوصول');
    const row = page.locator('li.person[data-support][data-state="present"]', { hasText: PURPOSE });
    await expect(row).toContainText('ساري');

    // Now the operator opens the records (names and roles, read only), and each request is audited.
    await ops.goto(`/ops/schools/${SIDR_ID}`);
    await ops.getByTestId('records-link').click();
    await expect(ops.locator('[data-testid="people"]')).toContainText('أمينة بوزيد');
    await expect(ops.locator('.banner')).toContainText(PURPOSE);
    await expect(ops.locator('body')).not.toContainText('amina@example.test');
    expect((await ops.goto(`/ops/schools/${SIDR_ID}/people`))?.status()).toBe(200);

    await page.goto('/s/sidr/director/admin/audit?action=support.access');
    const trail = page.locator('[data-testid="audit-rows"]');
    await expect(trail).toContainText('وصول الدعم إلى السجلات');
    await expect(trail).toContainText('مسؤول المنصّة');
    await expect(trail).toContainText(PURPOSE);
    expect(await page.locator('[data-testid="audit-rows"] tbody tr').count()).toBeGreaterThanOrEqual(2);
    // The grant page counts the accesses.
    await page.goto('/s/sidr/director/admin/support');
    await expect(row).toContainText('عدد مرات الوصول');

    // The other school stays closed whatever the grant says.
    const nour = await ops.goto('/ops/');
    expect(nour?.status()).toBe(200);
    expect((await ops.goto('/ops/schools/01930000-0000-7000-8000-000000000102/people'))?.status()).toBe(403);

    // The director revokes (a reason is required); the operator is refused at the next request.
    await page.goto('/s/sidr/director/admin/support');
    await row.getByRole('button', { name: 'إبطال الوصول' }).click();
    const dialog = row.locator('dialog');
    await expect(dialog.locator('[data-confirm]')).toBeDisabled();
    await dialog.locator('textarea[name="reason"]').fill('اكتملت المساعدة');
    await dialog.locator('[data-confirm]').click();
    await expect(page.locator('.banner')).toContainText('أُبطل الوصول');
    expect((await ops.goto(`/ops/schools/${SIDR_ID}/people`))?.status()).toBe(403);
    await page.goto('/s/sidr/director/admin/audit?action=support_grant.revoked');
    await expect(page.locator('[data-testid="audit-rows"]')).toContainText('اكتملت المساعدة');
    await operator.close();
  });
});

test('the usage page of the console shows each free limit', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, OPERATOR));
  await page.goto('/ops/usage');
  await expect(page.getByRole('heading', { name: 'استهلاك الخدمة' })).toBeVisible();
  for (const metric of ['طلبات العامل', 'استعلامات قاعدة البيانات', 'الرسائل المرسلة', 'عمليات الطابور']) {
    await expect(page.locator('[data-testid="usage"]').first()).toContainText(metric);
  }
});

test('a school member is refused at the console', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  expect((await page.goto('/ops/'))?.status()).toBe(403);
  expect((await page.goto('/ops/usage'))?.status()).toBe(403);
});
