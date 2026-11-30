// Shared by the visual specs of the brand, actions, inputs, choices, date and branding groups
// (009 T042, my part). By default two looks are photographed in both Playwright projects:
// readex_pro + light + sidr, and rubik + dark + layl. FULL_MATRIX=1 (the nightly job, T082)
// runs the whole matrix: both typefaces x light/dark x sidr, layl, khuzama.
import { expect, type Page } from '@playwright/test';

export type Look = { typeface: 'readex_pro' | 'rubik'; theme: 'light' | 'dark'; palette: string };

export const looks: Look[] =
  process.env.FULL_MATRIX === '1'
    ? (['readex_pro', 'rubik'] as const).flatMap((typeface) =>
        (['light', 'dark'] as const).flatMap((theme) =>
          ['sidr', 'layl', 'khuzama'].map((palette) => ({ typeface, theme, palette })),
        ),
      )
    : [
        { typeface: 'readex_pro', theme: 'light', palette: 'sidr' },
        { typeface: 'rubik', theme: 'dark', palette: 'layl' },
      ];

export const url = (path: string, l: Look) =>
  `${path}?palette=${l.palette}&typeface=${l.typeface}&theme=${l.theme}`;

/** Opens a /design page for a look and waits for fonts and the islands to settle. */
export async function open(page: Page, path: string, l: Look) {
  await page.emulateMedia({ colorScheme: l.theme, reducedMotion: 'reduce' });
  const res = await page.goto(url(path, l));
  expect(res?.status()).toBe(200);
  await page.evaluate(() => document.fonts.ready);
  await page.evaluate(() => Promise.all([...document.fonts].map((f) => f.load().catch(() => null))));
}

export const shot = (group: string, l: Look) => `${group}-${l.typeface}-${l.theme}-${l.palette}.png`;

/** The page does not scroll sideways (a layout check at phone and desktop widths). */
export async function noHorizontalOverflow(page: Page) {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
}
