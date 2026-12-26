// Each role sees its own navigation (feature 001 FR-012, T092; components #19 bottom tab bar and #20
// side navigation). Desktop shows the side navigation at the start edge (right in RTL), the phone
// the bottom tab bar. The phone bar is the apps' bar, and its last tab opens the School page with the
// rest (033 FR-021, FR-022).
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
  // A link half under the sticky bar mid-scroll reads as a small target: show the whole page.
  await page.setViewportSize({ width: page.viewportSize()!.width, height: 3000 });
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
    // 051: one entry per place; the set-up pages are behind «إدارة المدرسة».
    for (const path of ['students', 'office/staff', 'office/groups', 'office/timetables', 'admin']) {
      await expect(shown.locator(`a[href="/s/sidr/director/${path}"]`)).toBeVisible();
    }
  } else {
    // The apps' five tabs; the last is the School page.
    await expect(shown.locator('a')).toHaveCount(5);
    await expect(shown.locator('a').last()).toContainText('المدرسة');
  }
  if (phone(info)) {
    // 033: the school messages are a segment of الرسائل on the phone.
    await shown.getByRole('link', { name: 'الرسائل' }).click();
    await page.locator('nav.tabs a[href="/s/sidr/director/inbox"]').click();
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

test('the menu asks for the counts of the tabs the page draws, and of no others (051 FR-016)', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const tabsAskedOn = async (path: string) => {
    const request = page.waitForRequest((r) => r.url().includes('/menu/counts'));
    await page.goto(path);
    return new URL((await request).url()).searchParams.get('tabs') ?? '';
  };
  expect(await tabsAskedOn('/s/sidr/director/office/today')).toContain('late-registers');
  // A page under «اليوم» with no tab row: a count with no place for it is an htmx error.
  expect(await tabsAskedOn('/s/sidr/director/office/scan')).toBe('');
});

for (const [name, javaScriptEnabled] of [['with', true], ['without', false]] as const) {
  test(`the director on a phone reaches the office pages from the School page ${name} JavaScript`, async ({ browser, baseURL }, info) => {
    test.skip(!phone(info), 'the bar is the phone navigation');
    const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined, javaScriptEnabled });
    await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
    const page = await context.newPage();
    await page.goto('/s/sidr/director/');
    await page.locator('.bottom-bar a', { hasText: 'المدرسة' }).click();
    await page.locator('.school-hub a[href="/s/sidr/director/admin"]').click();
    await expect(page.locator('.admin-groups a[href="/s/sidr/director/admin/settings"]')).toBeVisible();
    if (javaScriptEnabled) await noAxeViolations(page);
    await page.locator('.admin-groups a[href="/s/sidr/director/admin/settings"]').click();
    await expect(page).toHaveURL(/\/s\/sidr\/director\/admin\/settings$/);
    // The page was opened from the School page, so that tab is the current one.
    await expect(page.locator('.bottom-bar [aria-current="page"]')).toContainText('المدرسة');
    await context.close();
  });
}

test('the phone bar never covers the last row of a long list, and the page still has its header and back arrow', async ({ browser, baseURL }, info) => {
  test.skip(!phone(info), 'the bar is the phone navigation');
  const { context, page } = await signedIn(browser, baseURL!, info, DIRECTOR);
  await page.goto('/s/sidr/director/students');
  const rows = page.locator('.app-page .dv tbody tr');
  expect(await rows.count(), 'a long list').toBeGreaterThan(10);
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  const bar = (await page.locator('.bottom-bar').boundingBox())!;
  const last = (await rows.last().boundingBox())!;
  const footer = (await page.locator('.app-footer').boundingBox())!;
  expect(last.y + last.height, 'the last row ends above the bar').toBeLessThanOrEqual(bar.y + 0.5);
  expect(footer.y + footer.height, 'the footer ends above the bar').toBeLessThanOrEqual(bar.y + 0.5);
  // The page keeps its own header.
  await expect(page.locator('.page-header h1')).toBeVisible();
  // Only a home carries the school header on a phone (051 FR-028).
  await expect(page.locator('.school-header')).toBeHidden();
  await context.close();
});

test('the teacher: only their own pages, current page marked, a click reaches the page', async ({ browser, baseURL }, info) => {
  const { context, page } = await signedIn(browser, baseURL!, info, AMINA);
  await page.goto('/s/sidr/teacher/');
  const { shown, hidden } = navs(page, info);
  await expect(shown).toBeVisible();
  await expect(hidden).toBeHidden();

  // 051: home and the role's places, nothing of the office; the phone bar adds the scanner.
  const hrefs = await shown.locator('a[href^="/s/"]').evaluateAll((as) => as.map((a) => a.getAttribute('href')));
  const all = ['/s/sidr/teacher/', '/s/sidr/teacher/schedule', '/s/sidr/teacher/groups', '/s/sidr/teacher/inbox'];
  const tabs = ['/s/sidr/teacher/', '/s/sidr/teacher/schedule', '/s/sidr/teacher/office/scan', '/s/sidr/teacher/groups', '/s/sidr/teacher/conversations'];
  // الرسائل opens the announcements until the school opts in to chat (033 FR-015), which another spec does.
  const seen = phone(info) ? hrefs.map((h) => h!.replace(/\/inbox$/, '/conversations')) : hrefs;
  expect(seen).toEqual(phone(info) ? tabs : all);
  await expect(shown.locator('[aria-current="page"]')).toHaveAttribute('href', '/s/sidr/teacher/');

  await shown.getByRole('link', { name: 'مجموعاتي' }).click();
  await expect(page).toHaveURL(/\/s\/sidr\/teacher\/groups$/);
  await expect(shown.locator('[aria-current="page"]')).toHaveCount(1);
  await expect(shown.locator('[aria-current="page"]')).toHaveAttribute('href', '/s/sidr/teacher/groups');

  await noAxeViolations(page);
  await context.close();
});
