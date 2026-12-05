// Dark mode that keeps the school's identity, and the person's own choice (feature 009 T070, US4,
// FR-019, research R7; quickstart D11).
//
// The signed-in tests invite a person of their own (the account's appearance is one per account, and
// the desktop and phone projects share a database) and read the design tokens the page really uses.
// They run against the devserver with a fresh seeded database; without DATABASE_URL_OWNER they skip
// (MANBITNA_REQUIRE_DB=1 makes that a failure). The `layl` check needs no database.
import { test, expect, type Page } from '@playwright/test';
import { DIRECTOR, inviteAndAccept, haveDb, sessionCookies } from '../auth/support';
import { dark, light, neutrals, rgb } from './catalog';

if (!haveDb && process.env.MANBITNA_REQUIRE_DB === '1') {
  throw new Error('DATABASE_URL_OWNER is not set, and MANBITNA_REQUIRE_DB=1 makes a missing database a failure');
}

// The values of design/catalog.json (data-model.md "Palette", Waha neutrals) and tokens.css.
const LIGHT = { bg: neutrals('waha', 'light').bg.toUpperCase(), sidrMain: light('sidr').main.toUpperCase() };
const DARK = { bg: neutrals('waha', 'dark').bg.toUpperCase(), sidrMain: dark('sidr', 'main').toUpperCase() };

const token = (page: Page, name: string) =>
  page.evaluate((n) => getComputedStyle(document.documentElement).getPropertyValue(n).trim().toUpperCase(), name);

async function tokens(page: Page) {
  return { bg: await token(page, '--mb-bg'), main: await token(page, '--mb-main') };
}

/** WCAG relative luminance contrast of two #RRGGBB colours. */
function contrast(a: string, b: string): number {
  const lum = (hex: string) => {
    const [r, g, bl] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

async function saveAppearance(page: Page, label: string) {
  await page.goto('/account');
  await page.getByRole('radio', { name: label }).check();
  await page.getByRole('button', { name: 'حفظ' }).click();
  await expect(page.locator('.banner')).toContainText('تم حفظ التفضيلات');
}

test.describe('the account appearance', () => {
  test.skip(!haveDb, 'needs DATABASE_URL_OWNER (a throwaway PostgreSQL server)');

  test('device dark and account system: dark tokens and the palette dark main; account light: light tokens; dark on a light device: dark', async ({
    browser,
    baseURL,
  }, info) => {
    const stamp = `${info.project.name}${Date.now()}`;
    const director = await sessionCookies(browser, baseURL!, DIRECTOR);
    const person = await inviteAndAccept(browser, baseURL!, director, stamp, ['teacher'], info.project.use);
    const page = person.page;

    // The account follows the device (the default), and the device is dark.
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.goto('/s/sidr/teacher/');
    await expect(page.locator('html')).not.toHaveAttribute('data-theme', /.+/);
    await expect(page.locator('html')).toHaveAttribute('data-palette', 'sidr');
    expect(await tokens(page)).toEqual({ bg: DARK.bg, main: DARK.sidrMain });

    // The person chooses light: light tokens apply even though the device is dark.
    await saveAppearance(page, 'فاتح');
    await page.locator('.banner-close').click();
    await expect(page.locator('.banner')).toHaveCount(0);
    await page.locator('[commandfor="sign-out-all"]').click();
    await expect(page.locator('#sign-out-all')).toBeVisible();
    await page.locator('#sign-out-all [formmethod="dialog"]').click();
    await expect(page.locator('#sign-out-all')).not.toBeVisible();
    await page.goto('/s/sidr/teacher/');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
    expect(await tokens(page)).toEqual({ bg: LIGHT.bg, main: LIGHT.sidrMain });
    // The account page itself wears the choice too, and the radio shows it.
    await page.goto('/account');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
    await expect(page.getByRole('radio', { name: 'فاتح' })).toBeChecked();

    // Dark on a light device.
    await page.emulateMedia({ colorScheme: 'light' });
    await saveAppearance(page, 'داكن');
    await page.goto('/s/sidr/teacher/');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    expect(await tokens(page)).toEqual({ bg: DARK.bg, main: DARK.sidrMain });

    // Back to the device: a light device is light again, with no data-theme at all.
    await saveAppearance(page, 'حسب الجهاز');
    await page.goto('/s/sidr/teacher/');
    await expect(page.locator('html')).not.toHaveAttribute('data-theme', /.+/);
    expect(await tokens(page)).toEqual({ bg: LIGHT.bg, main: LIGHT.sidrMain });

    // Printing is always light (research R7) and on white paper, not the Waha ground (012 M0).
    await page.emulateMedia({ colorScheme: 'dark', media: 'print' });
    expect((await tokens(page)).bg).toBe('#FFFFFF');
    await person.context.close();
  });

  test('the choice is the person’s own: another person of the same school still follows the device', async ({
    browser,
    baseURL,
  }, info) => {
    const stamp = `${info.project.name}${Date.now()}b`;
    const director = await sessionCookies(browser, baseURL!, DIRECTOR);
    const dark = await inviteAndAccept(browser, baseURL!, director, stamp, ['teacher'], info.project.use);
    await saveAppearance(dark.page, 'داكن');
    const plain = await inviteAndAccept(browser, baseURL!, director, `${stamp}c`, ['teacher'], info.project.use);
    await plain.page.emulateMedia({ colorScheme: 'light' });
    await plain.page.goto('/s/sidr/teacher/');
    await expect(plain.page.locator('html')).not.toHaveAttribute('data-theme', /.+/);
    await dark.page.goto('/s/sidr/teacher/');
    await expect(dark.page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await dark.context.close();
    await plain.context.close();
  });
});

test('layl in dark mode: the main colour stands out from the page and holds white text', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' });
  await page.goto('/design/school?palette=layl&style=waha&theme=dark');
  const main = await token(page, '--mb-main');
  const bg = await token(page, '--mb-bg');
  const onMain = await token(page, '--mb-on-main');
  expect(main).toBe(dark('layl', 'main').toUpperCase()); // derived Palette.dark.main
  expect(contrast(main, bg), 'main against the dark page, at least 3:1').toBeGreaterThanOrEqual(3);
  expect(contrast(onMain, main), 'white text on the main colour, at least 4.5:1').toBeGreaterThanOrEqual(4.5);
  const button = await page.evaluate(() => {
    const el = document.querySelector('[data-testid="primary-button"] .btn')!;
    return getComputedStyle(el).backgroundColor;
  });
  expect(button).toBe(rgb(main));
});
