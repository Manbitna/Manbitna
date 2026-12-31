// Choosing another teacher or room, and cancelling (feature 066 US2, T036; FR-013, FR-014): the search ignores
// hamza and vowels, the sections, a taken room, cancel once and every week. Nothing is confirmed, so the seeded
// week is left as it was. Fictional data only.
import { test, expect } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { nextWeekday } from './support';

needsDatabase(test.skip);
test.setTimeout(120_000);
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

const WEEK = '/s/sidr/director/office/timetables';

test.describe('066 US2: who teaches, where, and cancelling', () => {
  test.beforeEach(async ({ page, browser, baseURL }) => {
    await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
    await page.goto(`${WEEK}?week=${nextWeekday(7, 14)}`);
    const href = await page.locator('.wg-col a.wg-lesson[data-move]').first().getAttribute('href');
    await page.goto(href!);
  });

  test('the teachers are found without hamza or vowels, in their sections', async ({ page }) => {
    await page.getByTestId('choose-teacher').click();
    const window = page.getByTestId('lesson-window');
    await expect(window.locator('[data-part]').first()).toBeVisible();
    const rows = window.locator('[data-q]:visible');
    const all = await rows.count();
    expect(all).toBeGreaterThan(1);
    const name = (await rows.first().locator('.row-primary').innerText()).trim();
    // The same name written bare: no hamza, taa marbuta as haa, with a vowel added.
    const bare = name.replace(/[أإآ]/g, 'ا').replace(/ة/g, 'ه').replace(/^(.)/, '$1َ');
    await window.locator('[data-find]').fill(bare);
    await expect(rows.first()).toContainText(name);
    expect(await rows.count()).toBeLessThan(all);
    await window.locator('[data-find]').fill('لا أحد بهذا الاسم');
    await expect(window.locator('[data-find-none]')).toBeVisible();
  });

  test('a taken room says who is in it and cannot be chosen', async ({ page }) => {
    await page.getByTestId('choose-room').click();
    const window = page.getByTestId('lesson-window');
    const taken = window.getByTestId('taken').first();
    await expect(taken).toBeVisible();
    await expect(taken).toContainText('مشغولة');
    await expect(taken.locator('button')).toHaveCount(0);
    // A free one opens the confirmation.
    await window.getByTestId('choose-roomId').first().click();
    await expect(page.getByTestId('change-confirm')).toBeVisible();
  });

  test('cancelling asks «متى؟»: once through the cancellation window, or every week here', async ({ page }) => {
    await page.getByTestId('choose-cancel').click();
    const confirm = page.getByTestId('change-confirm');
    await expect(confirm.locator('input[name=scope][value=once]')).toBeChecked();
    await expect(confirm.locator('input[name=scope][value=weekly]')).toBeEnabled();
    const button = page.getByTestId('btn-confirm-change');
    const once = await button.innerText();
    await confirm.locator('input[name=scope][value=weekly]').check();
    expect(await button.innerText()).not.toBe(once);
    await confirm.locator('input[name=scope][value=once]').check();
    await button.click();
    await expect(page).toHaveURL(/\/sessions\/[0-9a-f-]+\/cancel\?ret=/);
    await expect(page.getByTestId('btn-confirm-cancel')).toBeVisible();
  });
});
