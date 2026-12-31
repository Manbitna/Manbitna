// Teacher register flow: 25-pupil roster, mark remaining present, submit, no-JS & RTL (feature 004 US3 T087; SC-002, V13, V14).
import { expect, test } from '@playwright/test';
import { AMINA, needsDatabase, sessionCookies } from './auth/support';
import { withTeacherRegister } from './attendance-support';

test.describe('004 US3: attendance register online & no-JS', () => {
  test.setTimeout(90_000);
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('a teacher opens My Registers in RTL and a writable register renders radio controls with and without JS', async ({ browser, baseURL }, info) => {
    const url = baseURL ?? 'http://localhost:8787';
    for (const javaScriptEnabled of [true, false]) {
      const ctx = await browser.newContext({ ...info.project.use, baseURL: url, javaScriptEnabled });
      try {
        const page = await ctx.newPage();
        await ctx.addCookies(await sessionCookies(browser, url, AMINA));
        await page.goto('/s/sidr/teacher/registers');
        await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
        await withTeacherRegister(browser, page, url, async ({ unmarkedIds, dir, started, hasMarks }) => {
          await expect(page.locator('html')).toHaveAttribute('dir', dir);
          await expect(page.locator('[data-mb-register]')).toBeVisible();
          // A register nobody has marked has one status and nothing to say about sending yet.
          await expect(page.getByTestId('sync-indicator-top')).toBeAttached();
          await expect(page.locator(`input[name="mark_${unmarkedIds[0]}"]`)).toHaveCount(4);
          await expect(page.getByTestId('btn-mark-remaining')).toBeVisible();
          // 038 FR-052: once started, marked, or anchored to a day register, the menu explains why
          // cancelling is refused; otherwise it offers cancel.
          await page.getByTestId('register-more').click();
          const why = page.locator('#register-more summary');
          if (started || hasMarks || (await why.count()) > 0) {
            await why.click();
            await expect(page.locator('#register-more details p')).toBeVisible();
          } else {
            await expect(page.getByTestId('session-cancel-link')).toBeVisible();
          }
          await page.keyboard.press('Escape');
          if (!javaScriptEnabled) return;
          // 012 FR-028: every number of the page follows each tap.
          const localize = (value: number) => page.locator('[data-mb-register]').getAttribute('data-digits')
            .then(d => (d === 'arab' ? String(value).replace(/\d/g, n => '٠١٢٣٤٥٦٧٨٩'[Number(n)]) : String(value)));
          const total = await page.getByTestId('register-form').locator('[data-student-row]').count();
          const marked = total - unmarkedIds.length;
          await page.context().route('**/register/sync', route => route.abort());
          for (const id of unmarkedIds.slice(0, 2)) await page.locator(`input[name="mark_${id}"][value="present"]`).check();
          const rest = await localize(total - marked - 2);
          await expect(page.locator('[data-count-rest]')).toHaveText(rest);
          await expect(page.locator('.task-foot [data-prog-rest]')).toContainText(rest);
          await expect(page.locator('.att-prog [data-prog-marked]')).toHaveText(await localize(marked + 2));
          await page.setViewportSize({ width: 320, height: 640 });
          expect(await page.locator('.task-foot [data-prog-rest]').evaluate(el => el.getClientRects().length && el.scrollHeight <= parseFloat(getComputedStyle(el).lineHeight) * 1.5)).toBe(true);
        });
      } finally {
        await ctx.close();
      }
    }
  });
});
