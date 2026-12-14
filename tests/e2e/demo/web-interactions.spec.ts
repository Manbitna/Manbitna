import { expect, test } from '@playwright/test';
import { needsDatabase } from '../auth/support';

needsDatabase(test.skip);

test('FR-047: demo disclosures show the two chevron states in Arabic and English', async ({ page }) => {
  await page.goto('/');
  for (const language of ['ar', 'en']) {
    await page.locator(`[hreflang="${language}"]`).click();
    const card = page.getByTestId('demo-try-administrator');
    const summary = card.locator('summary');
    const indicator = () => summary.evaluate((el) => {
      const style = getComputedStyle(el, '::after');
      return { content: style.content, transform: style.transform };
    });
    await expect(page.locator('html')).toHaveAttribute('dir', language === 'ar' ? 'rtl' : 'ltr');
    const closed = await indicator();
    expect(closed.content).toBe('""');
    expect(closed.transform).not.toBe('none');
    await summary.click();
    await expect(card).toHaveAttribute('open', '');
    expect((await indicator()).transform).not.toBe(closed.transform);
    await summary.click();
    await expect(card).not.toHaveAttribute('open', '');
    expect(await indicator()).toEqual(closed);
  }
});

test('FR-048: Settings and People expose their own subpages in school navigation', async ({ page }, info) => {
  await page.goto('/');
  await page.getByTestId('persona-director').click();
  await page.waitForURL(/\/director\/$/);
  const phone = info.project.name === 'demo-phone';
  const navigation = page.locator(phone ? '#nav-more' : '.side-nav');
  const openNavigation = async () => {
    if (phone) await page.locator('.bottom-bar a[href="#nav-more"]').click();
  };
  const follow = async (path: string) => {
    await openNavigation();
    await navigation.locator(`a[href$="/admin/${path}"]`).click();
    await expect(page).toHaveURL(new RegExp(`/admin/${path}$`));
  };

  await follow('settings');
  await expect(page.locator('main nav.section-links, main [role="tablist"]')).toHaveCount(0);
  await follow('campuses');
  await openNavigation();
  const campuses = navigation.locator('a[href$="/admin/campuses"]');
  await expect(campuses).toHaveAttribute('aria-current', 'page');
  await expect(campuses.locator('xpath=ancestor::ul[contains(@class, "nav-children")][1]').locator('a[href$="/admin/people"]')).toHaveCount(0);
  await navigation.locator('a[href$="/admin/people"]').click();

  await expect(page).toHaveURL(/\/admin\/people$/);
  await follow('grants');
  await openNavigation();
  await expect(navigation.locator('a[href$="/admin/grants"]')).toHaveAttribute('aria-current', 'page');
});

test('FR-049: a record opens from a non-link part of the row and from the keyboard', async ({ page }, info) => {
  await page.goto('/');
  await page.getByTestId('persona-director').click();
  await page.waitForURL(/\/director\/$/);
  const home = new URL(page.url()).pathname;
  const phone = info.project.name === 'demo-phone';

  for (const [path, row] of [
    ['office/staff', 'staff-row'],
    ['office/groups', 'group-row'],
  ]) {
    await page.goto(home + path);
    const record = page.locator(phone ? 'li' : 'tbody tr').and(page.getByTestId(row)).first();
    const link = record.locator('[data-record-link]');
    const destination = await link.getAttribute('href');
    expect(destination).toBeTruthy();
    await record.locator(phone ? '.row-trail' : 'td:nth-child(2)').click();
    await expect(page).toHaveURL(new URL(destination!, page.url()).href);
    await page.goBack();
    await link.focus();
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(new URL(destination!, page.url()).href);
  }
});


test('FR-048: the school navigation follows the active role', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('persona-teacher').click();
  await page.waitForURL(/\/teacher\/$/);
  await expect(page.locator('.side-nav, .bottom-bar').locator('a[href*="/admin/"]')).toHaveCount(0);
});

test('FR-049: a secondary link in a record row keeps its own destination', async ({ page }, info) => {
  await page.goto('/');
  await page.getByTestId('persona-director').click();
  await page.waitForURL(/\/director\/$/);
  await page.goto(new URL('finance/tuition?status=all', page.url()).href);
  const scope = info.project.name === 'demo-phone' ? '.table-list' : 'tbody';
  const record = page.locator(`${scope} [data-testid^="due-"]`).filter({ has: page.locator('[data-record-link][href*="/charges/"]') }).first();
  const secondary = record.locator('a[href*="/payers/"]');
  const destination = await secondary.getAttribute('href');
  expect(destination).toBeTruthy();
  await secondary.click();
  await expect(page).toHaveURL(new URL(destination!, page.url()).href);
});
