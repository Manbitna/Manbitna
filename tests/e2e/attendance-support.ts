import { expect, type Browser, type Page } from '@playwright/test';
import { AMINA, YUSUF, sessionCookies } from './auth/support';
import { portOf, withLock } from './locks';

type RegisterFixture = { href: string; unmarkedIds: string[]; dir: 'rtl' | 'ltr'; teacherEmail: string };
type OneOffRegister = RegisterFixture & { officeCookies: Awaited<ReturnType<typeof sessionCookies>> };

// Submitting is permanent. Give each final-submit scenario its own one-off session in the
// per-session school, so it cannot consume the only ordinary fixture on a weekend.
export async function withOneOffRegister(
  browser: Browser,
  page: Page,
  baseURL: string,
  start: '00:05' | '00:20',
  run: (fixture: OneOffRegister) => Promise<void>,
): Promise<void> {
  await withLock(portOf(baseURL), 'nour-settings', async () => {
    const teacher = '01930000-0000-7000-8000-000000003012';
    const director = '01930000-0000-7000-8000-000000003011';
    const bearer = async (email: string) => {
      const cookies = await sessionCookies(browser, baseURL, email);
      return { cookies, headers: { authorization: `Bearer ${cookies.find(c => c.name === '__Host-mb_session')!.value}` } };
    };
    const day = new Intl.DateTimeFormat('sv-SE', {
      timeZone: 'Europe/Paris', year: 'numeric', month: '2-digit', day: '2-digit',
    }).format(new Date());
    const office = await bearer('director@nour.example.test');
    const officeApi = `/api/v1/m/${director}`;
    const draft = await page.request.post(`${officeApi}/session-changes`, {
      headers: office.headers,
      data: {
        kind: 'add', reason: 'Séance fictive pour vérifier le registre',
        group_id: '01930000-0000-7000-8000-0000000c0031',
        teacher_id: '01930000-0000-7000-8000-0000000b0031',
        session_date: day, start_time: start, end_time: start === '00:05' ? '00:15' : '00:30',
      },
    });
    expect(draft.status(), await draft.text()).toBe(201);
    const publish = await page.request.post(`${officeApi}/changes/publish`, {
      headers: office.headers, data: { session_change_ids: [(await draft.json()).id] },
    });
    expect(publish.status(), await publish.text()).toBe(200);
    const t = await bearer(YUSUF);
    const response = await page.request.get(`/api/v1/m/${teacher}/registers/mine`, { headers: t.headers });
    expect(response.status()).toBe(200);
    const { items } = await response.json();
    const item = items.find((r: { session: { session_date: string; start_time: string } }) =>
      r.session.session_date === day && r.session.start_time === start);
    expect(item?.can_write).toBe(true);
    const href = `/s/nour/teacher/sessions/${item.session.id}/register`;
    await page.context().addCookies(t.cookies);
    await page.goto('/s/nour/teacher/registers');
    await page.locator(`[data-testid="my-register-row"] a[href="${href}"]`).click();
    const unmarkedIds = await page.locator('[data-student-row]').evaluateAll(rows =>
      rows.map(row => (row as HTMLElement).dataset.studentId!));
    await run({ href, unmarkedIds, dir: 'ltr', teacherEmail: YUSUF, officeCookies: office.cookies });
  });
}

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
          await run({ href, unmarkedIds, dir: school === 'nour' ? 'ltr' : 'rtl', teacherEmail: email });
          return;
        }
      }
      throw new Error('The seeded teachers have no started, writable register with unmarked pupils');
    }),
  );
}
