// Things to try (feature 010 T047; quickstart V17; US6) and the sample-only import (T044; V16; FR-013).
// The entrance lists the suggestions of every role; in a copy the demo bar's list links to pages that
// answer, for the persona's role, in the visitor's language. The import offers only the sample rosters.
// Every school test works in a fresh copy of its own. Desktop and phone.
// No `toHaveScreenshot` on app pages (009 research R8). Fictional data only.
import { test, expect, type Browser } from '@playwright/test';
import { needsDatabase } from '../auth/support';
import { openBar } from './support';

needsDatabase(test.skip);

async function enter(browser: Browser, baseURL: string | undefined, use: object, persona: string) {
  const context = await browser.newContext({ ...use, baseURL, storageState: undefined });
  const page = await context.newPage();
  await page.goto('/');
  await page.getByTestId(`persona-${persona}`).click();
  await page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/[a-z_]+\/$/);
  return { context, page, slug: new URL(page.url()).pathname.split('/')[2] };
}

test('V17: the entrance lists things to try for every role', async ({ page }) => {
  await page.goto('/?lang=en');
  const section = page.getByTestId('demo-try');
  await expect(section).toBeVisible();
  for (const persona of ['director', 'administrator', 'finance_officer', 'teacher', 'guardian', 'student', 'adult_learner']) {
    await expect(section.getByTestId(`demo-try-${persona}`)).toHaveCount(1);
  }
  await section.getByTestId('demo-try-director').locator('summary').click();
  await expect(section.getByTestId('demo-try-director')).toContainText('Enrol a student with two guardians');
});

for (const persona of ['director', 'teacher', 'guardian'] as const) {
  test(`V17: every suggestion of the ${persona} opens a page`, async ({ browser, baseURL }, info) => {
    const { context, page, slug } = await enter(browser, baseURL, info.project.use, persona);
    await openBar(page);
    const links = page.getByTestId('demo-try-link');
    const hrefs = await links.evaluateAll((els) => els.map((a) => (a as HTMLAnchorElement).getAttribute('href')!));
    expect(hrefs.length).toBeGreaterThan(0);
    for (const href of hrefs) {
      expect(href.startsWith(`/s/${slug}/`), href).toBe(true);
      const response = await page.goto(href);
      expect(response!.status(), href).toBe(200);
      await expect(page.getByTestId('demo-bar')).toBeVisible();
    }
    await context.close();
  });
}

test('V16: the demo offers only its sample rosters', async ({ browser, baseURL }, info) => {
  const { context, page, slug } = await enter(browser, baseURL, info.project.use, 'administrator');
  await page.goto(`/s/${slug}/administrator/students/import`);
  await expect(page.getByTestId('import-samples')).toBeVisible();

  await expect(page.locator('#import-file')).toHaveCount(0);
  await expect(page.locator('[data-import-mapping]')).toHaveCount(0);

  // The sample roster imports with one click: the preview of the batch opens.
  await page.getByTestId('import-sample-roster-sample.csv').click();
  await expect(page).toHaveURL(new RegExp(`/s/${slug}/administrator/students/import/[0-9a-f-]{36}$`));
  await expect(page.locator('main')).toContainText('roster-sample.csv');
  await context.close();
});

test('the standalone walkthrough receipt is reachable without horizontal scrolling on a phone', async ({ page }) => {
  const { pathToFileURL } = await import('node:url');
  const { resolve } = await import('node:path');
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(pathToFileURL(resolve('demo/Manbitna-Walkthrough.html')).href);
  await page.locator('[data-shell="roles"]:visible').click();
  await page.locator('[data-role-choice="finance"]').click();
  const receipt = page.locator('[data-fin-receipt]').first();
  const box = await receipt.boundingBox();
  expect(box!.x).toBeGreaterThanOrEqual(0);
  expect(box!.x + box!.width).toBeLessThanOrEqual(390);
  await receipt.click();
  await expect(page.locator('dialog[open] .fin-receipt')).toContainText('REC-001');
});
