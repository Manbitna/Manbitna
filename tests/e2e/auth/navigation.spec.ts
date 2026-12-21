// Each role sees its own navigation (feature 001 FR-012, T092; components #19 bottom tab bar and #20
// side navigation). Desktop shows the side navigation at the start edge (right in RTL), the phone
// the bottom tab bar, both from one list. The director has more than five pages, so the phone bar
// folds the rest into "المزيد"; the teacher's five pages fit on the bar.
//
// Runs against the devserver with a fresh seeded database; the sign-in codes are read from the dev
// mailer (support.ts). Fictional data only. No screenshot comparison on app pages (009 research R8).
import AxeBuilder from '@axe-core/playwright';
import { test, expect, type BrowserContext, type Page, type TestInfo } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from './support';

needsDatabase(test.skip);

const phone = (info: TestInfo) => info.project.name === 'phone';

async function signedIn(browser: Parameters<typeof sessionCookies>[0], baseURL: string, info: TestInfo, email: string): Promise<{ context: BrowserContext; page: Page }> {
  const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  await context.addCookies(await sessionCookies(browser, baseURL, email));
  return { context, page: await context.newPage() };
}

/** The navigation this device shows, and the one it hides. */
function navs(page: Page, info: TestInfo) {
  const [shown, hidden] = phone(info) ? ['.bottom-bar', '.side-nav'] : ['.side-nav', '.bottom-bar'];
  return { shown: page.locator(shown), hidden: page.locator(hidden) };
}

async function noAxeViolations(page: Page) {
  const results = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  const summary = results.violations.map((v) => `${v.id} (${v.impact}): ${v.help}\n   ` + v.nodes.slice(0, 6).map((n) => n.target.join(' ')).join('\n   '));
  expect(summary, summary.join('\n')).toEqual([]);
}

test('the director: the navigation is there, marks the page, and a click reaches the page', async ({ browser, baseURL }, info) => {
  const { context, page } = await signedIn(browser, baseURL!, info, DIRECTOR);
  await page.goto('/s/sidr/director/');
  const { shown, hidden } = navs(page, info);
  await expect(shown).toBeVisible();
  await expect(hidden).toBeHidden();
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');

  // The home is the current page, and only it.
  await expect(shown.locator('[aria-current="page"]')).toHaveCount(1);
  await expect(shown.locator('[aria-current="page"]')).toHaveAttribute('href', '/s/sidr/director/');

  if (!phone(info)) {
    // The rail with the side navigation sits at the start edge: the right in right-to-left, beside the page.
    const side = (await page.locator('.app-rail').boundingBox())!;
    const main = (await page.locator('.app-main').boundingBox())!;
    expect(side.x + side.width, 'at the right edge').toBeGreaterThan(page.viewportSize()!.width - 2);
    expect(main.x + main.width, 'the page ends where the navigation starts').toBeLessThanOrEqual(side.x + 1);
    // The office pages are all in it: the directories and settings behind "المزيد" (027 FR-002).
    await shown.locator('summary').click();
    for (const path of ['students', 'office/staff', 'office/groups', 'office/timetables', 'office/calendar', 'admin/people', 'admin/settings']) {
      await expect(shown.locator(`a[href="/s/sidr/director/${path}"]`)).toBeVisible();
    }
  } else {
    // At most five tabs; the fifth is المزيد, and the rest are in its sheet.
    await expect(shown.locator('a')).toHaveCount(5);
    await expect(shown.locator('a').last()).toContainText('المزيد');
  }
  if (phone(info)) {
    // 027: the school messages sit under المزيد on the phone, so the page is reached through its sheet.
    await shown.locator('a').last().click();
    await page.locator('#nav-more a[href="/s/sidr/director/inbox"]').click();
  } else {
    await shown.locator('a[href="/s/sidr/director/inbox"]').click();
  }
  await expect(page).toHaveURL(/\/s\/sidr\/director\/inbox$/);
  await expect(page.getByRole('heading', { name: 'رسائل المدرسة' })).toBeVisible();
  await expect(shown.locator('[aria-current="page"]')).toHaveCount(1);
  if (!phone(info)) await expect(shown.locator('[aria-current="page"]')).toHaveAttribute('href', '/s/sidr/director/inbox');

  await noAxeViolations(page);
  await context.close();
});

