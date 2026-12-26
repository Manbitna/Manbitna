// 051 FR-017, FR-018: the phone's bar is the apps' bar, the office's School list opens every row, and the
// menu stays on wider windows.
import { expect, test } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

for (const [who, membership, role, labels] of [
  ['the director', DIRECTOR, 'director', ['الرئيسية', 'اليوم', 'المسح', 'الرسائل', 'المدرسة']],
  ['a teacher', AMINA, 'teacher', ['الرئيسية', 'جدولي', 'المسح', 'مجموعاتي', 'الرسائل']],
] as const) {
  test(`${who} gets the apps' bar`, async ({ browser, baseURL, page }, info) => {
    needsDatabase(info.skip);
    await page.context().addCookies(await sessionCookies(browser, baseURL!, membership));
    await page.goto(`/s/sidr/${role}/`);
    if (info.project.name !== 'phone') {
      await expect(page.locator('.side-nav')).toBeVisible();
      await expect(page.locator('.bottom-bar')).toBeHidden();
      return;
    }
    await expect(page.locator('.bottom-bar .bar-label')).toHaveText([...labels]);
    await page.locator('.bottom-bar .bar-item').filter({ hasText: 'الرسائل' }).click();
    await expect(page.locator('nav.tabs .tab').first()).toHaveText('الإعلانات');
    if (role !== 'director') return;
    await page.locator('.bottom-bar a[href$="/director/school"]').click();
    const hrefs = await page.locator('.school-hub a').evaluateAll((all) => all.map((a) => a.getAttribute('href')!));
    expect(hrefs.length).toBeGreaterThan(5);
    for (const href of hrefs) expect((await page.request.get(href)).status(), href).toBe(200);
  });
}
