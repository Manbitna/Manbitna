// A school's palette and style drive every control; outside a school actions and marks are ink and
// the accent is the style's sand (012 research R5)
// (009 T031, quickstart D3, D4). Light theme is forced so the expected values are the light ones.
import { test, expect, type Page } from '@playwright/test';
import { dark, light, rgb } from './catalog';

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

test('sidr + Waha: its own colours and the style\'s face', async ({ page }) => {
  await page.goto('/design/school?palette=sidr&style=waha&theme=light');
  const p = await probe(page);
  const sidr = light('sidr');
  expect(p.button).toBe(rgb(sidr.main));
  expect(p.tab).toBe(rgb(sidr.main));
  expect(p.book).toBe(rgb(sidr.main));
  expect(p.pages).toBe(rgb(sidr.second));
  expect(p.dot).toBe(rgb(sidr.second_ui));
  expect(p.link).toBe(rgb(sidr.main));
  expect(p.font).toContain('IBM Plex Sans Arabic');
});

test('nour shows only its own look', async ({ page }) => {
  await page.goto('/design/school?palette=nour&theme=light');
  const p = await probe(page);
  const nour = light('nour');
  expect(p.button).toBe(rgb(nour.main));
  expect(p.tab).toBe(rgb(nour.main));
  expect(p.book).toBe(rgb(nour.main));
  expect(p.pages).toBe(rgb(nour.second));
  expect(p.dot).toBe(rgb(nour.second_ui));
  expect(p.font).toContain('IBM Plex Sans Arabic');
  // Nothing of sidr is left on the page.
  expect(JSON.stringify(p)).not.toContain(rgb(light('sidr').main));
});

const rootToken = (page: Page, name: string) =>
  page.evaluate((n) => getComputedStyle(document.documentElement).getPropertyValue(n).trim(), name);

test('outside a school every action and mark is ink; the accent is the style\'s sand', async ({ page }) => {
  await page.goto('/design/school?theme=light');
  await expect(page.locator('html')).not.toHaveAttribute('data-palette', /.+/);
  const p = await probe(page);
  const ink = rgb(await rootToken(page, '--mb-ink'));
  for (const k of ['button', 'ink', 'tab', 'book', 'link'] as const) {
    expect(p[k], k).toBe(ink);
  }
  expect(p.pages).toBe(rgb(await rootToken(page, '--mb-second')));
  expect(p.dot).toBe(rgb(await rootToken(page, '--mb-second-ui')));
});

test('the ink button stays ink inside a school', async ({ page }) => {
  await page.goto('/design/school?palette=nour&theme=light');
  expect((await probe(page)).ink).toBe(rgb(await rootToken(page, '--mb-ink')));
});

test('dark mode uses the palette dark main (layl)', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto('/design/school?palette=layl&theme=dark');
  expect((await probe(page)).button).toBe(rgb(dark('layl', 'main')));
});
