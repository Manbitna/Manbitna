// The office's paper sheets page (feature 068): printing from a dialog that steps weeks, a hand
// scanner on the sheets page, and no sideways scroll right to left on a desk or a phone.
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

const SHEETS = '/s/sidr/director/office/sheets';

test.describe('068: paper sheets', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('prints a past week from the dialog and takes a scanner on the page', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url, viewport: { width: 1440, height: 900 } });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const page = await ctx.newPage();

    // One teacher on paper, set from the teachers tab with the keyboard.
    await page.goto(`${SHEETS}?tab=teachers`);
    const row = page.locator('[data-testid^="paper-teacher-"]').first();
    if (!(await row.getByTestId('teacher-print').count())) {
      await row.getByRole('button').first().press('Enter');
      await row.locator('button[name="paper"][value="1"]').press('Enter');
    }
    await expect(page).toHaveURL(/tab=teachers/);

    // The search shortcut's address opens the dialog; the week steps back and forward.
    await page.goto(`${SHEETS}#print`);
    const dialog = page.locator('#print-dialog');
    await expect(dialog).toBeVisible();
    const week = dialog.locator('input[name="week"]');
    const now = await week.inputValue();
    await dialog.getByTestId('print-prev').click();
    await expect(week).not.toHaveValue(now);
    await dialog.getByTestId('print-next').click();
    await expect(week).toHaveValue(now);
    // Nobody ticked: nothing to print.
    await dialog.getByRole('checkbox', { name: 'المعلّمون' }).uncheck();
    await expect(dialog.getByRole('alert')).toBeVisible();
    await expect(dialog.locator('button[type="submit"][data-variant="primary"]')).toBeDisabled();

    // A hand scanner types and presses Enter, with no field selected.
    await page.goto(SHEETS);
    await page.keyboard.type('999999');
    await page.keyboard.press('Enter');
    await expect(page.locator('.banner').first()).toBeVisible();

    // A handwritten slip or request is a dialog on the same page.
    await page.getByTestId('slip-open').click();
    await expect(page.locator('#slip-dialog select[name="staff"]')).toBeVisible();

    for (const width of [1440, 390]) {
      await page.setViewportSize({ width, height: 900 });
      for (const path of [SHEETS, `${SHEETS}?tab=teachers`]) {
        await page.goto(path);
        await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
        expect(await page.evaluate(() => document.documentElement.scrollWidth), `${path} at ${width}`).toBeLessThanOrEqual(width);
      }
    }
    await ctx.close();
  });
});
