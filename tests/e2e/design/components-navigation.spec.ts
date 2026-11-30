// Visual and behaviour spec of the navigation group (009 T037, T050; part of T042).
import { test, expect } from '@playwright/test';
import { combos, open, noHorizontalOverflow } from './components-matrix';

for (const c of combos) {
  test(`navigation ${c.typeface} ${c.theme} ${c.palette}`, async ({ page }) => {
    await open(page, 'navigation', c);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(`navigation-${c.typeface}-${c.theme}-${c.palette}.png`, { fullPage: true });
  });
}

test('the context switcher opens as a dialog, closes on Escape and returns focus to its trigger', async ({ page }) => {
  await open(page, 'navigation', combos[0]);
  const trigger = page.getByRole('button', { name: 'فتح تبديل الحساب' });
  await trigger.focus();
  await trigger.click();
  const dlg = page.locator('#switcher');
  await expect(dlg).toBeVisible();
  await expect(dlg.locator('[aria-current="true"]')).toHaveCount(1);
  await expect(dlg.getByRole('link')).toHaveCount(5);
  await page.keyboard.press('Escape');
  await expect(dlg).toBeHidden();
  await expect(trigger).toBeFocused();
});

test('the school header trigger opens the switcher and has an accessible name', async ({ page }) => {
  await open(page, 'navigation', combos[0]);
  await page.getByRole('button', { name: 'تبديل الحساب' }).first().click();
  await expect(page.locator('#switcher')).toBeVisible();
});

test('tabs: one selected tab, a single line that scrolls sideways', async ({ page }) => {
  await open(page, 'navigation', combos[0]);
  const tabs = page.getByRole('tablist', { name: 'أبناء ولي الأمر' });
  await expect(tabs.getByRole('tab', { selected: true })).toHaveCount(1);
  const heights = await tabs.locator('.tab').evaluateAll((els) => els.map((e) => e.getBoundingClientRect().height));
  expect(new Set(heights.map(Math.round)).size).toBe(1);
  expect(heights[0]).toBeGreaterThanOrEqual(44);
});

test('the bottom bar and the side navigation switch at 600 px outside the reference frames', async ({ page }) => {
  await open(page, 'navigation', combos[0]);
  // The reference forces both visible; check the component's own rule through unframed copies.
  const shown = await page.evaluate(() => {
    const bar = document.querySelector('.bottom-bar')!.cloneNode(true) as HTMLElement;
    const side = document.querySelector('.side-nav')!.cloneNode(true) as HTMLElement;
    document.body.append(bar, side);
    return { bar: getComputedStyle(bar).display, side: getComputedStyle(side).display, w: innerWidth };
  });
  if (shown.w < 600) {
    expect(shown.bar).toBe('flex');
    expect(shown.side).toBe('none');
  } else {
    expect(shown.bar).toBe('none');
    expect(shown.side).toBe('flex');
  }
});

test('the bottom bar announces its badge with the item and marks the current page', async ({ page }) => {
  await open(page, 'navigation', combos[0]);
  const bar = page.getByRole('navigation', { name: 'التنقل', exact: true });
  await expect(bar.getByRole('link', { name: 'الرسائل، 3 غير مقروءة' })).toHaveAttribute('aria-current', 'page');
  await expect(bar.getByRole('link')).toHaveCount(5);
});

test('the back icon of the page header is mirrored in right-to-left', async ({ page }) => {
  await open(page, 'navigation', combos[0]);
  const icon = page.getByRole('link', { name: 'رجوع' }).first().locator('svg');
  expect(await icon.evaluate((e) => getComputedStyle(e).transform)).toBe('matrix(-1, 0, 0, 1, 0, 0)');
});
