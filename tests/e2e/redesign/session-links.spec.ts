// Every link to a session from the office pages lands on the session page (feature 027 FR-007). A link that only
// exists is not enough: each one is requested and must answer 200 on the register route.
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { withOneOffRegister } from '../attendance-support';
import { toNextWeek } from '../week';
import type { Page } from '@playwright/test';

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

    await page.goto(`${ROOT}/office/timetables/regular`);
    await expect(page.getByTestId('week-axis')).toBeVisible();
    const collectLessonRegisters = async (from: string, selector: string) => {
      const found = await page.locator(selector).evaluateAll((a) => a.map((x) => (x as HTMLAnchorElement).getAttribute('href') ?? ''));
      const lessonLinks = [...new Set(found.filter((h) => /\/timetable-lessons\/[0-9a-f-]{36}/.test(h)))].slice(0, 4);
      expect(lessonLinks.length, `${from} lists lesson links`).toBeGreaterThan(0);
      for (const link of lessonLinks) {
        const res = await page.request.get(link);
        expect(res.status(), `${from}: ${link}`).toBe(200);
        const html = await res.text();
        const match = html.match(/href="([^"]*\/sessions\/[0-9a-f-]{36}\/register[^"]*)"[^>]*data-testid="lesson-open"/);
        if (match) hrefs.set(match[1].replace(/&amp;/g, '&'), from);
      }
    };
    if (await page.locator('.wg-lesson[href*="/timetable-lessons/"]').count()) {
      await collectLessonRegisters('regular overview', '.wg-lesson');
    }
    if (await page.getByTestId('overview-cluster').count()) {
      await page.getByTestId('overview-cluster').first().click();
      await expect(page.getByTestId('cluster-dialog')).toBeVisible();
      await collectLessonRegisters('cluster dialog', '[data-testid=cluster-row]');
    }

    await page.goto(`${ROOT}/office/groups`);
    const group = await page.locator('a[href*="/office/groups/"]').evaluateAll((a) => a.map((x) => x.getAttribute('href')!).find((h) => /groups\/[0-9a-f-]{36}$/.test(h)));
    await page.goto(`${group}/timetable`);
    await expect(page.getByTestId('week-axis')).toBeVisible();
    await toNextWeek(page);
    await collectLessonRegisters('group week', '.wg-lesson');

    await page.goto(`${ROOT}/office/today`);
    // Today has no lesson on a weekend (Friday and Saturday at Sidr).
    if (await page.locator('[data-testid=session-row] a.dv-id').count()) await collect('today', '[data-testid=session-row] a.dv-id');
    // A week from today: today alone has no lesson on a weekend.
    const day = (n: number) => new Date(Date.now() + n * 86_400_000).toISOString().slice(0, 10);
    await page.goto(`${ROOT}/office/sessions?from=${day(0)}&from_to=${day(7)}`);
    await collect('search', '[data-testid=session-row] a.dv-id');
    await page.goto(`${ROOT}/registers/outstanding?view=week`);
    if (await page.locator('tbody .dv-r a.dv-id').count()) await collect('late list', 'tbody .dv-r a.dv-id');

    for (const [href, from] of hrefs) {
      const res = await page.request.get(href);
      expect(res.status(), `${from}: ${href}`).toBe(200);
      expect(await res.text(), `${from}: ${href}`).toContain('data-testid="return-link"');
    }
  });
});

// Every same-origin link and form action on a page must resolve to something: a link is requested with GET, a form
// action too (a POST-only route answers 405, a missing one 404).
async function crawl(page: Page, label: string, scope = 'body') {
  const found = await page.locator(scope).evaluate((root) => {
    const own = location.origin;
    const out: string[] = [];
    root.querySelectorAll('a[href], form[action], button[formaction]').forEach((el) => {
      const raw = el.getAttribute('href') ?? el.getAttribute('action') ?? el.getAttribute('formaction') ?? '';
      if (!raw || raw.startsWith('#') || /^(mailto|tel|javascript|blob|data):/.test(raw)) return;
      const u = new URL(raw, location.href);
      if (u.origin === own && !/sign-out|logout/.test(u.pathname)) out.push(u.pathname + u.search);
    });
    return [...new Set(out)];
  });
  expect(found.length, `${label} has links`).toBeGreaterThan(0);
  const dead: string[] = [];
  for (const href of found.slice(0, 120)) {
    const res = await page.request.get(href, { maxRedirects: 0 });
    if (res.status() === 404) dead.push(href);
  }
  expect(dead, `${label}: links and actions that answer 404`).toEqual([]);
}

