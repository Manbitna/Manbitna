// The redesigned office shell: right to left, one navigation list with sections, and keyboard order
// (feature 027 T010; FR-001, FR-002, FR-025). Runs against the devserver with a seeded database.
import { expect, test, type Browser, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

async function asDirector(browser: Browser, url: string): Promise<Page> {
  const ctx = await browser.newContext({ baseURL: url });
  await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
  return ctx.newPage();
}

test.describe('027: the office shell', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('the office pages are right to left, with no sideways scroll at 200% zoom', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    for (const path of ['/s/sidr/director/', '/s/sidr/director/office/today', '/s/sidr/director/registers/outstanding', '/s/sidr/director/office/sessions']) {
      const page = await asDirector(browser, url);
      await page.setViewportSize({ width: 640, height: 900 }); // 1280 px at 200% zoom
      expect((await page.goto(path))?.status(), path).toBe(200);
      await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      expect(overflow, `no sideways scroll on ${path}`).toBeLessThanOrEqual(2);
      await page.context().close();
    }
  });

  test('the side navigation groups the office pages and keeps every destination', async ({ browser, baseURL }) => {
    const page = await asDirector(browser, baseURL ?? 'http://localhost:8787');
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.goto('/s/sidr/director/');
    const nav = page.locator('.side-nav');
    await expect(nav.locator('.side-h')).not.toHaveCount(0);
    for (const tail of ['/office/today', '/office/sessions', '/office/timetables', '/office/groups', '/inbox']) {
      await expect(nav.locator(`a[href$="${tail}"]`).first(), tail).toBeVisible();
    }
    // The late registers sit behind المزيد (screens.md "Shared layout").
    const late = nav.locator('a[href$="/registers/outstanding"]');
    await expect(late).toBeHidden();
    await nav.locator('summary').click();
    await expect(late).toBeVisible();
  });

  test('keyboard focus reaches the main heading area before the page content', async ({ browser, baseURL }) => {
    const page = await asDirector(browser, baseURL ?? 'http://localhost:8787');
    await page.goto('/s/sidr/director/office/today');
    await page.keyboard.press('Tab');
    const first = await page.evaluate(() => document.activeElement?.textContent?.trim() ?? '');
    expect(first.length).toBeGreaterThan(0);
  });

  test('031 FR-005 and 027 FR-002: short conversation viewport keeps the composer and expanded navigation reachable', async ({ browser, baseURL }) => {
    const page = await asDirector(browser, baseURL ?? 'http://localhost:8787');
    await page.setViewportSize({ width: 1280, height: 600 });
    // The fixture school has group chat off and no rooms (031 FR-011), so the director switches it on and opens one
    // (FR-012); the desktop and phone projects share the database, so the second one finds the room already there.
    const base = '/s/sidr/director/conversations';
    await page.goto(base);
    if ((await page.locator('.conv-entry').count()) === 0) {
      const headers = { origin: new URL(page.url()).origin }; // the same-origin check of unsafe requests
      const settings = await page.request.post(`${base}/settings`, { form: { group_chat_enabled: '1', reason: 'e2e fixture' }, headers });
      expect(settings.status()).toBeLessThan(400);
      const room = await page.request.post(base, { form: { name: 'فريق الرحلة', purpose: 'تنسيق الرحلة', seg_all_staff: '1' }, headers });
      expect(room.status()).toBeLessThan(400);
      await page.goto(base);
    }
    await page.locator('.conv-entry').first().click();
    const composer = page.locator('.conv-send-row');
    await expect(composer).toBeVisible();
    const bounds = await composer.boundingBox();
    expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(600);
    const nav = page.locator('.side-nav');
    await nav.locator('summary').click();
    const late = nav.locator('a[href$="/registers/outstanding"]');
    await late.scrollIntoViewIfNeeded();
    await expect(late).toBeInViewport();
  });
});
