import { expect, test } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

test('direction reaches the center and preferences without web push', async ({ browser, baseURL, page }, info) => {
  needsDatabase(info.skip);
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  if (info.project.name === 'phone') await page.setViewportSize({ width: 320, height: 760 });
  await page.goto('/s/sidr/director/');
  if (info.project.name === 'phone') {
    const home = page.locator('.center-home-entry');
    await expect(home).toBeVisible();
    await page.locator('.bottom-bar a[href$="/director/school"]').click();
    await page.locator('.school-section summary', { hasText: 'المجتمع المدرسي' }).click();
    await page.locator('.school-section a[href$="/director/notifications"]').click();
  } else {
    await page.locator('.side-nav a[href$="/director/notifications"]').click();
  }
  await expect(page.getByRole('heading', { name: 'الإشعارات' })).toBeVisible();
  await page.getByRole('link', { name: 'تحتاج متابعة', exact: true }).click();
  await expect(page).toHaveURL(/filter=needs_follow_up/);
  await page.getByRole('link', { name: 'تفضيلات التنبيهات', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'الإشعارات على هذا الجهاز' })).toBeVisible();
});

test('a teacher can reach alert preferences but cannot open the direction center', async ({ browser, baseURL, page }, info) => {
  needsDatabase(info.skip);
  await page.context().addCookies(await sessionCookies(browser, baseURL!, AMINA));
  const result = await page.goto('/s/sidr/teacher/notifications');
  expect(result?.status()).toBe(403);
  await page.goto('/account');
  await expect(page.locator('a[href$="/teacher/notifications/preferences"]').first()).toBeVisible();
});
