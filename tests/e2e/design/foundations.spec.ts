// Smoke test of the /design foundation pages (009 T027, T028).
import { test, expect } from '@playwright/test';

for (const page of ['/design', '/design/colours', '/design/type', '/design/space', '/design/icons']) {
  test(`${page} renders Arabic right to left`, async ({ page: p }) => {
    const response = await p.goto(page);
    expect(response?.status()).toBe(200);
    await expect(p.locator('html')).toHaveAttribute('lang', 'ar');
    await expect(p.locator('html')).toHaveAttribute('dir', 'rtl');
    const overflow = await p.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    expect(overflow).toBeLessThanOrEqual(0);
  });
}

test('palette, typeface and theme switches reach the root element', async ({ page }) => {
  await page.goto('/design/colours?palette=layl&typeface=rubik&theme=dark');
  const html = page.locator('html');
  await expect(html).toHaveAttribute('data-palette', 'layl');
  await expect(html).toHaveAttribute('data-typeface', 'rubik');
  await expect(html).toHaveAttribute('data-theme', 'dark');
});