test('the director on a phone reaches the pages the bar folds into المزيد', async ({ browser, baseURL }, info) => {
  test.skip(!phone(info), 'the bar is the phone navigation');
  const { context, page } = await signedIn(browser, baseURL!, info, DIRECTOR);
  await page.goto('/s/sidr/director/');
  const more = page.locator('.bottom-bar a', { hasText: 'المزيد' });
  await more.click();
  const sheet = page.locator('#nav-more');
  await expect(sheet).toBeVisible();
  await expect(sheet.locator('a[href="/s/sidr/director/office/staff"]')).toBeVisible();
  await expect(sheet.locator('a[href="/s/sidr/director/admin/settings"]')).toBeVisible();
  await noAxeViolations(page);
  await sheet.locator('a[href="/s/sidr/director/admin/settings"]').click();
  await expect(page).toHaveURL(/\/s\/sidr\/director\/admin\/settings$/);
  // The page is under المزيد, so that tab is the current one.
  await expect(page.locator('.bottom-bar [aria-current="page"]')).toContainText('المزيد');
  await context.close();
});

test('without JavaScript the bar still reaches every page: المزيد opens its sheet through :target', async ({ browser, baseURL }, info) => {
  test.skip(!phone(info), 'the bar is the phone navigation');
  const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined, javaScriptEnabled: false });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();
  await page.goto('/s/sidr/director/');
  await page.locator('.bottom-bar a', { hasText: 'المزيد' }).click();
  const sheet = page.locator('#nav-more');
  await expect(sheet).toBeVisible();
  await sheet.locator('a[href="/s/sidr/director/admin/people"]').click();
  await expect(page).toHaveURL(/\/s\/sidr\/director\/admin\/people$/);
  await context.close();
});

test('the phone bar never covers the last row of a long list, and the page still has its header and back arrow', async ({ browser, baseURL }, info) => {
  test.skip(!phone(info), 'the bar is the phone navigation');
  const { context, page } = await signedIn(browser, baseURL!, info, DIRECTOR);
  await page.goto('/s/sidr/director/students');
  const rows = page.locator('.app-page li.row');
  expect(await rows.count(), 'a long list').toBeGreaterThan(10);
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  const bar = (await page.locator('.bottom-bar').boundingBox())!;
  const last = (await rows.last().boundingBox())!;
  const footer = (await page.locator('.app-footer').boundingBox())!;
  expect(last.y + last.height, 'the last row ends above the bar').toBeLessThanOrEqual(bar.y + 0.5);
  expect(footer.y + footer.height, 'the footer ends above the bar').toBeLessThanOrEqual(bar.y + 0.5);
  // The page keeps its own header.
  await expect(page.locator('.page-header h1')).toBeVisible();
  await expect(page.locator('.school-header')).toBeVisible();
  await context.close();
});

test('the teacher: only their own pages, current page marked, a click reaches the page', async ({ browser, baseURL }, info) => {
  const { context, page } = await signedIn(browser, baseURL!, info, AMINA);
  await page.goto('/s/sidr/teacher/');
  const { shown, hidden } = navs(page, info);
  await expect(shown).toBeVisible();
  await expect(hidden).toBeHidden();

  // Home, inbox, my week, my groups, my notes (040 FR-024), my details (012 FR-015 order), then conversations (031)
  // and suggestions (030): nothing of the office. The phone bar folds what follows the fourth into المزيد.
  const hrefs = await shown.locator('a[href^="/s/"]').evaluateAll((as) => as.map((a) => a.getAttribute('href')));
  const all = ['/s/sidr/teacher/', '/s/sidr/teacher/inbox', '/s/sidr/teacher/schedule', '/s/sidr/teacher/groups', '/s/sidr/teacher/behaviour-notes', '/s/sidr/teacher/me', '/s/sidr/teacher/conversations', '/s/sidr/teacher/suggestions'];
  expect(hrefs).toEqual(phone(info) ? all.slice(0, 4) : all);
  await expect(shown.locator('[aria-current="page"]')).toHaveAttribute('href', '/s/sidr/teacher/');

  await shown.getByRole('link', { name: 'مجموعاتي' }).click();
  await expect(page).toHaveURL(/\/s\/sidr\/teacher\/groups$/);
  await expect(shown.locator('[aria-current="page"]')).toHaveCount(1);
  await expect(shown.locator('[aria-current="page"]')).toHaveAttribute('href', '/s/sidr/teacher/groups');

  await noAxeViolations(page);
  await context.close();
});
