// Visual and behaviour checks for #15 branding picker (009 T042, branding group).
import { test, expect } from '@playwright/test';
import { looks, open, shot, noHorizontalOverflow } from './matrix-forms';

const PATH = '/design/components/branding';

for (const look of looks) {
  test(`branding page ${look.typeface} ${look.theme} ${look.palette}`, async ({ page }) => {
    await open(page, PATH, look);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(shot('branding', look), { fullPage: true, animations: 'disabled' });
  });
}

test('offers only catalog palettes and typefaces: no free colour or font', async ({ page }) => {
  await page.goto(PATH + '?palette=sidr');
  const form = page.locator('[data-branding-picker]').first();
  await expect(form.locator('input[name="palette"]')).toHaveCount(8);
  await expect(form.locator('input[name="typeface"]')).toHaveCount(2);
  await expect(page.locator('input[type="color"], input[type="file"]')).toHaveCount(0);
});

test('picking a palette previews it instantly, without saving', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto(PATH + '?palette=sidr&theme=light');
  const form = page.locator('[data-branding-picker]').first();
  const button = form.locator('[data-preview] .btn');
  await expect(button).toHaveCSS('background-color', 'rgb(29, 92, 74)');
  await form.locator('.pal', { hasText: 'النور' }).click();
  await expect(button).toHaveCSS('background-color', 'rgb(47, 62, 158)');
  await expect(form.locator('.pv-dot')).toHaveCSS('background-color', 'rgb(227, 113, 88)');
  // The rest of the page keeps the saved look.
  await expect(page.locator('html')).toHaveAttribute('data-palette', 'sidr');
});

test('picking a typeface previews it', async ({ page }) => {
  await page.goto(PATH + '?typeface=readex_pro');
  const form = page.locator('[data-branding-picker]').first();
  const preview = form.locator('[data-preview]');
  await expect(preview).toHaveCSS('font-family', /Readex Pro/);
  await form.locator('.seg-item', { hasText: 'Rubik' }).click();
  await expect(preview).toHaveCSS('font-family', /Rubik/);
});

test('the selected tile has a 2 px ring and tiles are 2 columns on a phone', async ({ page, isMobile }) => {
  await page.goto(PATH + '?palette=layl');
  const tile = page.locator('.pal-input:checked + .pal-tile').first();
  await expect(tile).toHaveCSS('border-top-width', '2px');
  const cols = await page.locator('.brand-grid').first().evaluate((g) => getComputedStyle(g).gridTemplateColumns.split(' ').length);
  expect(cols).toBe(isMobile ? 2 : 4);
});

test('a retired current palette would stay (server rule), here all eight are offered', async ({ page }) => {
  await page.goto(PATH + '?palette=khuzama');
  await expect(page.locator('.pal-input:checked').first()).toHaveValue('khuzama');
});
