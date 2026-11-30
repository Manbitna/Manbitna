// Visual and behaviour checks for #10-#13 (009 T042, choices group).
import { test, expect } from '@playwright/test';
import { looks, open, shot, noHorizontalOverflow } from './matrix-forms';

const PATH = '/design/components/choices';

for (const look of looks) {
  test(`choices page ${look.typeface} ${look.theme} ${look.palette}`, async ({ page }) => {
    await open(page, PATH, look);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(shot('choices', look), { fullPage: true, animations: 'disabled' });
  });
}

test('the whole checkbox row is the target', async ({ page }) => {
  await page.goto(PATH);
  const row = page.locator('.check:has(input[name="cb_off"])');
  const label = row.locator('.check-label');
  await label.click();
  await expect(row.locator('input')).toBeChecked();
  const box = (await row.boundingBox())!;
  expect(box.height).toBeGreaterThanOrEqual(44);
});

test('the indeterminate checkbox is mixed for assistive technology', async ({ page }) => {
  await page.goto(PATH);
  expect(await page.locator('input[name="cb_mixed"]').evaluate((i: HTMLInputElement) => i.indeterminate)).toBe(true);
});

test('radios in a group are exclusive and named by their legend', async ({ page }) => {
  await page.goto(PATH);
  const group = page.getByRole('radiogroup', { name: 'الجهة المسدِّدة' }).first();
  await group.getByLabel('الأم').check();
  await expect(group.getByLabel('الأب')).not.toBeChecked();
  await expect(group.getByLabel('غير متاح')).toBeDisabled();
});

test('the switch is a switch, and on puts the thumb at the end (left in Arabic)', async ({ page }) => {
  await page.goto(PATH);
  const on = page.getByRole('switch', { name: 'الإشعارات الفورية' }).first();
  const off = page.locator('input[name="sw_off"]');
  await expect(on).toBeChecked();
  const thumbLeft = (loc: typeof on) =>
    loc.evaluate((el) => {
      const r = el.getBoundingClientRect();
      const pseudo = getComputedStyle(el, '::before');
      return { track: r.left, right: r.right, start: parseFloat(pseudo.insetInlineStart || '0'), left: parseFloat(pseudo.left) };
    });
  const a = await thumbLeft(on);
  const b = await thumbLeft(off);
  // In RTL the "off" thumb sits near the right edge (large left offset), "on" near the left edge.
  expect(a.left).toBeLessThan(b.left);
});

test('the segmented control selects one and is a radiogroup', async ({ page }) => {
  await page.goto(PATH);
  const seg = page.getByRole('radiogroup', { name: 'طريقة العرض' }).first();
  await seg.locator('.seg-item').nth(2).click();
  await expect(seg.getByLabel('الشهر')).toBeChecked();
  await expect(seg.getByLabel('الأسبوع')).not.toBeChecked();
  const box = (await seg.locator('.seg-text').first().boundingBox())!;
  expect(box.height).toBeGreaterThanOrEqual(44);
});
