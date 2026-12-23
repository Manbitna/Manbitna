// FR-003, FR-010, FR-025. Fictional data only.
import { test, expect } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

test('Arabic compose isolates mixed-direction text and preserves keyboard order', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();
  await page.goto('/s/sidr/director/inbox/drafts');
  await page.locator('form[action$="/drafts"] button[data-variant="primary"]').click();
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  const body = page.getByLabel('نص الإعلان');
  const audience = page.locator('#inbox-audience');
  await expect(body).toHaveAttribute('dir', 'auto');
  await body.fill('B2: تقديم درس الغد إلى 14:30');
  await expect(body).toHaveCSS('direction', 'ltr');
  await body.fill('درس تجريبي 14:30 في الغرفة B2');
  await expect(body).toHaveCSS('direction', 'rtl');
  await body.focus();
  await page.keyboard.press('Tab');
  await expect(audience).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(body).toBeFocused();
  await context.close();
});

test('the inbox push script loads under the root service worker scope', async ({ page }) => {
  await page.goto('/sign-in');
  const result = await page.evaluate(async () => {
    const registration = await navigator.serviceWorker.register('/sw.js');
    await navigator.serviceWorker.ready;
    const module = await fetch('/sw/push.js');
    return [new URL(registration.scope).pathname, module.status];
  });
  expect(result).toEqual(['/', 200]);
  await expect.poll(() => page.evaluate(async () => (await navigator.serviceWorker.ready).active?.state)).toBe('activated');
});
