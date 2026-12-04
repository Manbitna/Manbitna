import { expect, type Browser, type Page } from '@playwright/test';
import { AMINA, YUSUF, sessionCookies } from './auth/support';
import { portOf, withLock } from './locks';

type RegisterFixture = { href: string; unmarkedIds: string[]; dir: 'rtl' | 'ltr' };

// 004 US3 requires a started, writable register. Amina has no Friday/Saturday sessions;
// 013 FR-010's records table also lists future registers, which cannot be used for marking.
export async function withTeacherRegister(
  browser: Browser,
  page: Page,
  baseURL: string,
  run: (fixture: RegisterFixture) => Promise<void>,
): Promise<void> {
  await withLock(portOf(baseURL), 'nour-settings', () =>
    withLock(portOf(baseURL), 'attendance-register', async () => {
      const teachers = [
        [AMINA, 'sidr', '01930000-0000-7000-8000-000000003002'],
        [YUSUF, 'nour', '01930000-0000-7000-8000-000000003012'],
        ['khaled@sidr.example.test', 'sidr', '01930000-0000-7000-8000-0000000e0012'],
      ];
      for (const [email, school, membership] of teachers) {
        await page.context().clearCookies();
        const cookies = await sessionCookies(browser, baseURL, email);
        await page.context().addCookies(cookies);
        const token = cookies.find(cookie => cookie.name === '__Host-mb_session')!.value;
        const headers = { authorization: `Bearer ${token}` };
        const api = `/api/v1/m/${membership}`;
        const response = await page.request.get(`${api}/registers/mine`, { headers });
        expect(response.ok()).toBe(true);
        const { items } = await response.json();
        for (const item of items.filter((item: { can_write: boolean; roster_size: number }) => item.can_write && item.roster_size > 0)) {
          const register = await page.request.get(`${api}/sessions/${item.session.id}/register`, { headers });
          if (!register.ok()) {
            expect((await register.json()).code).toBe('session_in_future');
            continue;
          }
          const view = await register.json();
          const unmarkedIds = view.roster.filter((p: { mark: string | null }) => p.mark === null)
            .map((p: { student_id: string }) => p.student_id);
          if (!view.can.write || !unmarkedIds.length) continue;
          const href = `/s/${school}/teacher/sessions/${item.session.id}/register`;
          await page.goto(`/s/${school}/teacher/registers`);
          await expect(page.getByTestId('my-registers-list')).toHaveAttribute('data-record-layout', 'state');
          await page.locator(`[data-testid="my-register-row"] a[href="${href}"]`).click();
          await run({ href, unmarkedIds, dir: school === 'nour' ? 'ltr' : 'rtl' });
          return;
        }
      }
      throw new Error('The seeded teachers have no started, writable register with unmarked pupils');
    }),
  );
}
