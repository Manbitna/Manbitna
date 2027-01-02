// The Waha screens right to left and mirrored (feature 012 T064; FR-037, SC-005): the director home,
// the register, the guardian home and the audited routes render `dir=rtl` in Arabic with no sideways
// scroll, mirror to LTR in French, and keep times, IDs and phone numbers in their own direction. The
// reference screens have visual baselines (made in the Playwright container, VISUAL=1).
import { expect, test, type Browser, type Page } from '@playwright/test';
import { AMINA, DIRECTOR, YUSUF, needsDatabase, sessionCookies } from '../auth/support';

async function as(browser: Browser, url: string, email: string, viewport?: { width: number; height: number }): Promise<Page> {
  const ctx = await browser.newContext({ baseURL: url, ...(viewport ? { viewport } : {}) });
  await ctx.addCookies(await sessionCookies(browser, url, email));
  return ctx.newPage();
}

async function noSidewaysScroll(page: Page, what: string) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  expect(overflow, `no horizontal overflow on ${what}`).toBeLessThanOrEqual(2);
}

test.describe('012: Waha screens are right to left and mirror to French', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('the audited routes render RTL in Arabic with no sideways scroll', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const routes: Array<[string, string]> = [
      [DIRECTOR, '/s/sidr/director/'],
      [DIRECTOR, '/s/sidr/director/students'],
      [DIRECTOR, '/s/sidr/director/students/new'],
      [DIRECTOR, '/s/sidr/director/office/staff'],
      [DIRECTOR, '/s/sidr/director/office/groups'],
      [DIRECTOR, '/s/sidr/director/office/today'],
      [DIRECTOR, '/s/sidr/director/office/timetables'],
      [DIRECTOR, '/s/sidr/director/office/calendar'],
      [DIRECTOR, '/s/sidr/director/inbox'],
      [DIRECTOR, '/s/sidr/director/admin/people'],
      [DIRECTOR, '/s/sidr/director/admin/settings'],
      [DIRECTOR, '/s/sidr/director/search?q=%D8%A3%D9%85'],
      [AMINA, '/s/sidr/teacher/'],
      [AMINA, '/s/sidr/teacher/registers'],
      [AMINA, '/s/sidr/guardian/'],
    ];
    for (const [email, path] of routes) {
      const page = await as(browser, url, email);
      const res = await page.goto(path);
      expect(res?.status(), path).toBe(200);
      await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
      await expect(page.locator('html')).toHaveAttribute('lang', 'ar');
      await expect(page.locator('html')).toHaveAttribute('data-style', 'waha');
      await expect(page.locator('.page-header, .band').first()).toBeVisible();
      await noSidewaysScroll(page, path);
      await page.context().close();
    }
  });

  test('times, IDs and numbers stay left to right inside Arabic text', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const page = await as(browser, url, DIRECTOR);
    await page.goto('/s/sidr/director/');
    // Every time on the timeline and every capacity ratio is an isolate.
    for (const sel of ['.tl-time', '.tile-cap']) {
      const n = await page.locator(sel).count();
      if (n > 0) await expect(page.locator(`${sel} bdi`)).toHaveCount(n);
    }
    await page.goto('/s/sidr/director/search?q=%D8%A3%D9%85');
    const ids = await page.locator('[data-search-kind="students"] .row-secondary').allInnerTexts();
    for (const id of ids) expect(id.startsWith('⁦') || /^[A-Za-z0-9]/.test(id.trim()), id).toBe(true);
    await page.context().close();
    // A register row's start–end does not flip to end–start.
    const teacher = await as(browser, url, AMINA);
    await teacher.goto('/s/sidr/teacher/');
    for (const line of await teacher.locator('.row-secondary').allInnerTexts()) {
      if (/\d–\d/.test(line)) expect(line, line).toMatch(/⁦[^⁩]*\d–\d[^⁩]*⁩/);
    }
    await teacher.context().close();
  });

  test('homes keep room for their text between 1024 px and a phone (T043)', async ({ browser, baseURL }, info) => {
    test.skip(info.project.name !== 'desktop', 'sets its own viewports');
    const url = baseURL ?? 'http://localhost:8787';
    for (const [email, path] of [[DIRECTOR, '/s/sidr/director/'], [AMINA, '/s/sidr/teacher/']] as const) {
      for (const viewport of [{ width: 1024, height: 768 }, { width: 1200, height: 800 }, { width: 390, height: 844 }]) {
        const page = await as(browser, url, email, viewport);
        await page.goto(path);
        const what = `${path} at ${viewport.width}px`;
        await noSidewaysScroll(page, what);
        // No row whose text the trailing chip and buttons squeeze to nothing.
        const squeezed = await page.locator('.row-text:visible').evaluateAll((els) => els.filter((e) => e.getBoundingClientRect().width < 40).length);
        expect(squeezed, what).toBe(0);
        // The greeting keeps most of the band; the clock and buttons wrap under it on a phone.
        const band = await page.locator('.page-header').first().boundingBox();
        const title = await page.locator('.page-header .page-title').first().boundingBox();
        expect(title!.width, what).toBeGreaterThan(viewport.width < 600 ? band!.width * 0.6 : 240);
        await page.context().close();
      }
    }
  });

  test('a signed-in director recovers from an unknown address without requesting a new code', async ({ page, browser, baseURL }) => {
    await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
    const res = await page.goto('/s/sidr/director/no-such-page');
    expect(res?.status()).toBe(404);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('الصفحة غير موجودة');
    await page.getByRole('link', { name: 'العودة إلى الرئيسية' }).click();
    await expect(page).toHaveURL(/\/s\/sidr\/director\/$/);
  });

  test('French mirrors the layout to left to right', async ({ browser, baseURL }, info) => {
    const url = baseURL ?? 'http://localhost:8787';
    const page = await as(browser, url, YUSUF);
    await page.goto('/s/sidr/administrator/');
    await expect(page.locator('html')).toHaveAttribute('dir', 'ltr');
    await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
    if (info.project.name === 'desktop') {
      // The rail sits at the start edge: the left in left to right.
      const rail = (await page.locator('.app-rail').boundingBox())!;
      expect(rail.x).toBeLessThan(2);
    }
    await noSidewaysScroll(page, 'the administrator home in French');
    await page.context().close();
  });

  // The reference screens (SC-005) as the parts that do not move with the clock or with other suites:
  // the server renders the real today, so what can appear or not (the date, the clock, the line under
  // the greeting, a child's note, unread badges) is removed before the shot and the greeting is masked.
  // The register rows, which the attendance suites mark while this runs, are covered by the /design
  // attendance baselines instead.
  test('the reference screens', async ({ browser, baseURL }, info) => {
    const url = baseURL ?? 'http://localhost:8787';
    const drop = (page: Page, selector: string) => page.locator(selector).evaluateAll((els) => els.forEach((e) => e.remove()));
    if (info.project.name === 'desktop') {
      const page = await as(browser, url, DIRECTOR, { width: 1280, height: 800 });
      await page.goto('/s/sidr/director/');
      // The paper entry is there only once a teacher is on paper, which the 068 suite sets.
      await drop(page, '.home-band .home-now, .home-band .home-date, .home-band .page-sub, .app-rail .badge, .app-rail li:has(a[href$="/office/sheets"])');
      const band = page.locator('.home-band');
      // The greeting follows the hour, and its descenders reach below the mask: paint it transparent too.
      await band.locator('.page-title').evaluate((el: HTMLElement) => { el.style.color = 'transparent'; });
      await expect(band).toHaveScreenshot('director-band.png', { mask: [band.locator('.page-title')] });
      await expect(page.locator('.app-rail')).toHaveScreenshot('director-rail.png');
      await page.context().close();
    } else {
      const guardian = await as(browser, url, AMINA);
      await guardian.goto('/s/sidr/guardian/');
      await drop(guardian, '[data-block="today"] .fam-who .chip, .bottom-bar .badge');
      await expect(guardian.locator('[data-block="today"] .fam-who')).toHaveScreenshot('guardian-child.png');
      await expect(guardian.locator('.bottom-bar')).toHaveScreenshot('guardian-bar.png');
      await guardian.context().close();
    }
  });
});
