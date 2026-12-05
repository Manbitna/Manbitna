// The demo school's entrance and roles (feature 010 T014; quickstart V1 to V4; US1, FR-004 to FR-006,
// FR-015). Runs on its own devserver, built with `--features demo` (playwright.config.ts, projects
// `demo` and `demo-phone`). Every test picks a role in a fresh browser context, so it works in a copy of
// its own and shares no fixture person with another test. Desktop and phone both. No `toHaveScreenshot`
// on app pages: they show live data (009 research R8). Fictional data only.
import { test, expect, type Browser, type Page } from '@playwright/test';
import { needsDatabase } from '../auth/support';
import { openBar } from './support';

needsDatabase(test.skip);

const PERSONAS = [
  ['director', 'director'],
  ['administrator', 'administrator'],
  ['finance_officer', 'finance_officer'],
  ['teacher', 'teacher'],
  ['guardian', 'guardian'],
  ['student', 'student'],
  ['adult_learner', 'student'],
] as const;

/** A fresh browser context (a new visitor) that picks a role on the entrance. */
async function enter(browser: Browser, baseURL: string | undefined, use: object, persona: string) {
  const context = await browser.newContext({ ...use, baseURL, storageState: undefined });
  const page = await context.newPage();
  await page.goto('/');
  await page.getByTestId(`persona-${persona}`).click();
  await page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/[a-z_]+\/$/);
  return { context, page };
}

async function noHorizontalScroll(page: Page) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
  expect(overflow, 'no horizontal scroll').toBe(false);
}

test('V1: the entrance shows the warning, the language switch and seven roles, in Arabic first', async ({ page }) => {
  const response = await page.goto('/');
  expect(response!.headers()['x-robots-tag']).toBe('noindex, nofollow');
  await expect(page.locator('meta[name="robots"]')).toHaveAttribute('content', 'noindex');
  await expect(page.locator('html')).toHaveAttribute('lang', 'ar');
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('جرّب مدرسة منبتنا');
  await expect(page.locator('.banner[data-kind="warning"]')).toContainText('لا تُدخل بيانات شخصية حقيقية');
  const personas = page.locator('[data-testid="personas"] > li');
  await expect(personas).toHaveCount(7);
  await expect(personas.first()).toContainText('المديرة');
  // Each row says who the role is and what it sees: a fictional name and one line.
  await expect(personas.first()).toContainText('نبيلة حداد');
  await noHorizontalScroll(page);

  // The language switch: French and English change the page and its direction, and keep the seven roles.
  await page.locator('a[hreflang="fr"]').click();
  await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
  await expect(page.locator('html')).toHaveAttribute('dir', 'ltr');
  await expect(page.locator('.banner[data-kind="warning"]')).toContainText('Ne saisissez aucune donnée personnelle réelle');
  await expect(personas).toHaveCount(7);
  await page.locator('a[hreflang="en"]').click();
  await expect(page.locator('.banner[data-kind="warning"]')).toContainText('Do not type real personal data');
  await expect(personas.first()).toContainText('Nabila Haddad');
  await noHorizontalScroll(page);
});

for (const [persona, role] of PERSONAS) {
  test(`V2: picking «${persona}» opens that role's home with the demo bar, and the bar follows every link`, async ({ browser, baseURL }, info) => {
    const { context, page } = await enter(browser, baseURL, info.project.use, persona);
    await expect(page).toHaveURL(new RegExp(`/${role}/$`));
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    const bar = page.getByTestId('demo-bar');
    await expect(bar).toBeVisible();
    await expect(bar).toContainText('مدرسة تجريبية');
    await expect(bar).toContainText('لا تُدخل بيانات حقيقية');
    await noHorizontalScroll(page);

    // Not indexed, and the page is the product's own home of that role.
    await expect(page.locator('meta[name="robots"]')).toHaveAttribute('content', 'noindex');
    await expect(page.locator('.school-trigger')).toContainText('مدرسة النور النموذجية');

    // The pages reached from the home's own links carry the bar too.
    const home = new URL(page.url()).pathname;
    const links = await page
      .locator('a[href^="/s/"]')
      .evaluateAll((as, here) => [...new Set((as as HTMLAnchorElement[]).map((a) => a.getAttribute('href')!))].filter((h) => h !== here), home);
    // The student homes link to nothing yet (their schedule arrives with later features); every other home does.
    if (role !== 'student') expect(links.length, 'the home links to something').toBeGreaterThan(0);
    for (const href of links.slice(0, 4)) {
      const response = await page.goto(href);
      expect(response!.status(), href).toBeLessThan(400);
      await expect(page.getByTestId('demo-bar'), href).toBeVisible();
    }
    await context.close();
  });
}

