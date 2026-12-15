// Every link to a session from the office pages lands on the session page (feature 027 FR-007). A link that only
// exists is not enough: each one is requested and must answer 200 on the register route.
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

const ROOT = '/s/sidr/director';

test.describe('027: session links from the office pages', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('weekly overview, group week, today, late list, search and week list all open a session page', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const page = await ctx.newPage();
    const hrefs = new Map<string, string>();
    const collect = async (from: string, selector: string) => {
      const found = await page.locator(selector).evaluateAll((a) => a.map((x) => (x as HTMLAnchorElement).getAttribute('href') ?? ''));
      const own = [...new Set(found.filter((h) => /\/sessions\/[0-9a-f-]{36}/.test(h)))].slice(0, 6);
      expect(own.length, `${from} lists sessions`).toBeGreaterThan(0);
      own.forEach((h) => hrefs.set(h, from));
    };

    await page.goto(`${ROOT}/office/timetables`);
    await collect('overview', '[data-testid=overview-lesson]');
    await page.getByTestId('overview-many').first().click();
    await collect('overview pick', '[data-testid=overview-pick-row] a.of-link');

    await page.goto(`${ROOT}/office/groups`);
    const group = await page.locator('a[href*="/office/groups/"]').evaluateAll((a) => a.map((x) => x.getAttribute('href')!).find((h) => /groups\/[0-9a-f-]{36}$/.test(h)));
    await page.goto(`${group}/timetable`);
    await collect('group week', '.wg-wrap a[href*="/sessions/"]');

    await page.goto(`${ROOT}/office/today`);
    await collect('today', '[data-testid=session-open]');
    await page.goto(`${ROOT}/office/sessions`);
    await collect('search', '[data-testid=session-open]');
    await page.goto(`${ROOT}/office/sessions/week`);
    await collect('sessions week', '.wg-wrap a[href*="/sessions/"]');
    await page.goto(`${ROOT}/registers/outstanding`);
    if (await page.getByTestId('outstanding-open').count()) await collect('late list', '[data-testid=outstanding-open]');

    for (const [href, from] of hrefs) {
      const res = await page.request.get(href);
      expect(res.status(), `${from}: ${href}`).toBe(200);
      expect(await res.text(), `${from}: ${href}`).toContain('data-testid="return-link"');
    }
  });
});
