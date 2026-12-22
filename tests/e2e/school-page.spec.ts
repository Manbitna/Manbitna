// 033 US7 (T050): the phone's bar is the apps' bar, the School page opens every row, and the rail
// stays on wider windows.
import { expect, test } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

for (const [who, membership, role, labels] of [
  ['the director', DIRECTOR, 'director', ['الرئيسية', 'الجدول', 'المسح', 'الرسائل', 'المدرسة']],
  ['a teacher', AMINA, 'teacher', ['الرئيسية', 'السجلات', 'المسح', 'الرسائل', 'المدرسة']],
] as const) {
  test(`${who} gets the apps' bar and a School page`, async ({ browser, baseURL, page }, info) => {
    needsDatabase(info.skip);
    await page.context().addCookies(await sessionCookies(browser, baseURL!, membership));
    await page.goto(`/s/sidr/${role}/`);
    if (info.project.name !== 'phone') {
      await expect(page.locator('.side-nav')).toBeVisible();
      await expect(page.locator('.bottom-bar')).toBeHidden();
      return;
    }
    await expect(page.locator('.bottom-bar .bar-label')).toHaveText([...labels]);
    await page.locator(`.bottom-bar a[href$="/${role}/school"]`).click();
    const sections = page.locator('.school-section');
    await expect(sections.first()).not.toHaveAttribute('open');
    await sections.first().locator('summary').click();
    await expect(sections.first().locator('.row-main').first()).toBeVisible();
    await page.locator(`.bottom-bar .bar-item`).filter({ hasText: 'الرسائل' }).click();
    const segments = page.locator('.message-tabs .tab');
    await expect(segments.first()).toHaveText('الإعلانات');
    await segments.first().click();
    await expect(segments.first()).toHaveAttribute('aria-current', 'page');
    await page.goto(`/s/sidr/${role}/school`);
    const hrefs = await page.locator('.school-hub a').evaluateAll((all) => all.map((a) => a.getAttribute('href')!));
    for (const href of hrefs) expect((await page.request.get(href)).status(), href).toBe(200);
  });
}