test('V3: changing role keeps the copy and needs no sign-in, and the teacher sees only her groups', async ({ browser, baseURL }, info) => {
  const { context, page } = await enter(browser, baseURL, info.project.use, 'director');
  const directorHome = new URL(page.url()).pathname;
  const slug = directorHome.split('/')[2];
  await openBar(page);
  await page.locator('select[id^="demo-role-"]:visible').selectOption('teacher');
  await page.locator('button[data-testid^="demo-role-go-"]:visible').click();
  await page.waitForURL(`**/s/${slug}/teacher/`);
  await expect(page.getByTestId('demo-bar')).toBeVisible();
  // The bar's select shows the role now held.
  await openBar(page);
  await expect(page.locator('select[id^="demo-role-"]:visible')).toHaveValue('teacher');
  // The teacher's own groups, and not the whole school's.
  await page.goto(`/s/${slug}/teacher/groups`);
  await expect(page.locator('body')).toContainText('الأولى أ');
  await expect(page.locator('body')).toContainText('العربية للمبتدئين');
  await expect(page.locator('body')).not.toContainText('الثالثة أ');
  // The first role's session was revoked: its page no longer opens with the old session (the new one
  // is for the teacher, who is refused the director's pages).
  const refused = await page.goto(directorHome);
  expect(refused!.status()).toBe(403);
  await context.close();
});

test('V4: a guardian gets 403 on a director page, as in the product', async ({ browser, baseURL }, info) => {
  const { context, page } = await enter(browser, baseURL, info.project.use, 'guardian');
  const slug = new URL(page.url()).pathname.split('/')[2];
  for (const path of ['director/', 'director/admin/people', 'administrator/students']) {
    const response = await page.goto(`/s/${slug}/${path}`);
    expect(response!.status(), path).toBe(403);
    await expect(page.getByTestId('demo-bar'), 'the refusal shows nothing of the page').toHaveCount(0);
  }
  await context.close();
});

test('the sign-in page is closed and leads back to the entrance', async ({ page }) => {
  await page.goto('/sign-in');
  await expect(page).toHaveURL(/\/$/);
  await expect(page.getByTestId('personas')).toBeVisible();
});

// 013 US6 (FR-037–FR-039, SC-008): under the demo strip the rail fits the viewport, its person card
// stays visible at the foot, and when the window is too short only the navigation scrolls.
test('the rail fits under the demo strip and keeps the person card pinned', async ({ browser, baseURL }, info) => {
  test.skip(info.project.name !== 'demo', 'desktop rail only');
  const { context, page } = await enter(browser, baseURL, { ...info.project.use, viewport: { width: 1440, height: 900 } }, 'director');
  const box = (selector: string) => page.locator(selector).first().boundingBox();
  const person = '.app-rail .rail-person';

  const fits = await page.evaluate(() => {
    const nav = document.querySelector('.app-rail > .side-nav')!;
    return { rail: document.querySelector('.app-rail')!.getBoundingClientRect().bottom, nav: nav.scrollHeight - nav.clientHeight };
  });
  expect(fits.rail, 'the rail ends at the bottom of the viewport').toBeLessThanOrEqual(900);
  expect(fits.nav, 'the director navigation fits at 900 px').toBe(0);
  expect((await box(person))!.y + (await box(person))!.height).toBeLessThanOrEqual(900);

  // Scrolling the page keeps the strip and the rail in place.
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  expect((await box('[data-testid="demo-bar"]'))!.y).toBe(0);
  expect((await box(person))!.y + (await box(person))!.height).toBeLessThanOrEqual(900);

  // A short window: the navigation scrolls; the school, the search and the person do not move.
  await page.setViewportSize({ width: 1440, height: 640 });
  const before = await Promise.all(['.app-rail > .school-header', '.app-rail .rail-search', person].map(box));
  expect(before[2]!.y + before[2]!.height, 'person card visible').toBeLessThanOrEqual(640);
  const scrolled = await page.evaluate(() => {
    const nav = document.querySelector('.app-rail > .side-nav')!;
    nav.scrollTop = nav.scrollHeight;
    return nav.scrollTop;
  });
  expect(scrolled, 'the navigation scrolls').toBeGreaterThan(0);
  const after = await Promise.all(['.app-rail > .school-header', '.app-rail .rail-search', person].map(box));
  expect(after.map((b) => b!.y)).toEqual(before.map((b) => b!.y));
  await context.close();
});
