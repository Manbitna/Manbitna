// The people directory beside the tablet rail (015 FR-006, T008).
//
// The people list on the data view (046) keeps one row per person at every width, with no sideways swipe, and the
// name opens the editor. Runs on the desktop project, which sets its own viewport sizes.
import { expect, test, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

const PEOPLE = '/s/sidr/director/admin/people?show=all';

async function open(browser: Parameters<typeof sessionCookies>[0], baseURL: string, page: Page, width: number) {
  await page.context().addCookies(await sessionCookies(browser, baseURL, DIRECTOR));
  await page.setViewportSize({ width, height: 1024 });
  await page.goto(PEOPLE);
  await expect(page.getByTestId('row').first()).toBeVisible();
}

const sideways = () => document.documentElement.scrollWidth - document.documentElement.clientWidth;

for (const width of [390, 600, 768, 1024, 1280]) {
  test(`${width} px: one row per person, no sideways swipe, the name opens the editor`, async ({ browser, baseURL, page }, info) => {
    test.skip(info.project.name !== 'desktop', 'this spec sets its own viewport sizes');
    await open(browser, baseURL!, page, width);
    expect(await page.evaluate(sideways), 'no page scroll').toBeLessThanOrEqual(1);
    // The list is paged and the other suites add people: she is found by search, not on the first page.
    await page.goto(`${PEOPLE}&q=amina@example.test`);
    const row = page.getByTestId('row').filter({ hasText: 'amina@example.test' }).first();
    expect((await row.boundingBox())!.height, 'one row height').toBeLessThan(120);
    await row.locator('a.dv-id').click();
    await expect(page.locator('#person-editor')).toBeVisible();
    await expect(page.locator('#person-editor [name="email"]')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(row.locator('a.dv-id')).toBeFocused();
  });
}

test('at 200% text the directory needs no sideways swipe and the name stays in reach', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'this spec sets its own viewport sizes');
  await open(browser, baseURL!, page, 1280);
  await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
  await expect(page.getByTestId('row').first().locator('a.dv-id')).toBeVisible();
  expect(await page.evaluate(sideways)).toBeLessThanOrEqual(1);
});
