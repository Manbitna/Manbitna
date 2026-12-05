// Visual and behaviour checks for #27 mark (009 T042, brand group).
import { test, expect } from '@playwright/test';
import { looks, open, shot, noHorizontalOverflow } from './matrix-forms';
import { light, rgb } from './catalog';

const PATH = '/design/components/brand';

for (const look of looks) {
  test(`brand page ${look.style} ${look.theme} ${look.palette}`, async ({ page }) => {
    await open(page, PATH, look);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(shot('brand', look), { fullPage: true, animations: 'disabled' });
  });
}

const fills = (page: import('@playwright/test').Page, sel: string) =>
  page.locator(sel).first().evaluate((svg) => ({
    book: getComputedStyle(svg.querySelector('.mark-book')!).fill,
    pages: getComputedStyle(svg.querySelector('.mark-pages')!).fill,
  }));

test('inside a school the book is main and the page lines second; the Manbitna mark stays ink', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto(PATH + '?palette=sidr&theme=light');
  expect(await fills(page, '[data-testid="mark-school"] svg')).toEqual({ book: rgb(light('sidr').main), pages: rgb(light('sidr').second) });
  expect(await fills(page, '[data-testid="mark-manbitna"] svg')).toEqual({ book: 'rgb(18, 20, 23)', pages: 'rgb(18, 20, 23)' });
});

test('outside a school the book is ink and the page lines the style\'s sand', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto(PATH + '?theme=light');
  const root = (n: string) => page.evaluate((v) => getComputedStyle(document.documentElement).getPropertyValue(v).trim(), n);
  expect(await fills(page, '[data-testid="mark-school"] svg')).toEqual({ book: rgb(await root('--mb-ink')), pages: rgb(await root('--mb-second')) });
});

test('below 24 px the icon is drawn in one colour', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto(PATH + '?palette=nour&theme=light');
  const sizes = page.locator('[data-testid="mark-sizes"] svg');
  const small = await sizes.nth(0).evaluate((s) => [getComputedStyle(s.querySelector('.mark-book')!).fill, getComputedStyle(s.querySelector('.mark-pages')!).fill]);
  expect(small[0]).toBe(small[1]);
  const big = await sizes.nth(5).evaluate((s) => [getComputedStyle(s.querySelector('.mark-book')!).fill, getComputedStyle(s.querySelector('.mark-pages')!).fill]);
  expect(big[0]).not.toBe(big[1]);
});

test('the Arabic lockup puts the icon at the right, the Latin one at the left, never stacked', async ({ page }) => {
  await page.goto(PATH);
  for (const [id, iconIsLeft] of [['lockup-ar', false], ['lockup-lat', true]] as const) {
    const lockup = page.locator(`[data-testid="${id}"] .lockup`);
    const icon = (await lockup.locator('.lockup-icon').boundingBox())!;
    const text = (await lockup.locator('.lockup-text').boundingBox())!;
    expect(icon.x < text.x, id).toBe(iconIsLeft);
    expect(Math.abs(icon.y + icon.height / 2 - (text.y + text.height / 2)), id).toBeLessThan(icon.height / 2);
  }
});

test('the Arabic lockup carries its vowel marks', async ({ page }) => {
  await page.goto(PATH);
  await expect(page.locator('[data-testid="lockup-ar"] .lockup-text')).toHaveText('مَنبِتنا');
});

test('the school logo is contained in a square', async ({ page }) => {
  await page.goto(PATH);
  const logo = page.locator('[data-testid="mark-logo"] img');
  await expect(logo).toHaveCSS('object-fit', 'contain');
  const box = (await logo.boundingBox())!;
  expect(box.width).toBe(box.height);
});
