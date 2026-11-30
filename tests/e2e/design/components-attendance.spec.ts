// Visual and behaviour spec of the attendance control (009 T049, #14; part of T042 and T067).
import { test, expect, type Page } from '@playwright/test';
import { combos, open, noHorizontalOverflow } from './components-matrix';

for (const c of combos) {
  test(`attendance ${c.typeface} ${c.theme} ${c.palette}`, async ({ page }) => {
    await open(page, 'attendance', c);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(`attendance-${c.typeface}-${c.theme}-${c.palette}.png`, { fullPage: true });
  });
}

const row = (page: Page, i: number) => page.locator('.att').nth(i);

test('radios set a mark with one tap and clear it with a second tap', async ({ page }) => {
  await open(page, 'attendance', combos[0]);
  const first = row(page, 0);
  await expect(first.locator('input:checked')).toHaveCount(0);
  await expect(first.locator('.att-ind-unmarked')).toBeVisible();
  await first.locator('.att-seg[data-status="absent"]').click();
  await expect(first.locator('input[value="absent"]')).toBeChecked();
  await expect(first.locator('.att-ind-absent')).toBeVisible();
  await expect(first.locator('.att-ind-unmarked')).toBeHidden();
  // Another mark replaces it.
  await first.locator('.att-seg[data-status="late"]').click();
  await expect(first.locator('input:checked')).toHaveCount(1);
  await expect(first.locator('input[value="late"]')).toBeChecked();
  // Tapping the selected mark again clears it.
  await first.locator('.att-seg[data-status="late"]').click();
  await expect(first.locator('input:checked')).toHaveCount(0);
  await expect(first.locator('.att-ind-unmarked')).toBeVisible();
});

test('every segment shows its shape and its word; the group has an accessible name', async ({ page }) => {
  await open(page, 'attendance', combos[0]);
  for (const r of await page.locator('.att').all()) {
    await expect(r.locator('.att-seg')).toHaveCount(4);
    for (const seg of await r.locator('.att-seg').all()) {
      await expect(seg.locator('svg use')).toHaveCount(1);
      expect(((await seg.locator('.att-word').textContent()) ?? '').trim().length).toBeGreaterThan(0);
    }
  }
  await expect(page.getByRole('group', { name: 'يوسف حداد، الحضور: غائب' })).toBeVisible();
});

test('a selected segment uses the on-status colour for text, dark in dark mode', async ({ page }) => {
  for (const [theme, expected] of [['light', 'rgb(255, 255, 255)'], ['dark', 'rgb(14, 16, 18)']] as const) {
    await open(page, 'attendance', { ...combos[0], theme });
    const sel = page.locator('.att-seg:has(input[value="absent"]:checked)');
    await expect(sel).toHaveCount(1);
    expect(await sel.evaluate((e) => getComputedStyle(e).color)).toBe(expected);
  }
});

test('a disabled register cannot be changed but keeps its mark visible', async ({ page }) => {
  await open(page, 'attendance', combos[0]);
  const closed = row(page, 5);
  await expect(closed).toHaveAttribute('disabled', '');
  await expect(closed.locator('input[value="present"]')).toBeChecked();
  await closed.locator('.att-seg[data-status="absent"]').click({ force: true });
  await expect(closed.locator('input[value="present"]')).toBeChecked();
});

test('"الباقون حاضرون" marks only unmarked open rows and can be undone from the toast', async ({ page }) => {
  await open(page, 'attendance', combos[0]);
  await page.getByRole('button', { name: 'الباقون حاضرون' }).click();
  await expect(row(page, 0).locator('input[value="present"]')).toBeChecked();
  await expect(row(page, 2).locator('input[value="absent"]')).toBeChecked();
  await expect(row(page, 6).locator('input:checked')).toHaveCount(0); // disabled row untouched
  const toast = page.locator('#mb-toasts .toast');
  await expect(toast).toContainText('سُجّل الباقون حاضرين');
  await toast.getByRole('button', { name: 'تراجع' }).click();
  await expect(row(page, 0).locator('input:checked')).toHaveCount(0);
  await expect(row(page, 2).locator('input[value="absent"]')).toBeChecked();
  await expect(toast).toHaveCount(0);
});