test.describe('027: no internal link or form action on the office pages is dead', () => {
  test.setTimeout(240_000);
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('home, today, late list, search, overview and group week', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const ctx = await browser.newContext({ baseURL: url });
    await ctx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const page = await ctx.newPage();
    for (const [label, path] of [['home', `${ROOT}/`], ['today', `${ROOT}/office/today`], ['late list', `${ROOT}/registers/outstanding`], ['search', `${ROOT}/office/sessions`], ['week', `${ROOT}/office/timetables`], ['overview', `${ROOT}/office/timetables/regular`], ['calendar years', `${ROOT}/office/calendar`], ['calendar exceptions', `${ROOT}/office/calendar?tab=exceptions`], ['calendar programmes', `${ROOT}/office/calendar?tab=programmes`], ['calendar rooms', `${ROOT}/office/calendar?tab=rooms`], ['messages', `${ROOT}/inbox`], ['drafts', `${ROOT}/inbox/drafts`], ['threads', `${ROOT}/inbox/threads`], ['groups', `${ROOT}/office/groups`]]) {
      await page.goto(path);
      await crawl(page, label);
    }
    await page.goto(`${ROOT}/office/timetables/regular`);
    if (await page.getByTestId('overview-cluster').count()) {
      await page.getByTestId('overview-cluster').first().click();
      await expect(page.getByTestId('cluster-dialog')).toBeVisible();
      await crawl(page, 'cluster dialog');
    }
    await page.goto(`${ROOT}/office/groups`);
    const group = await page.locator('a[href*="/office/groups/"]').evaluateAll((a) => a.map((x) => x.getAttribute('href')!).find((h) => /groups\/[0-9a-f-]{36}$/.test(h)));
    await page.goto(`${group}/timetable`);
    await crawl(page, 'group week');
    await page.goto(group!);
    await crawl(page, 'group page');
  });

  test('a writable, a submitted, a cancelled and an upcoming session page', async ({ browser, baseURL }, info) => {
    const url = baseURL ?? 'http://localhost:8787';
    const [a, b] = info.project.name === 'phone' ? (['01:20', '01:35'] as const) : (['00:50', '01:05'] as const);
    const open = async (cookies: Awaited<ReturnType<typeof sessionCookies>>) => {
      const ctx = await browser.newContext({ baseURL: url });
      await ctx.addCookies(cookies);
      return ctx.newPage();
    };
    await withOneOffRegister(browser, await (await browser.newContext({ baseURL: url })).newPage(), url, a, async ({ href, officeCookies }) => {
      const page = await open(officeCookies!);
      const office = href.replace('/teacher/', '/director/');
      await page.goto(office);
      await expect(page.getByTestId('register-form')).toBeVisible();
      await crawl(page, 'writable session');
      await page.getByTestId('btn-mark-remaining').click({ force: true });
      await page.getByTestId('btn-review').click({ force: true });
      await page.getByTestId('btn-confirm-submit').click({ force: true });
      await expect(page.getByTestId('register-submitter')).toBeVisible();
      await crawl(page, 'submitted session');
    });
    await withOneOffRegister(browser, await (await browser.newContext({ baseURL: url })).newPage(), url, b, async ({ href, officeCookies }) => {
      const page = await open(officeCookies!);
      const id = href.match(/sessions\/([0-9a-f-]+)\/register/)![1];
      await page.goto(`/s/nour/director/office/sessions/${id}/change`);
      await crawl(page, 'management page');
      await page.goto(`/s/nour/director/sessions/${id}/cancel`);
      await expect(page.getByTestId('session-cancel-form')).toBeVisible();
      await crawl(page, 'cancel confirmation');
      await page.locator('input[name=reason][value=other]').check();
      await page.locator('input[name=reason_text]').fill('اختبار الروابط');
      for (const box of await page.locator('input[name=ask_guardians]').all()) await box.uncheck();
      await page.getByTestId('btn-confirm-cancel').click();
      await expect(page.getByTestId('session-cancelled')).toBeVisible();
      await crawl(page, 'cancelled session');
      // A fortnight ahead, so the list has a session whichever weekday the suite runs on.
      const day = (n: number) => new Date(Date.now() + n * 864e5).toISOString().slice(0, 10);
      await page.goto(`/s/nour/director/office/sessions?from=${day(2)}&from_to=${day(16)}`);
      await expect(page.locator('[data-testid=session-row] a.dv-id').first()).toBeVisible({ timeout: 15_000 });
      const upcoming = await page.locator('[data-testid=session-row] a.dv-id').first().getAttribute('href');
      expect(upcoming, 'next week has a session').toBeTruthy();
      {
        await page.goto(upcoming);
        await expect(page.getByTestId('session-upcoming')).toBeVisible();
        await crawl(page, 'upcoming session');
      }
    });
  });
});
