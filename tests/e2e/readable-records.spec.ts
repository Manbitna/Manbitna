import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

test.describe('013 readable records', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('audited collections pair identity and state on desktop and phone', async ({ browser, baseURL }) => {
    const url = baseURL!;
    for (const width of [1440, 390]) {
      for (const [email, path] of [
        [DIRECTOR, '/s/sidr/director/absences'],
        [DIRECTOR, '/s/sidr/director/cover'],
        [DIRECTOR, '/s/sidr/director/registers/outstanding'],
        [DIRECTOR, '/s/sidr/director/attendance/absent'],
        [DIRECTOR, '/s/sidr/director/inbox'],
        [AMINA, '/s/sidr/teacher/absences'],
        [AMINA, '/s/sidr/teacher/registers'],
        ['omar@sidr.example.test', '/s/sidr/student/attendance'],
      ]) {
        const context = await browser.newContext({ baseURL: url, viewport: { width, height: 900 } });
        await context.addCookies(await sessionCookies(browser, url, email));
        const page = await context.newPage();
        await page.goto(path);
        await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
        expect(await page.locator('.att-list,.att-chip').count(), path).toBe(0);
        expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), path).toBeLessThanOrEqual(2);
        if (path.endsWith('/registers/outstanding')) {
          // 027 view 3 stacks each row on a phone (group, teacher, time, state, action), as its mockup does,
          // so the 013 "identity beside state" pairing is replaced by: every row names the group and the state.
          const late = page.locator('[data-testid="outstanding-row"]');
          for (const row of await late.all()) {
            await expect(row.locator('[data-testid="outstanding-open"]')).toBeVisible();
            await expect(row.locator('.chip')).toBeVisible();
          }
        }
        const rows = page.locator('table[data-record-layout="state"] tbody tr');
        for (const row of await rows.all()) {
          const cells = row.locator('td');
          if (await cells.count() < 2) continue;
          const [identity, state] = await Promise.all([cells.nth(0).boundingBox(), cells.nth(1).boundingBox()]);
          expect(identity && state && identity.y < state.y + state.height && state.y < identity.y + identity.height, path).toBeTruthy();
        }
        await page.evaluate(() => {
          const root = document.documentElement;
          root.style.fontSize = `${parseFloat(getComputedStyle(root).fontSize) * 2}px`;
        });
        // Polled: the section tabs refit on the frame after the text grows (046 FR-007).
        await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth - innerWidth), { message: `${path} 200%` }).toBeLessThanOrEqual(2);
        await context.close();
      }
    }
  });

  test('office register uses accessible sheets with and without JavaScript', async ({ browser, baseURL }) => {
    const cookies = await sessionCookies(browser, baseURL!, DIRECTOR);
    for (const javaScriptEnabled of [true, false]) {
      const context = await browser.newContext({ baseURL, javaScriptEnabled, viewport: { width: 390, height: 844 } });
      await context.addCookies(cookies);
      const page = await context.newPage();
      await page.goto('/s/sidr/director/registers/outstanding');
      const link = page.locator('[data-testid="outstanding-row"] a[href*="/register"]').first();
      if (await link.count()) {
        await link.click();
        await expect(page.getByTestId('register-state')).toBeVisible();
        const opener = page.locator('a[data-sheet-open^="correct-"]').first();
        if (await opener.count()) {
          await opener.click();
          await expect(page.locator('dialog.sheet:visible')).toHaveCount(1);
          await page.locator('dialog.sheet:visible [data-sheet-close]').click();
          await expect(page.locator('dialog.sheet:visible')).toHaveCount(0);
        }
        if (javaScriptEnabled) {
          expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
          await page.evaluate(() => { document.documentElement.dir = 'ltr'; });
          expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(2);
        }
      }
      await context.close();
    }
  });
});
