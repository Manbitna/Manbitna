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


test('FR-048 and FR-050: area tabs stay in context and peer headers match', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('persona-director').click();
  await page.waitForURL(/\/director\/$/);
  const home = new URL(page.url()).pathname;
  const tabs = page.locator('main nav.tabs').first();
  const assertCurrent = async (target: string) => {
    await expect(tabs.locator('a[aria-current="page"]')).toHaveAttribute('href', home + target);
  };
  const follow = async (target: string) => {
    await tabs.locator(`a[href="${home + target}"]`).click();
    await expect(page).toHaveURL(new URL(home + target, page.url()).href);
    await assertCurrent(target);
  };

  await page.goto(home + 'admin/settings');
  await assertCurrent('admin/settings');
  await expect(tabs.locator('a[href$="/admin/people"]')).toHaveCount(0);
  await follow('admin/campuses');
  await follow('admin/attendance-settings');
  const header = page.locator('main .page-header');
  const title = header.getByRole('heading', { level: 1 });
  await expect(title).toHaveClass(/t-title/);
  await expect(header.getByRole('link')).toHaveCount(0);
  const attendanceHeight = (await header.boundingBox())!.height;
  await follow('admin/settings/tuition');
  await expect(title).toHaveClass(/t-title/);
  await expect(header.getByRole('link')).toHaveCount(0);
  expect((await header.boundingBox())!.height).toBeCloseTo(attendanceHeight, 0);

  await page.goto(home + 'admin/people');
  await expect(tabs.locator('a[href*="/admin/settings"]')).toHaveCount(0);
  await follow('admin/grants');
  await follow('admin/audit');

  await page.goto(home + 'finance/tuition');
  await follow('finance/tuition/schedules');
  await follow('finance/tuition/reconciliation');
  await page.goto(home + 'office/calendar');
  await follow('office/calendar?tab=programmes');
  await follow('office/calendar?tab=rooms');
  await page.goto(home + 'office/today');
  await expect(tabs.locator('a[href*="/admin/"]')).toHaveCount(0);
  await follow('registers/outstanding');
  await page.goto(home + 'inbox');
  await follow('inbox?view=sent');
});

test('FR-048: finance can open Tuition Settings with its own permission', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('persona-finance_officer').click();
  await page.waitForURL(/\/finance_officer\/$/);
  const home = new URL(page.url()).pathname;
  await page.goto(home + 'finance/tuition');
  await page.locator('main .page-header a[href$="/admin/settings/tuition"]').click();
  await expect(page).toHaveURL(/\/admin\/settings\/tuition$/);
  await expect(page.locator('main nav.tabs')).toHaveCount(0);
});
