// Cache-Control: private, no-store and CSP checks on 004 pages (feature 004 Polish T154).
import { expect, test } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

test.describe('004 Polish: Cache-Control and CSP headers', () => {
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('004 web pages return Cache-Control: private, no-store and strict CSP', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const cases: Array<[string, string]> = [
      [DIRECTOR, '/s/sidr/director/absences'],
      [DIRECTOR, '/s/sidr/director/cover'],
      [DIRECTOR, '/s/sidr/director/registers/outstanding'],
      [DIRECTOR, '/s/sidr/director/attendance/absent'],
      [DIRECTOR, '/s/sidr/director/admin/attendance-settings'],
      [AMINA, '/s/sidr/teacher/registers'],
      [AMINA, '/s/sidr/teacher/absences'],
    ];
    for (const [email, path] of cases) {
      const ctx = await browser.newContext({ baseURL: url });
      await ctx.addCookies(await sessionCookies(browser, url, email));
      const page = await ctx.newPage();
      const res = await page.goto(path);
      expect(res).not.toBeNull();
      const cc = (res!.headers()['cache-control'] || '').toLowerCase();
      expect(cc, `${path} must set private, no-store`).toContain('private');
      expect(cc, `${path} must set no-store`).toContain('no-store');
      const csp = res!.headers()['content-security-policy'] || '';
      expect(csp, `${path} must carry CSP`).toContain("default-src 'self'");
      await ctx.close();
    }
  });
});
