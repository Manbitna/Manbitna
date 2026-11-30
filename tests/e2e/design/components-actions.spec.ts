// Visual and behaviour checks for #1 button, #2 icon button, #3 link (009 T042, actions group).
import { test, expect } from '@playwright/test';
import { looks, open, shot, noHorizontalOverflow } from './matrix-forms';

const PATH = '/design/components/actions';

for (const look of looks) {
  test(`actions page ${look.typeface} ${look.theme} ${look.palette}`, async ({ page }) => {
    await open(page, PATH, look);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(shot('actions', look), { fullPage: true, animations: 'disabled' });
  });
}

test('a disabled button cannot be clicked', async ({ page }) => {
  await page.goto(PATH);
  await page.evaluate(() => {
    (window as any).__clicks = 0;
    document.addEventListener('click', (e) => {
      if ((e.target as Element).closest('.btn')) (window as any).__clicks++;
    });
  });
  const disabled = page.locator('.btn:disabled').first();
  await expect(disabled).toBeDisabled();
  await expect(disabled.click({ timeout: 800 })).rejects.toThrow();
  expect(await page.evaluate(() => (window as any).__clicks)).toBe(0);
});

test('aria-disabled and loading buttons stay put but ignore activation', async ({ page }) => {
  await page.goto(PATH);
  await page.evaluate(() => {
    (window as any).__hits = 0;
    document.querySelectorAll('.btn').forEach((b) => b.addEventListener('click', () => (window as any).__hits++));
  });
  const soft = page.locator('.btn[aria-disabled="true"]').first();
  await soft.focus();
  await expect(soft).toBeFocused();
  await soft.click({ force: true });
  const busy = page.locator('.btn[aria-busy="true"]').first();
  await expect(busy).toHaveAttribute('aria-busy', 'true');
  await expect(busy.locator('.btn-label')).toBeVisible();
  await busy.click({ force: true });
  expect(await page.evaluate(() => (window as any).__hits)).toBe(0);
});

test('the mirrored back and send icons are flipped, check and clock are not', async ({ page }) => {
  await page.goto(PATH);
  const transform = (name: string) =>
    page.locator(`.icon-btn svg:has(use[href="#i-${name}"])`).first().evaluate((e) => getComputedStyle(e).transform);
  expect(await transform('arrow-left')).toBe('matrix(-1, 0, 0, 1, 0, 0)');
  expect(await transform('send')).toBe('matrix(-1, 0, 0, 1, 0, 0)');
  expect(await transform('check')).toBe('none');
  expect(await transform('clock')).toBe('none');
});

test('targets are at least 44 px', async ({ page }) => {
  await page.goto(PATH);
  for (const loc of [page.locator('.btn').first(), page.locator('.icon-btn').first()]) {
    const box = (await loc.boundingBox())!;
    expect(box.width).toBeGreaterThanOrEqual(44);
    expect(box.height).toBeGreaterThanOrEqual(44);
  }
});

test('icon buttons have an accessible name and a hidden icon', async ({ page }) => {
  await page.goto(PATH);
  const buttons = page.locator('.icon-btn');
  const n = await buttons.count();
  expect(n).toBeGreaterThan(8);
  for (let i = 0; i < n; i++) {
    expect(await buttons.nth(i).getAttribute('aria-label')).toBeTruthy();
    await expect(buttons.nth(i).locator('svg')).toHaveAttribute('aria-hidden', 'true');
  }
});
