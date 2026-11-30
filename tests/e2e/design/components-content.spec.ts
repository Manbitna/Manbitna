// Visual and behaviour spec of the content group (009 T039, T051; part of T042 and T067).
import { test, expect } from '@playwright/test';
import { combos, open, noHorizontalOverflow } from './components-matrix';

for (const c of combos) {
  test(`content ${c.typeface} ${c.theme} ${c.palette}`, async ({ page }) => {
    await open(page, 'content', c);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(`content-${c.typeface}-${c.theme}-${c.palette}.png`, { fullPage: true });
  });
}

test('status chips carry a shape and a word, so greyscale still tells them apart', async ({ page }) => {
  await open(page, 'content', combos[0]);
  const chips = page.locator('[data-demo="chips"] .chip');
  expect(await chips.count()).toBeGreaterThanOrEqual(5);
  for (const chip of await chips.all()) {
    expect(((await chip.textContent()) ?? '').trim().length).toBeGreaterThan(0);
    if ((await chip.getAttribute('data-kind')) !== 'neutral') await expect(chip.locator('svg use')).toHaveCount(1);
  }
  const shapes = await page
    .locator('[data-demo="chips"] .chip:not([data-kind="neutral"]) use')
    .evaluateAll((u) => u.map((e) => e.getAttribute('href')));
  expect(new Set(shapes).size).toBe(5);
});

test('the data table is a table from 600 px and a list below it', async ({ page }) => {
  await open(page, 'content', combos[0]);
  const table = page.locator('[data-demo="table"] .table');
  const list = page.locator('[data-demo="table"] .table-list');
  await page.setViewportSize({ width: 1024, height: 800 });
  await expect(table).toBeVisible();
  await expect(list).toBeHidden();
  await page.setViewportSize({ width: 599, height: 800 });
  await expect(table).toBeHidden();
  await expect(list).toBeVisible();
  await expect(list.locator('.row')).toHaveCount(6);
});

test('table: aria-sort on sortable headers, sticky header, end-aligned tabular numbers', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 800 });
  await open(page, 'content', combos[0]);
  await expect(page.locator('th[aria-sort="ascending"]')).toHaveCount(1);
  await expect(page.locator('th[aria-sort="none"]')).toHaveCount(3);
  const th = page.locator('.table th').first();
  expect(await th.evaluate((e) => getComputedStyle(e).position)).toBe('sticky');
  const num = page.locator('.table td.is-num').first();
  expect(await num.evaluate((e) => getComputedStyle(e).textAlign)).toBe('end');
  expect(await page.locator('.table').evaluate((e) => getComputedStyle(e).fontVariantNumeric)).toContain('tabular-nums');
});

test('IDs and phone numbers are left-to-right isolates; the empty table shows an empty state', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 800 });
  await open(page, 'content', combos[0]);
  await expect(page.locator('[data-demo="details"] bdi.ltr').first()).toHaveCSS('direction', 'ltr');
  await expect(page.locator('[data-demo="table-empty"] .empty')).toContainText('لا تلاميذ في هذا الفوج');
});

test('count badges: number, 99+ and dot', async ({ page }) => {
  await open(page, 'content', combos[0]);
  const b = page.locator('[data-demo="badges"] .badge');
  await expect(b).toHaveCount(4);
  await expect(b.nth(2)).toHaveText('99+');
  await expect(b.nth(3)).toHaveAttribute('data-dot', 'true');
});
