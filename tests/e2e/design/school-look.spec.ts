// A school's palette and typeface drive every control; outside a school everything is ink
// (009 T031, quickstart D3, D4). Light theme is forced so the expected values are the light ones.
import { test, expect, type Page } from '@playwright/test';

const probe = (page: Page) =>
  page.evaluate(() => {
    const css = (sel: string, prop: string) => {
      const el = document.querySelector(sel)!;
      return getComputedStyle(el).getPropertyValue(prop).trim();
    };
    return {
      button: css('[data-testid="primary-button"] .btn', 'background-color'),
      ink: css('[data-testid="ink-button"] .btn', 'background-color'),
      tab: css('[data-testid="tab-selected"]', 'border-bottom-color'),
      dot: css('[data-testid="unread-dot"]', 'background-color'),
      book: css('[data-testid="school-mark"] .mark-book', 'fill'),
      pages: css('[data-testid="school-mark"] .mark-pages', 'fill'),
      link: css('[data-testid="school-link"]', 'color'),
      font: css('[data-testid="primary-button"] .btn', 'font-family'),
    };
  });

test.beforeEach(async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light', reducedMotion: 'reduce' });
});

test('sidr + Readex Pro: its own colours and typeface', async ({ page }) => {
  await page.goto('/design/school?palette=sidr&typeface=readex_pro&theme=light');
  const p = await probe(page);
  expect(p.button).toBe('rgb(29, 92, 74)'); // main #1D5C4A
  expect(p.tab).toBe('rgb(29, 92, 74)');
  expect(p.book).toBe('rgb(29, 92, 74)');
  expect(p.pages).toBe('rgb(201, 162, 39)'); // second #C9A227
  expect(p.dot).toBe('rgb(179, 142, 20)'); // second_ui #B38E14
  expect(p.link).toBe('rgb(29, 92, 74)');
  expect(p.font).toContain('Readex Pro');
  expect(p.font).not.toContain('Rubik');
});

test('nour + Rubik shows only its own look', async ({ page }) => {
  await page.goto('/design/school?palette=nour&typeface=rubik&theme=light');
  const p = await probe(page);
  expect(p.button).toBe('rgb(47, 62, 158)'); // main #2F3E9E
  expect(p.tab).toBe('rgb(47, 62, 158)');
  expect(p.book).toBe('rgb(47, 62, 158)');
  expect(p.pages).toBe('rgb(232, 118, 92)'); // second #E8765C
  expect(p.dot).toBe('rgb(227, 113, 88)'); // second_ui #E37158
  expect(p.font).toContain('Rubik');
  expect(p.font).not.toContain('Readex Pro');
  // Nothing of sidr is left on the page.
  expect(JSON.stringify(p)).not.toContain('rgb(29, 92, 74)');
});

test('outside a school every action, mark and dot is ink', async ({ page }) => {
  await page.goto('/design/school?theme=light');
  await expect(page.locator('html')).not.toHaveAttribute('data-palette', /.+/);
  const p = await probe(page);
  const ink = 'rgb(18, 20, 23)'; // #121417
  for (const k of ['button', 'ink', 'tab', 'dot', 'book', 'pages', 'link'] as const) {
    expect(p[k], k).toBe(ink);
  }
});

test('the ink button stays ink inside a school', async ({ page }) => {
  await page.goto('/design/school?palette=nour&theme=light');
  expect((await probe(page)).ink).toBe('rgb(18, 20, 23)');
});

test('dark mode uses the palette dark main (layl)', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto('/design/school?palette=layl&theme=dark');
  expect((await probe(page)).button).toBe('rgb(81, 96, 125)'); // dark main #51607D
});
