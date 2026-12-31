import { expect, request, type Browser, type Page, type Cookie } from '@playwright/test';
import { AMINA, YUSUF, sessionCookies } from './auth/support';
import { portOf, withLock } from './locks';

type RegisterFixture = { href: string; unmarkedIds: string[]; dir: 'rtl' | 'ltr'; teacherEmail: string; started: boolean; hasMarks: boolean };
type OneOffRegister = RegisterFixture & { officeCookies: Awaited<ReturnType<typeof sessionCookies>> };

export async function registerSessionCookies(browser: Browser, baseURL: string, email: string, renew = false): Promise<Cookie[]> {
  if (browser.browserType().name() !== 'webkit' || new URL(baseURL).protocol !== 'https:') {
    return sessionCookies(browser, baseURL, email);
  }
  // Keep the HTTPS Safari journey authenticated without opening a second automation context for OTP.
  return withLock(portOf(baseURL), 'register-signin', async () => {
    const key = `${baseURL}|${email}`;
    if (!renew && fixtureSessions.has(key)) return fixtureSessions.get(key)!;
    const jar = await request.newContext({ baseURL, extraHTTPHeaders: { origin: new URL(baseURL).origin } });
    try {
      const readCodes = async () => {
        const outbox = await jar.get('/dev/outbox', { timeout: 5_000 });
        const mails: Array<{ to: string; text: string }> = await outbox.json();
        return mails.filter(mail => mail.to === email).flatMap(mail => {
          const code = /\b\d{6}\b/.exec(mail.text)?.[0];
          return code ? [code] : [];
        });
      };
      const count = (await readCodes()).length;
      const start = await jar.post('/sign-in', { form: { email }, maxRedirects: 0 });
      expect(start.status()).toBe(303);
      await expect.poll(async () => (await readCodes()).length).toBeGreaterThan(count);
      const code = (await readCodes()).at(-1)!;
      const attempt = await jar.post('/sign-in/code', { form: { email, code }, maxRedirects: 0 });
      expect(attempt.status()).toBe(303);
      const { cookies } = await jar.storageState();
      expect(cookies.some(c => c.name === '__Host-mb_session' && c.secure && c.httpOnly)).toBe(true);
      fixtureSessions.set(key, cookies);
      return cookies;
    } finally {
      await jar.dispose();
    }
  });
}

const fixtureSessions = new Map<string, Cookie[]>();

/** Clears a mark a test left, naming it (004 FR-026): the page's undo clears only what a fill marked. */
export async function clearMark(page: Page, baseURL: string, href: string, student: string, from: string): Promise<void> {
  const html = await (await page.request.get(href)).text();
  const reply = await page.request.post(`${href}/sync`, {
    headers: { origin: new URL(baseURL).origin, 'x-mb-register-scope': /data-queue-scope="([^"]+)"/.exec(html)![1] },
    data: { batch_id: crypto.randomUUID(), ops: [{ op_id: crypto.randomUUID(), student_id: student, mark: null, from_mark: from, marked_at: new Date().toISOString() }] },
  });
  expect(reply.status(), await reply.text()).toBe(200);
  expect((await reply.json()).conflicts).toEqual([]);
}

