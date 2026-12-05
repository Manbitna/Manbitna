// The style reference page /design/style (012 T017, T018): the Waha foundation as on a screen.
import { test, expect } from '@playwright/test';
import { combos, noHorizontalOverflow } from './components-matrix';
import { withSwitches } from './pages';

for (const c of combos) {
  test(`style page ${c.style} ${c.theme} ${c.palette}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: c.theme, reducedMotion: 'reduce' });
    const response = await page.goto(withSwitches('/design/style', c));
    expect(response?.status()).toBe(200);
    await page.evaluate(() => document.fonts.ready);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(`style-${c.style}-${c.theme}-${c.palette}.png`, { fullPage: true });
  });
}

test('the header band draws the lattice in the palette accent, through the tile mask', async ({ page }) => {
  await page.goto('/design/style?palette=sidr&theme=light');
  const look = await page.evaluate(() => {
    const before = getComputedStyle(document.querySelector('.band.lattice')!, '::before');
    const root = getComputedStyle(document.documentElement);
    return {
      fill: before.backgroundColor,
      accent: root.getPropertyValue('--mb-second').trim(),
      opacity: before.opacity,
      mask: before.maskImage,
    };
  });
  const hex = look.accent.replace('#', '');
  const rgb = [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16));
  expect(look.fill).toBe(`rgb(${rgb.join(', ')})`);
  expect(Number(look.opacity)).toBeGreaterThan(0);
  expect(look.mask).toContain('/img/lattice.svg');
  const tile = await page.request.get('/img/lattice.svg');
  expect(tile.status()).toBe(200);
});

test('register rows keep the offline register contract and show four labelled marks', async ({ page }) => {
  await page.goto('/design/style');
  const rows = page.locator('[data-demo="register"] [data-student-row]');
  await expect(rows).toHaveCount(5);
  for (const row of await rows.all()) {
    const id = await row.getAttribute('data-student-id');
    const radios = row.locator(`input[type="radio"][name="mark_${id}"]`);
    await expect(radios).toHaveCount(4);
    const marks = row.locator('.att-reg-radio');
    for (const m of await marks.all()) {
      await expect(m.locator('svg use')).toHaveCount(1);
      expect(((await m.textContent()) ?? '').trim().length).toBeGreaterThan(0);
      const box = (await m.boundingBox())!;
      expect(box.height).toBeGreaterThanOrEqual(44);
    }
  }
  // One unmarked row, and one row in each of the four states.
  const checked = await page
    .locator('[data-demo="register"] input:checked')
    .evaluateAll((els) => els.map((e) => (e as HTMLInputElement).value).sort());
  expect(checked).toEqual(['absent', 'excused', 'late', 'present']);
});

test('summary numbers use the heading face; buttons come filled, outlined and tinted', async ({ page }) => {
  await page.goto('/design/style?palette=sidr&theme=light');
  await expect(page.locator('[data-demo="stats"] .stat')).toHaveCount(4);
  const face = await page.locator('.stat-value').first().evaluate((e) => getComputedStyle(e).fontFamily);
  expect(face).toContain('Noto Kufi Arabic');
  const btn = (v: string) =>
    page.locator(`[data-demo="buttons"] .btn[data-variant="${v}"]`).first().evaluate((e) => {
      const s = getComputedStyle(e);
      return { bg: s.backgroundColor, border: s.borderTopColor };
    });
  const primary = await btn('primary');
  const secondary = await btn('secondary');
  const tinted = await btn('tinted');
  expect(new Set([primary.bg, secondary.bg, tinted.bg]).size).toBe(3);
  expect(secondary.border).not.toBe('rgba(0, 0, 0, 0)');
});
