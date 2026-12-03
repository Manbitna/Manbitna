// Shared matrix of the component visual specs (009 T042, research R8).
// By default two combinations are captured; FULL_MATRIX=1 (the nightly job, T082) runs the whole
// {offered styles} x {light, dark} x {every palette of design/catalog.json} matrix (012: Waha only).
import { readFileSync } from 'node:fs';
import { expect, type Page } from '@playwright/test';

export type Combo = { style: 'waha'; theme: 'light' | 'dark'; palette: string };

const DEFAULT: Combo[] = [
  { style: 'waha', theme: 'light', palette: 'sidr' },
  { style: 'waha', theme: 'dark', palette: 'layl' },
];

/** Every palette id of the catalog (eight at launch), for the nightly matrix. */
function catalogPalettes(): string[] {
  const catalog = JSON.parse(readFileSync('design/catalog.json', 'utf8'));
  return catalog.palettes.map((p: { id: string }) => p.id);
}

function full(): Combo[] {
  const out: Combo[] = [];
  for (const style of ['waha'] as const)
    for (const theme of ['light', 'dark'] as const)
      for (const palette of catalogPalettes()) out.push({ style, theme, palette });
  return out;
}

export const combos: Combo[] = process.env.FULL_MATRIX === '1' ? full() : DEFAULT;

export const url = (group: string, c: Combo) =>
  `/design/components/${group}?palette=${c.palette}&style=${c.style}&theme=${c.theme}`;

/** Opens a group page with a combination and waits until the fonts are ready. */
export async function open(page: Page, group: string, c: Combo) {
  const response = await page.goto(url(group, c));
  expect(response?.status()).toBe(200);
  await page.evaluate(() => document.fonts.ready);
}

/** Pages must not scroll sideways. */
export async function noHorizontalOverflow(page: Page) {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
}