// Submitting is permanent. Give each final-submit scenario its own one-off session in the
// per-session school, so it cannot consume the only ordinary fixture on a weekend. Every scenario and
// project keeps a start of its own: they share one group, and a taken start answers slot_clash.
export async function withOneOffRegister(
  browser: Browser,
  page: Page,
  baseURL: string,
  start: '00:05' | '00:20' | '00:35' | '00:50' | '01:05' | '01:20' | '01:35' | '01:50' | '02:05' | '02:20' | '02:35' | '02:50' | '03:05',
  run: (fixture: OneOffRegister) => Promise<void>,
): Promise<void> {
  await withLock(portOf(baseURL), 'nour-settings', async () => {
    const teacher = '01930000-0000-7000-8000-000000003012';
    const director = '01930000-0000-7000-8000-000000003011';
    const bearer = async (email: string) => {
      const cookies = await registerSessionCookies(browser, baseURL, email);
      return { cookies, headers: { authorization: `Bearer ${cookies.find(c => c.name === '__Host-mb_session')!.value}` } };
    };
    const nowParis = new Intl.DateTimeFormat('sv-SE', {
      timeZone: 'Europe/Paris', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hour12: false,
    }).format(new Date());
    const [day, nowHHMM] = nowParis.split(' ');
    const office = await bearer('director@nour.example.test');
    const officeApi = `/api/v1/m/${director}`;
    const t = await bearer(YUSUF);
    const findItem = async () => {
      const response = await page.request.get(`/api/v1/m/${teacher}/registers/mine`, { headers: t.headers });
      expect(response.status()).toBe(200);
      const { items } = await response.json();
      return items.find((r: { session: { session_date: string; start_time: string }; can_write: boolean }) =>
        r.session.session_date === day && r.session.start_time === start);
    };
    let item = await findItem();
    if (!item) {
      const draft = await page.request.post(`${officeApi}/session-changes`, {
        headers: office.headers,
        data: {
          kind: 'add', reason: 'Séance fictive pour vérifier le registre',
          group_id: '01930000-0000-7000-8000-0000000c0031',
          teacher_id: '01930000-0000-7000-8000-0000000b0031',
          session_date: day, start_time: start,
          end_time: { '00:05': '00:15', '00:20': '00:30', '00:35': '00:45', '00:50': '01:00', '01:05': '01:15', '01:20': '01:30', '01:35': '01:45', '01:50': '02:00', '02:05': '02:15', '02:20': '02:30', '02:35': '02:45', '02:50': '03:00', '03:05': '03:15' }[start],
        },
      });
      expect(draft.status(), await draft.text()).toBe(201);
      const publish = await page.request.post(`${officeApi}/changes/publish`, {
        headers: office.headers, data: { session_change_ids: [(await draft.json()).id] },
      });
      expect(publish.status(), await publish.text()).toBe(200);
      item = await findItem();
    }
    expect(item?.can_write).toBe(true);
    const href = `/s/nour/teacher/sessions/${item.session.id}/register`;
    await page.context().addCookies(t.cookies);
    await page.goto(nowHHMM >= start ? '/s/nour/teacher/registers' : '/s/nour/teacher/registers?view=upcoming');
    await page.locator(`[data-testid="my-register-row"] a[href="${href}"]`).click();
    const roster = page.getByTestId('register-form').locator('[data-student-row]');
    await expect(roster.first()).toBeVisible();
    const unmarkedIds = await roster.evaluateAll(rows =>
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
        const cookies = await registerSessionCookies(browser, baseURL, email);
        await page.context().addCookies(cookies);
        const token = cookies.find(cookie => cookie.name === '__Host-mb_session')!.value;
        const headers = { authorization: `Bearer ${token}` };
        const api = `/api/v1/m/${membership}`;
        const response = await page.request.get(`${api}/registers/mine`, { headers });
        expect(response.ok()).toBe(true);
        const { items } = await response.json();
        const nowParis = new Intl.DateTimeFormat('sv-SE', {
          timeZone: 'Europe/Paris', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hour12: false,
        }).format(new Date());
        const candidates = items.filter((item: { can_write: boolean; roster_size: number }) => item.can_write && item.roster_size > 0);
        // Prefer a session that has already started over a later-today upcoming one.
        candidates.sort((a: { session: { session_date: string; start_time: string } }, b: { session: { session_date: string; start_time: string } }) => {
          const sa = `${a.session.session_date} ${a.session.start_time}` <= nowParis ? 0 : 1;
          const sb = `${b.session.session_date} ${b.session.start_time}` <= nowParis ? 0 : 1;
          return sa - sb;
        });
        for (const item of candidates) {
          const register = await page.request.get(`${api}/sessions/${item.session.id}/register`, { headers });
          if (!register.ok()) {
            expect((await register.json()).code).toBe('session_in_future');
            continue;
          }
          const view = await register.json();
          const hasMarks = view.roster.some((p: { mark: string | null }) => p.mark !== null);
          const unmarkedIds = view.roster.filter((p: { mark: string | null }) => p.mark === null)
            .map((p: { student_id: string }) => p.student_id);
          if (!view.can.write || !unmarkedIds.length) continue;
          const href = `/s/${school}/teacher/sessions/${item.session.id}/register`;
          const started = `${item.session.session_date} ${item.session.start_time}` <= nowParis;
          await page.goto(started ? `/s/${school}/teacher/registers` : `/s/${school}/teacher/registers?view=upcoming`);
          await expect(page.getByTestId('my-registers-list').getByTestId('data-view')).toBeVisible();
          await page.locator(`[data-testid="my-register-row"] a[href="${href}"]`).click();
          await run({ href, unmarkedIds, dir: school === 'nour' ? 'ltr' : 'rtl', teacherEmail: email, started, hasMarks });
          return;
        }
      }
      throw new Error('The seeded teachers have no started, writable register with unmarked pupils');
    }),
  );
}
