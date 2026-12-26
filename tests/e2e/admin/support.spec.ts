// The operator console (feature 001 T080, T084 usage page; US7), and the school's side of operator
// access (feature 053 FR-001, FR-019): a school grants nothing and reads who was in.
//
// The operator and the director sign in through the shared sign-in cache (auth/support.ts). Fictional
// data only.
import { test, expect } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);
test.setTimeout(120_000);

const OPERATOR = 'operator@example.test';
const SIDR_ID = '01930000-0000-7000-8000-000000000101';

test('the console shows schools and counts, never a person', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, OPERATOR));
  await page.goto('/ops/');
  await expect(page.getByRole('heading', { name: 'المدارس' })).toBeVisible();
  await expect(page.locator('[data-testid="schools"]')).toContainText('مدرسة السدر');
  await expect(page.locator('[data-testid="schools"]')).toContainText('مدرسة النور');
  await page.goto(`/ops/schools/${SIDR_ID}`);
  await expect(page.getByTestId('access-start')).toBeVisible();
  await expect(page.locator('body')).not.toContainText('أمينة بوزيد');
});

test('a school has no form to grant support access', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  expect((await page.goto('/s/sidr/director/admin/support'))?.status()).toBe(200);
  await expect(page.locator('#operator')).toHaveCount(0);
  await expect(page.locator('a[href="#new-support"]')).toHaveCount(0);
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
