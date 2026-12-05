// The people directory beside the tablet rail (015 FR-006, T008).
//
// Six columns and an Edit need about 58 rem; the directory measures its own container, which is what the rail
// leaves, so at 768 px (and on a phone) each person is a stacked row whose deciding fields and explicit Edit are
// readable and reachable without a sideways swipe, while 1280 px keeps the table. The name stays a shortcut.
// Runs on the desktop project, which sets its own viewport sizes.
import { expect, test, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

const PEOPLE = '/s/sidr/director/admin/people?show=all';

async function open(browser: Parameters<typeof sessionCookies>[0], baseURL: string, page: Page, width: number) {
  await page.context().addCookies(await sessionCookies(browser, baseURL, DIRECTOR));
  await page.setViewportSize({ width, height: 1024 });
  await page.goto(PEOPLE);
  await expect(page.getByTestId('person-row').first()).toBeVisible();
}

for (const width of [390, 600, 768, 1024]) {
  test(`${width} px: each person is a stacked row with the deciding fields and Edit, no sideways swipe`, async ({ browser, baseURL, page }, info) => {
    test.skip(info.project.name !== 'desktop', 'this spec sets its own viewport sizes');
    await open(browser, baseURL!, page, width);
    const wrap = page.locator('.people-directory-wrap');
    expect(await wrap.evaluate((el) => el.scrollWidth - el.clientWidth), 'nothing to swipe to').toBeLessThanOrEqual(1);
    expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth), 'no page scroll').toBeLessThanOrEqual(1);
    // Stacked: the column headings are out of sight and each cell is a block of its own.
    expect((await page.locator('.people-directory thead').boundingBox())!.width).toBeLessThanOrEqual(1);
    const wrapBox = (await wrap.boundingBox())!;
    const row = page.getByTestId('person-row').filter({ hasText: 'amina@example.test' }).first();

    // The deciding fields are all there, whole and inside the row (their labels come from data-label).
    const fields = row.locator('td[data-label]');
    await expect(fields).toHaveCount(4);
    for (const field of await fields.all()) await expect(field).toBeVisible();
    for (const label of ['العلاقة بالمدرسة', 'البريد الإلكتروني', 'صيغة المخاطبة']) {
      await expect(row.locator(`td[data-label="${label}"]`), label).toBeVisible();
    }
    await expect(row.locator('.people-access')).toBeVisible();
    for (const cell of await row.locator('td').all()) {
      const box = await cell.boundingBox();
      if (!box) continue;
      expect(box.x, 'a cell starts inside the list').toBeGreaterThanOrEqual(wrapBox.x - 1);
      expect(box.x + box.width, 'and ends inside it').toBeLessThanOrEqual(wrapBox.x + wrapBox.width + 1);
    }
    const email = row.locator('td', { hasText: 'amina@example.test' });
    expect(await email.evaluate((el) => el.scrollWidth - el.clientWidth), 'the address is whole').toBeLessThanOrEqual(1);

    // Edit is explicit, labelled and a 44 px target; the name stays a shortcut to the same editor.
    const edit = row.getByRole('link', { name: 'تعديل', exact: true }).last();
    await expect(edit).toBeVisible();
    const box = (await edit.boundingBox())!;
    expect(box.height).toBeGreaterThanOrEqual(43.5);
    expect(box.width).toBeGreaterThanOrEqual(43.5);
    expect(box.x + box.width).toBeLessThanOrEqual(wrapBox.x + wrapBox.width + 1);
    const nameLink = row.locator('.people-name a');
    expect((await nameLink.boundingBox())!.height).toBeGreaterThanOrEqual(20);

    await edit.click();
    await expect(page.locator('#person-editor')).toBeVisible();
    await expect(page.locator('#person-editor [name="email"]')).toBeVisible();
    await page.keyboard.press('Escape');
    await nameLink.click();
    await expect(page.locator('#person-editor')).toBeVisible();
  });
}

test('1280 px keeps the table: the headings, one row per person and Edit on the row', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'this spec sets its own viewport sizes');
  await open(browser, baseURL!, page, 1280);
  await expect(page.locator('.people-directory thead th')).toHaveCount(6);
  expect((await page.locator('.people-directory thead').boundingBox())!.height).toBeGreaterThan(20);
  const row = page.getByTestId('person-row').filter({ hasText: 'amina@example.test' }).first();
  const [name, edit, rowBox] = await Promise.all([row.locator('.people-name').boundingBox(), row.getByRole('link', { name: 'تعديل', exact: true }).last().boundingBox(), row.boundingBox()]);
  // The name and the Edit are on the same line of the same row.
  expect(Math.abs(name!.y - edit!.y), 'one line').toBeLessThan(rowBox!.height);
  expect(rowBox!.height, 'a row, not a stack of blocks').toBeLessThan(120);
  expect(await page.locator('.people-directory-wrap').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
});

test('at 200% text the directory stacks at any width, Edit still in reach', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'this spec sets its own viewport sizes');
  await open(browser, baseURL!, page, 1280);
  await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
  expect((await page.locator('.people-directory thead').boundingBox())!.width, 'larger text asks for more room: stacked').toBeLessThanOrEqual(1);
  const edit = page.getByTestId('person-row').first().getByRole('link', { name: 'تعديل', exact: true }).last();
  await expect(edit).toBeVisible();
  expect(await page.locator('.people-directory-wrap').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
});
