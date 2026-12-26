import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);
const SALMA = '01930000-0000-7000-8000-000000090045';

for (const [role, email, path] of [
  ['teacher', AMINA, '/s/sidr/teacher/schedule'],
  ['guardian', AMINA, `/s/sidr/guardian/child/${SALMA}/schedule`],
  ['office', DIRECTOR, '/s/sidr/director/office/timetables/versions'],
] as const) {
  test(`${role}: semantic seven-day week and phone day links without JavaScript`, async ({ browser, baseURL }, info) => {
    const context = await browser.newContext({ ...info.project.use, baseURL, javaScriptEnabled: false });
    await context.addCookies(await sessionCookies(browser, baseURL!, email));
    const page = await context.newPage();
    const response = await page.goto(path);
    expect(response?.status()).toBe(200);
    if (role === 'office') await page.locator('[data-testid=tt-row][data-state=current] a.dv-id').click();
    await expect(page.locator('table.wg')).toBeVisible();
    await expect(page.locator('.wg-head[scope=col]')).toHaveCount(7);
    await expect(page.locator('.wg-head[data-weekday="5"]')).toContainText('عطلة أسبوعية');
    const phone = info.project.name === 'phone';
    if (phone) {
      await expect(page.locator('.wg-day-picker a')).toHaveCount(7);
      const sizes = await page.locator('.wg-day-picker a span, .wg-day-picker a bdi').evaluateAll(nodes =>
        nodes.map(n => parseFloat(getComputedStyle(n).fontSize)));
      expect(Math.min(...sizes), 'phone reading text is at least 15 px').toBeGreaterThanOrEqual(15);
      await page.locator('.wg-day-picker a[data-weekday="6"]').click();
      await expect(page.locator('.wg-head[data-active]')).toContainText('السبت');
      await expect(page.locator('.wg-head:visible')).toHaveCount(1);
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth)).toBe(false);
    if (role !== 'office') {
      await page.getByTestId('week-next').click();
      await expect(page).toHaveURL(/week=/);
      await page.getByTestId('week-current').click();
      await expect(page).not.toHaveURL(/week=/);
    }
    await context.close();
  });
}

test('teacher: seven full day names, zoom, keyboard and accessible table', async ({ browser, baseURL, page }, info) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, AMINA));
  await page.goto('/s/sidr/teacher/schedule?day=6');
  const errors: string[] = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.evaluate(() => {
    const style = document.createElement('style');
    style.nonce = (document.querySelector('script[nonce]') as HTMLScriptElement).nonce;
    style.textContent = 'html { font-size: 200%; }';
    document.head.append(style);
  });
  // The tab row refits (static/js/tabs.js) one frame after the text grows.
  await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth)).toBe(false);
  await page.keyboard.press('Tab');
  expect(await page.evaluate(() => document.activeElement?.tagName)).not.toBe('BODY');
  const results = await new AxeBuilder({ page }).include('table.wg').analyze();
  expect(results.violations).toEqual([]);
  expect(errors).toEqual([]);
});
