// Offline register spec for phone (Chromium) and webkit (iPhone Safari) (feature 004 US3 T088; V15, V16, V33).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { randomUUID } from 'node:crypto';
import { expect, test, type Response, type Route } from '@playwright/test';
import { needsDatabase } from './auth/support';
import { clearMark, registerSessionCookies, withOneOffRegister, withTeacherRegister } from './attendance-support';

const scenario = JSON.parse(readFileSync(join(process.cwd(), 'tests/fixtures/attendance/offline-scenario.json'), 'utf8'));

test.describe('004 US3: offline register island & service worker', () => {
  test.setTimeout(90_000);
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('offline marks survive disconnection and show saved_local until reconnect', async ({ browser, baseURL }, info) => {
    expect(scenario.steps.length).toBeGreaterThanOrEqual(5);
    const url = baseURL ?? 'http://localhost:8787';
    // WebKit neither stores nor sends the Secure `__Host-` session cookie over plain http://localhost
    // (Chromium treats localhost as secure), so no teacher can be signed in there. Before 013 this
    // case passed without opening a register; it is skipped explicitly until the suite runs over https.
    test.skip(browser.browserType().name() === 'webkit' && new URL(url).protocol === 'http:', 'WebKit drops Secure cookies on http://localhost');
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
    const page = await ctx.newPage();
    try {
      await withTeacherRegister(browser, page, url, async ({ href, unmarkedIds }) => {
        await expect(page.locator('[data-mb-register]')).toBeVisible();
        const btnRem = page.getByTestId('btn-mark-remaining');
        await expect(btnRem).toBeVisible();
        await ctx.setOffline(true);
        try {
          await btnRem.click();
          await expect(page.getByTestId('sync-indicator-top')).toHaveAttribute('data-sync-state', 'saved_local');
          for (const id of unmarkedIds) await expect(page.locator(`input[name="mark_${id}"][value="present"]`)).toBeChecked();
          const [synced] = await Promise.all([
            page.waitForResponse((response) => response.url().endsWith(`${href}/sync`) && response.request().method() === 'POST'),
            ctx.setOffline(false),
          ]);
          expect(synced.status()).toBe(200);
          await expect(page.getByTestId('sync-indicator-top')).toHaveAttribute('data-sync-state', 'sent');
          await page.reload();
          for (const id of unmarkedIds) await expect(page.locator(`input[name="mark_${id}"][value="present"]`)).toBeChecked();
        } finally {
          await ctx.setOffline(false);
          const cleared = await page.request.post(`${href}/clear`, {
            form: { student_ids: unmarkedIds.join(',') },
            headers: { origin: new URL(url).origin },
            maxRedirects: 0,
          });
          expect(cleared.status()).toBe(303);
        }
      });
    } finally {
      await ctx.close();
    }
  });

  test('004 FR-026/027: an acknowledged absence survives an offline reload, a fill and a submission', async ({ browser, baseURL }, info) => {
    const url = baseURL!;
    test.skip(browser.browserType().name() !== 'chromium', 'Needs an offline service worker reload over http://localhost');
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
    const page = await ctx.newPage();
    try {
      await withOneOffRegister(browser, page, url, '02:05', async ({ href, unmarkedIds }) => {
        const indicator = page.getByTestId('sync-indicator-top');
        const [pupil, other] = unmarkedIds;
        const radio = (id: string, mark: string) => page.locator(`input[name="mark_${id}"][value="${mark}"]`);
        await expect.poll(() => page.evaluate(() => Boolean(navigator.serviceWorker.controller)), { timeout: 15_000 }).toBe(true);
        await page.reload();
        await radio(pupil, 'absent').check();
        await expect(indicator).toHaveAttribute('data-sync-state', 'sent');
        // The receipt alone must be enough: the connection may drop before the kept page is refreshed.
        await ctx.setOffline(true);
        await page.reload();
        await expect(radio(pupil, 'absent')).toBeChecked();
        // Another device marks a pupil this page still shows unmarked.
        const other_device = await browser.newContext({ baseURL: url });
        await other_device.addCookies(await ctx.cookies());
        const scope = await page.locator('[data-mb-register]').getAttribute('data-queue-scope');
        const elsewhere = await other_device.request.post(`${href}/sync`, {
          headers: { origin: new URL(url).origin, 'x-mb-register-scope': scope! },
          data: { batch_id: randomUUID(), ops: [{ op_id: randomUUID(), student_id: other, mark: 'late', marked_at: new Date().toISOString() }] },
        });
        expect(elsewhere.status(), await elsewhere.text()).toBe(200);
        await other_device.close();

        const name = await page.locator(`[data-student-id="${other}"] .att-reg-name strong`).innerText();
        // The fill is sealed and lost on its way, so the submission waits behind it as a batch of its own:
        // the conflict of the first must stop the second.
        await ctx.route(`**${href}/sync`, route => route.abort(), { times: 1 });
        await ctx.setOffline(false);
        const lost = page.waitForEvent('requestfailed', r => r.url().endsWith(`${href}/sync`));
        await page.getByTestId('btn-mark-remaining').click();
        await lost;
        await page.getByTestId('btn-submit-register').click();
        // The register is not final yet: the pupil is named and shows the school's mark.
        await expect(page.getByTestId('register-banner')).toContainText(name);
        await expect(radio(other, 'late')).toBeChecked();
        await expect(page.getByTestId('btn-submit-register')).toBeVisible();
        await page.getByTestId('btn-submit-register').click();
        const readonly = page.getByTestId('roster-readonly');
        await expect(readonly).toBeVisible();
        await expect(readonly.locator(`[data-student-id="${pupil}"]`)).toHaveAttribute('data-effective-mark', 'absent');
        await expect(readonly.locator(`[data-student-id="${other}"]`)).toHaveAttribute('data-effective-mark', 'late');
      });
    } finally {
      await ctx.close();
    }
  });

  test('004 FR-026: changing one\'s own mark twice, and undoing a fill, is never a conflict', async ({ browser, baseURL }, info) => {
    const url = baseURL!;
    test.skip(browser.browserType().name() === 'webkit' && new URL(url).protocol === 'http:', 'WebKit drops Secure cookies on http://localhost');
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
    const page = await ctx.newPage();
    try {
      await withOneOffRegister(browser, page, url, '02:20', async ({ href, unmarkedIds }) => {
        const pupil = unmarkedIds[0];
        const conflicts: unknown[] = [];
        page.on('response', async r => { if (r.url().endsWith(`${href}/sync`) && r.ok()) conflicts.push(...(await r.json()).conflicts); });
        const radio = (mark: string) => page.locator(`input[name="mark_${pupil}"][value="${mark}"]`);
        const indicator = page.getByTestId('sync-indicator-top');
        // Two taps before the first is sent, one more while it is on its way, then one after the receipt.
        let release = () => {};
        const held = new Promise<void>(done => { release = done; });
        await ctx.route(`**${href}/sync`, async route => { await held; await route.continue(); }, { times: 1 });
        await radio('absent').check();
        await radio('late').check();
        await expect(indicator).toHaveAttribute('data-sync-state', 'sending');
        await radio('absent').check();
        release();
        // The last tap has its receipt when the school holds it.
        const schoolHolds = (mark: string) => expect.poll(async () =>
          new RegExp(`name="mark_${pupil}" value="${mark}" checked`).test(await (await page.request.get(href)).text())).toBe(true);
        await schoolHolds('absent');
        await radio('present').check();
        await schoolHolds('present');
        // The same offline.
        await ctx.setOffline(true);
        await radio('late').check();
        await page.reload();
        await radio('absent').check();
        await page.getByTestId('btn-mark-remaining').click();
        const synced = () => page.waitForResponse(r => r.url().endsWith(`${href}/sync`) && r.ok());
        await Promise.all([synced(), ctx.setOffline(false)]);
        await schoolHolds('absent');
        const [undone] = await Promise.all([synced(), page.locator('[data-undo-remaining]').click()]);
        expect((await undone.json()).applied).toHaveLength(unmarkedIds.length - 1);
        await expect(radio('absent')).toBeChecked();
        await expect(page.getByTestId('register-banner')).toBeHidden();
        expect(conflicts).toEqual([]);
      });
    } finally {
      await ctx.close();
    }
  });

  test('015 FR-001/024/025: an incomplete offline submission retains the marks for the next draft', async ({ browser, baseURL }, info) => {
    const url = baseURL!;
    test.skip(browser.browserType().name() === 'webkit' && new URL(url).protocol === 'http:', 'WebKit drops Secure cookies on http://localhost');
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url, timezoneId: 'Pacific/Honolulu' });
    const page = await ctx.newPage();
    try {
      await withOneOffRegister(browser, page, url, '00:05', async ({ href, unmarkedIds }) => {
        expect(unmarkedIds.length).toBeGreaterThan(1);
        const [pupil, missing] = unmarkedIds;
        const mark = page.locator(`input[name="mark_${pupil}"][value="absent"]`);
        // 040 adds a «ملاحظة» link inside .att-reg-name; the pupil's name is its <strong>.
        const missingName = await page.locator(`[data-student-id="${missing}"] .att-reg-name strong`).innerText();
        const submit = page.getByTestId('btn-submit-register');
        const indicator = page.getByTestId('sync-indicator-top');
        const isSync = (response: { url(): string }) => new URL(response.url()).pathname === `${href}/sync`;
        const isFinal = (response: Response) => isSync(response) && Boolean(response.request().postDataJSON().submit);
        await ctx.setOffline(true);
        await mark.check();
        await submit.click();
        await expect(indicator).toHaveAttribute('data-sync-state', 'saved_local');
        await expect(indicator).toHaveText((await page.locator('[data-mb-register]').getAttribute('data-t-sub-local'))!);
        await expect(submit).toBeVisible();
        const [rejected] = await Promise.all([page.waitForResponse(isFinal), ctx.setOffline(false)]);
        expect(rejected.status()).toBe(422);
        expect(rejected.headers()['content-type']).toContain('application/problem+json');
        expect(await rejected.json()).toMatchObject({ code: 'roster_incomplete', missing: expect.arrayContaining([missing]) });
        await expect(page.getByTestId('register-banner')).toContainText(missingName);

        const repeated: string[] = [];
        const observe = (request: { url(): string }) => {
          if (isSync(request)) repeated.push(request.url());
        };
        page.on('request', observe);
        await page.reload();
        await expect(mark).toBeChecked();
        await expect(page.getByTestId('register-banner')).toContainText(missingName);
        await page.evaluate(() => window.dispatchEvent(new Event('online')));
        await expect(indicator).toHaveAttribute('data-sync-state', 'failed');
        expect(repeated).toEqual([]);
        page.off('request', observe);

        const [draft] = await Promise.all([
          page.waitForResponse(isSync),
          page.getByTestId('btn-mark-remaining').click(),
        ]);
        expect(draft.status()).toBe(200);
        const receipt = await draft.json();
        expect(receipt.register.status).toBe('in_progress');
        await expect(indicator).toHaveAttribute('data-sync-state', 'sent');
        const format = new Intl.DateTimeFormat('en-GB', {
          timeZone: 'Europe/Paris',
          hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
        });
        const localize = (value: string | number) => String(value).replace(/\d/g, d => '٠١٢٣٤٥٦٧٨٩'[Number(d)]);
        await expect(indicator).toContainText(localize(format.format(new Date(receipt.received_at))));
        await expect(submit).toBeEnabled();

        // Read a fresh server response, without the island or its local IndexedDB overlay.
        const server = await page.request.get(href);
        expect(server.ok()).toBe(true);
        expect(await server.text()).toMatch(new RegExp(`name="mark_${pupil}" value="absent" checked`));

        const [final] = await Promise.all([page.waitForResponse(isFinal), submit.click()]);
        expect(final.status()).toBe(200);
        const readonly = page.getByTestId('roster-readonly');
        await expect(readonly).toBeVisible();
        await expect(indicator).toHaveAttribute('data-sync-state', 'submitted');
        await expect(submit).toHaveCount(0);
        await page.reload();
        const total = await readonly.locator('[data-student-row]').count();
        expect(total).toBeGreaterThan(1);
        await expect(page.locator('[data-prog-marked]')).toHaveText(localize(total));
        await expect(page.locator('.att-prog [data-prog-rest]')).toHaveText((await page.locator('[data-mb-register]').getAttribute('data-t-done'))!);
        await expect(page.locator('.att-cells i[data-kind]')).toHaveCount(total);
        for (const mark of ['present', 'absent', 'late', 'excused']) {
          const count = await readonly.locator(`[data-effective-mark="${mark}"]`).count();
          await expect(page.locator(`.att-cells i[data-kind="${mark}"]`)).toHaveCount(count);
        }
      });
    } finally {
      await ctx.close();
    }
  });

  test('015 FR-025: a lost reply and expired sign-in leave the same sealed batch replayable', async ({ browser, baseURL }, info) => {
    const url = baseURL!;
    test.skip(browser.browserType().name() === 'webkit' && new URL(url).protocol === 'http:', 'WebKit drops Secure cookies on http://localhost');
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
    const page = await ctx.newPage();
    try {
      await withTeacherRegister(browser, page, url, async ({ href, unmarkedIds }) => {
        const pupil = unmarkedIds[0];
        const indicator = page.getByTestId('sync-indicator-top');
        const cookies = await ctx.cookies();
        const endpoint = `${href}/sync`;
        const requests: string[] = [];
        await ctx.route(`**${endpoint}`, async (route) => {
          requests.push(route.request().postData()!);
          if (requests.length === 1) {
            const committed = await route.fetch();
            expect(committed.status()).toBe(200);
            await ctx.clearCookies();
            await route.abort();
          } else {
            await route.continue();
          }
        });
        const mark = page.locator(`input[name="mark_${pupil}"][value="late"]`);
        try {
          const [failure] = await Promise.all([
            page.waitForResponse(r => r.url().endsWith(endpoint) && r.status() === 401),
            (async () => {
              await mark.check();
              await page.locator('[data-register-retry]').click();
            })(),
          ]);
          expect(failure.headers()['content-type']).toContain('application/problem+json');
          await expect(page.getByTestId('register-banner').locator('[data-register-action="auth"]')).toBeVisible();
          await expect(mark).toBeChecked();
          await ctx.addCookies(cookies);
          const [acked] = await Promise.all([
            page.waitForResponse(r => r.url().endsWith(endpoint) && r.ok()),
            page.locator('[data-register-retry]').click(),
          ]);
          expect(await acked.json()).toMatchObject({ replayed: true });
          await expect(indicator).toHaveAttribute('data-sync-state', 'sent');
          expect(requests.length).toBeGreaterThanOrEqual(3);
          expect(new Set(requests).size).toBe(1);
        } finally {
          await ctx.addCookies(cookies);
          await clearMark(page, url, href, pupil, 'late');
        }
      });
    } finally {
      await ctx.close();
    }
  });

  test('015: sign-out stops cached roster access without discarding pending work', async ({ browser, baseURL, request }, info) => {
    const url = baseURL!;
    test.skip(browser.browserType().name() === 'webkit' && new URL(url).protocol === 'http:', 'WebKit drops Secure cookies on http://localhost');
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
    const page = await ctx.newPage();
    try {
      await withTeacherRegister(browser, page, url, async ({ href, unmarkedIds, teacherEmail }) => {
        // A navigation after activation also covers engines that do not claim the loading page.
        await expect.poll(() => page.evaluate(async () =>
          (await navigator.serviceWorker.getRegistration())?.active?.state), { timeout: 15_000 }).toBe('activated');
        const warm = await page.goto(href);
        await expect.poll(() => page.evaluate(() => Boolean(navigator.serviceWorker.controller)), { timeout: 15_000 }).toBe(true);
        expect(warm?.fromServiceWorker()).toBe(true);
        expect(warm?.headers()['x-mb-register-scope']).toBeTruthy();
        await expect.poll(() => page.evaluate(async (path) => {
          const hit = await (await caches.open('registers-v2')).match(path);
          return Boolean(hit?.headers.get('X-Mb-Cached-At'));
        }, href)).toBe(true);
        const pupil = unmarkedIds[0];
        const mark = page.locator(`input[name="mark_${pupil}"][value="late"]`);
        // The HTTPS fixture can cut just the register's transport. Linux WebKit's setOffline
        // also disables loads a worker could otherwise satisfy from CacheStorage.
        const link = process.env.MANBITNA_E2E_REGISTER_LINK;
        const setOffline = async (value: boolean) => {
          if (link) {
            const response = await request.post(link, { data: { block: value ? href : null }, timeout: 5_000 });
            expect(response.status()).toBe(204);
          } else {
            await ctx.setOffline(value);
          }
        };
        await setOffline(true);
        await mark.check();
        await expect(page.getByTestId('sync-indicator-top')).toHaveAttribute('data-sync-state', 'saved_local');
        try {
          const resumed = await page.goto(href);
          expect(resumed?.headers()['x-mb-cached-at']).toBeTruthy();
          await expect(mark).toBeChecked();
          // Keep the register queue offline while the separate sign-out tab reaches the server.
          if (!link) {
            await ctx.route(`**${href}/sync`, route => route.abort());
            await ctx.setOffline(false);
          }
          const signOut = await ctx.newPage();
          await signOut.goto(`/s/${href.split('/')[2]}/teacher/registers`);
          await expect.poll(() => signOut.evaluate(() => Boolean(navigator.serviceWorker.controller))).toBe(true);
          await signOut.goto('/account/sign-out');
          await signOut.locator('form[action="/account/sign-out"] button[type="submit"]').press('Enter');
          await expect(signOut).toHaveURL(/\/sign-in$/);
          await page.bringToFront();
          await expect(page).toHaveURL(/\/sign-in$/, { timeout: 15_000 });
          await expect(page.locator('[data-mb-register]')).toHaveCount(0);
          await setOffline(true);
            if (link) {
              // Exercise the same worker fetch handler without WebKit's error-page navigation.
              const denied = await page.evaluate(async path => {
                const signal = AbortSignal.timeout(10_000);
                try { return (await fetch(path, { signal })).status; }
                catch (error) {
                  if (signal.aborted) throw error;
                  return 'network error';
                }
              }, href);
              expect(denied).toBe('network error');
              await expect(page.locator('[data-mb-register]')).toHaveCount(0);
            } else {
              const probe = await ctx.newPage();
              await expect(probe.goto(href, { timeout: 10_000 })).rejects.toThrow(/ERR_FAILED|internal error|Load failed/);
              await expect(probe.locator('[data-mb-register]')).toHaveCount(0);
            }
        } finally {
          await setOffline(false);
        }
        await ctx.addCookies(await registerSessionCookies(browser, url, teacherEmail, true));
        // Use a fresh GET after the same URL produced a transport failure in WebKit.
        await page.goto(`${href}?review=1`, { timeout: 10_000 });
        await expect(mark).toBeChecked();
      });
    } finally {
      await ctx.close();
    }
  });

  test('015 FR-025: offline HTML requires an unexpired school window, but expiry does not remove queued edits', async ({ browser, baseURL }, info) => {
    const url = baseURL!;
    test.skip(browser.browserType().name() !== 'chromium', 'Needs Chromium service worker routing');
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
    const page = await ctx.newPage();
    try {
      await withTeacherRegister(browser, page, url, async ({ href, unmarkedIds }) => {
        await expect.poll(() => page.evaluate(() => Boolean(navigator.serviceWorker.controller)), { timeout: 15_000 }).toBe(true);
        const pupil = unmarkedIds[0];
        const mark = page.locator(`input[name="mark_${pupil}"][value="late"]`);
        const ttl = 72 * 3600_000;
        const now = await page.evaluate(() => Date.now());
        const expires = now + 60_000;
        let policy: 'missing' | 'past' | 'long' | 'window' = 'missing';
        let network = true;
        await ctx.route(`**${href}`, async route => {
          if (!network) return route.abort();
          if (!route.request().serviceWorker()) return route.continue();
          const response = await route.fetch();
          const headers = response.headers();
          delete headers['x-mb-register-offline-until'];
          delete headers['x-mb-register-offline-at'];
          if (policy !== 'missing') {
            headers['x-mb-register-offline-at'] = String(now);
            headers['x-mb-register-offline-until'] = String(policy === 'past' ? now - 60_000
              : policy === 'long' ? now + 2 * ttl : expires);
          }
          await route.fulfill({ response, headers });
        });
        const read = async () => await page.evaluate(async path => {
          try { return (await fetch(path)).ok; } catch { return false; }
        }, href);

        for (const kind of ['missing', 'past'] as const) {
          policy = kind;
          await page.reload();
          await expect(mark).toBeVisible();
          network = false;
          expect(await read()).toBe(false);
          network = true;
        }

        policy = 'long';
        await page.reload();
        network = false;
        expect(await read()).toBe(true);
        const [worker] = ctx.serviceWorkers();
        await worker.evaluate(time => { Date.now = () => time; }, now + ttl + 60_000);
        expect(await read()).toBe(false);
        await worker.evaluate(() => { Date.now = () => new Date().getTime(); });
        network = true;

        policy = 'window';
        await page.reload();
        await mark.check();
        await ctx.setOffline(true);
        network = false;
        await expect(page.getByTestId('sync-indicator-top')).toHaveAttribute('data-sync-state', 'saved_local');
        expect(await read()).toBe(true);
        await worker.evaluate(time => { Date.now = () => time; }, expires + 100);
        expect(await read()).toBe(false);

        const synced = page.waitForResponse(r => r.url().endsWith(`${href}/sync`) && r.ok());
        try {
          await ctx.setOffline(false);
          expect(await (await synced).json()).toMatchObject({ register: { status: 'in_progress' } });
          await expect(page.getByTestId('sync-indicator-top')).toHaveAttribute('data-sync-state', 'sent');
        } finally {
          await clearMark(page, url, href, pupil, 'late');
        }
      });
    } finally {
      await ctx.close();
    }
  });

  test('015 upgrade retires the legacy register worker behavior, not its registration or unsent records', async ({ browser, baseURL }, info) => {
    const url = baseURL!;
    test.skip(browser.browserType().name() === 'webkit', 'Uses Chromium service worker registration assertions');
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
    const page = await ctx.newPage();
    try {
      const legacyUrl = `${url}/sw.js?legacy=v1`;
      const legacyWorker = (route: Route) => route.fulfill({
        path: join(process.cwd(), 'tests/fixtures/attendance/legacy-register-sw.js'), contentType: 'application/javascript',
      });
      await ctx.route(legacyUrl, legacyWorker);
      await page.goto('/design');
      await page.evaluate(async () => {
        await navigator.serviceWorker.register('/sw.js?legacy=v1', { scope: '/s/' });
        await (await caches.open('registers-v1')).put('/s/sidr/teacher/registers', new Response('Fictional legacy roster'));
        await (await caches.open('unrelated-app-cache')).put('/design', new Response('Keep this cache'));
        await new Promise<void>((resolve, reject) => {
          const req = indexedDB.open('mb_registers_v1', 1);
          req.onupgradeneeded = () => {
            req.result.createObjectStore('marks', { keyPath: 'key' }).put({ key: 'legacy', dirty: true });
            req.result.createObjectStore('batches', { keyPath: 'batch_id' }).put({ batch_id: 'legacy' });
          };
          req.onerror = () => reject(req.error);
          req.onsuccess = () => { req.result.close(); resolve(); };
        });
      });
      await expect.poll(() => page.evaluate(async () =>
        (await navigator.serviceWorker.getRegistrations()).map(r => r.active?.scriptURL))).toContain(legacyUrl);
      await withTeacherRegister(browser, page, url, async ({ href, unmarkedIds }) => {
        const pupil = unmarkedIds[0];
        const row = page.locator(`[data-student-id="${pupil}"]`);
        await expect(row.locator('input:checked')).toHaveCount(0);
        await expect.poll(() => page.evaluate(async () => {
          const regs = await navigator.serviceWorker.getRegistrations();
          return regs.map(r => `${new URL(r.scope).pathname} ${r.active?.scriptURL}`).sort();
        })).toEqual([`/ ${url}/sw.js`, `/s/ ${url}/sw.js`]);
        await expect.poll(() => page.evaluate(() => caches.has('registers-v1'))).toBe(false);
        expect(await page.evaluate(() => caches.has('unrelated-app-cache'))).toBe(true);
        await expect(page.getByTestId('register-banner')).toBeHidden();
        await expect(page.getByTestId('register-legacy-help')).toBeVisible();
        const unbound = await page.request.post(`${href}/sync`, {
          headers: { origin: new URL(url).origin },
          data: { batch_id: randomUUID(), ops: [
            { op_id: randomUUID(), student_id: pupil, mark: 'late', marked_at: new Date().toISOString() },
          ] },
        });
        expect(unbound.status()).toBe(403);
        expect(unbound.headers()['content-type']).toContain('application/problem+json');
        await page.reload();
        await expect(page.getByTestId('register-legacy-help')).toBeVisible();
        await expect(row.locator('input:checked')).toHaveCount(0);
        expect(await page.evaluate(async () => await new Promise<number[]>((resolve, reject) => {
          const req = indexedDB.open('mb_registers_v1', 2);
          req.onerror = () => reject(req.error);
          req.onsuccess = () => {
            const db = req.result;
            const tx = db.transaction(['marks', 'batches'], 'readonly');
            const counts = ['marks', 'batches'].map(name => tx.objectStore(name).count());
            tx.oncomplete = () => { db.close(); resolve(counts.map(count => count.result)); };
          };
        }))).toEqual([1, 1]);
        expect((await page.request.get(href)).ok()).toBe(true);
      });
    } finally {
      await ctx.close();
    }
  });

  test('015 upgrade reports a blocked IndexedDB open and retries after the old tab closes', async ({ browser, baseURL }, info) => {
    const url = baseURL!;
    test.skip(browser.browserType().name() === 'webkit' && new URL(url).protocol === 'http:', 'WebKit drops Secure cookies on http://localhost');
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
    const holding = await ctx.newPage();
    const page = await ctx.newPage();
    let openError: Error | undefined;
    page.on('pageerror', error => { openError = error; });
    try {
      await holding.goto('/design');
      await holding.evaluate(() => new Promise<void>((resolve, reject) => {
        const req = indexedDB.open('mb_registers_v1', 1);
        req.onerror = () => reject(req.error);
        req.onsuccess = () => {
          // Keep the connection alive and deliberately ignore versionchange, like a legacy tab.
          Object.assign(window, { releaseLegacyRegisterDb: () => req.result.close() });
          resolve();
        };
      }));
      await withOneOffRegister(browser, page, url, '02:35', async ({ href, unmarkedIds }) => {
        const indicator = page.getByTestId('sync-indicator-top');
        await expect(indicator).toHaveText((await page.locator('[data-mb-register]').getAttribute('data-t-storage'))!);
        await expect(indicator).toHaveAttribute('data-sync-state', 'failed');
        const pupil = unmarkedIds[0];
        await page.locator(`input[name="mark_${pupil}"][value="late"]`).check();
        await expect(page.locator('[data-register-retry]')).toBeVisible();
        expect(openError).toBeUndefined();
        const [synced] = await Promise.all([
          page.waitForResponse(r => r.url().endsWith(`${href}/sync`) && r.ok(), { timeout: 15_000 }),
          holding.evaluate(() => (window as Window & { releaseLegacyRegisterDb: () => void }).releaseLegacyRegisterDb()),
          // A storage retry may start automatically as soon as the old connection closes.
          Promise.race([
            page.locator('[data-register-retry]').click({ timeout: 10_000 }),
            expect(indicator).toHaveAttribute('data-sync-state', 'sent', { timeout: 10_000 }),
          ]),
        ]);
        expect(synced.status()).toBe(200);
        await expect(indicator).toHaveAttribute('data-sync-state', 'sent');
        const server = await page.request.get(href, { timeout: 5_000 });
        expect(server.ok()).toBe(true);
        expect(await server.text()).toMatch(new RegExp(`name="mark_${pupil}" value="late" checked`));
      });
    } finally {
      await ctx.close();
    }
  });

  test('015 FR-025/036: another submission turns the device’s edits into explicit teacher and office corrections', async ({ browser, baseURL }, info) => {
    const url = baseURL!;
    test.skip(browser.browserType().name() === 'webkit' && new URL(url).protocol === 'http:', 'WebKit drops Secure cookies on http://localhost');
    const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
    const page = await ctx.newPage();
    try {
      await withOneOffRegister(browser, page, url, '02:50', async ({ href, unmarkedIds, officeCookies }) => {
        const pupil = unmarkedIds[0];
        const pupilName = await page.locator(`[data-student-id="${pupil}"] .att-reg-name strong`).innerText();
        const studentIds = await page.locator('[data-student-row]').evaluateAll(rows => rows.map(row => (row as HTMLElement).dataset.studentId!));
        const office = await browser.newContext({ ...info.project.use, baseURL: url, javaScriptEnabled: false });
        await office.addCookies(officeCookies);
        const officePath = href.replace('/teacher/', '/director/');
        const headers = { origin: new URL(url).origin };
        try {
          await ctx.setOffline(true);
          await page.locator(`input[name="mark_${pupil}"][value="absent"]`).check();
          await page.locator(`input[name="mark_${unmarkedIds[1]}"][value="present"]`).check();
          await expect(page.getByTestId('sync-indicator-top')).toHaveAttribute('data-sync-state', 'saved_local');
          const now = new Date().toISOString();
          const officeRegister = await office.request.get(officePath);
          const scope = /data-queue-scope="([^"]+)"/.exec(await officeRegister.text())?.[1];
          expect(scope).toBeTruthy();
          const posted = await office.request.post(`${officePath}/sync`, {
            headers: { ...headers, 'X-Mb-Register-Scope': scope! },
            data: {
              batch_id: randomUUID(),
              ops: studentIds.map(id => ({ op_id: randomUUID(), student_id: id, mark: 'present', marked_at: now })),
              submit: { student_ids: studentIds, submitted_at: now },
            },
          });
          expect(posted.status()).toBe(200);
          const [conflict] = await Promise.all([
            page.waitForResponse(r => r.url().endsWith(`${href}/sync`) && r.status() === 409),
            page.waitForResponse(r => r.url() === new URL(href, url).href && r.request().isNavigationRequest() && r.ok()),
            ctx.setOffline(false),
          ]);
          expect(conflict.headers()['content-type']).toContain('application/problem+json');
          const row = page.locator(`[data-student-id="${pupil}"]`);
          await expect(row).toHaveAttribute('data-effective-mark', 'present');
          await expect(row.locator('[data-proposed-mark]')).toBeVisible();
          await expect(page.getByTestId('register-banner')).toBeVisible();
          // 004 FR-030: the mark equal to the school's is gone from the device, the different one stays.
          expect(await page.evaluate(key => new Promise(resolve => {
            indexedDB.open('mb_registers_v1').onsuccess = ({ target }) => {
              const db = (target as IDBOpenDBRequest).result;
              db.transaction('registers').objectStore('registers').get(key).onsuccess = e => {
                db.close();
                resolve(Object.keys((e.target as IDBRequest).result.marks));
              };
            };
          }), `${await page.locator('[data-mb-register]').getAttribute('data-queue-scope')}:${await page.locator('[data-mb-register]').getAttribute('data-session-id')}`)).toEqual([pupil]);
          await row.locator('[data-sheet-open]').click();
          const sheet = page.getByRole('dialog');
          await expect(sheet).toContainText(pupilName);
          const replacement = sheet.locator('select[name="to_mark"]');
          await expect(sheet.locator('[data-current-label]')).toHaveText((await replacement.locator('[value="present"]').textContent())!);
          await expect(replacement).toHaveValue('');
          await expect(replacement.locator('[value="present"]')).toBeDisabled();
          const reason = 'Confirmé par le registre papier';
          const input = sheet.locator('input[name="reason"]');
          await input.fill(reason);
          await sheet.locator('button[type="submit"]').press('Enter');
          await expect(sheet).toBeVisible();
          await expect(replacement).toHaveValue('');
          await replacement.selectOption('absent');
          await expect(input).toHaveValue(reason);
          await expect(replacement).toHaveValue('absent');
          const [correction] = await Promise.all([
            page.waitForResponse(r => r.url().endsWith(`${href}/corrections`), { timeout: 15_000 }),
            sheet.locator('button[type="submit"]').press('Enter'),
          ]);
          expect(correction.status()).toBe(200);
          await expect(page).toHaveURL(new RegExp(`corrected=${pupil}`));
          await expect(row).toHaveAttribute('data-effective-mark', 'absent');
          await expect(row.locator('[role="status"]')).toBeVisible();
          await expect(row.locator('[data-proposed-mark]')).toBeHidden();

          await test.step('the office confirms the teacher history and records a separate HTML correction', async () => {
            const officePage = await office.newPage();
            await officePage.goto(officePath);
            const history = officePage.getByTestId('correction-history-row').filter({ hasText: pupilName });
            await expect(history).toContainText(reason);
            const officeRow = officePage.getByTestId('row').filter({ hasText: pupilName });
            await officeRow.locator(`a[href="#correct-${pupil}"]:visible`).first().click();
            const officeSheet = officePage.locator(`dialog#correct-${pupil}`);
            await expect(officeSheet).toBeVisible();
            const choose = officeSheet.locator('select[name="to_mark"]');
            await expect(choose).toHaveValue('');
            await expect(officeSheet.locator('[data-current-label]')).toHaveText((await choose.locator('[value="absent"]').textContent())!);
            const stale = await office.request.post(`${officePath}/corrections`, {
              headers, maxRedirects: 0,
              form: { student_id: pupil, from_mark: 'present', to_mark: 'late', reason: 'Un formulaire devenu ancien' },
            });
            expect(stale.status()).toBe(409);
            expect(stale.headers()['content-type']).toContain('text/html');
            expect(await stale.text()).toContain(`id="correct-${pupil}"`);
            await expect(history).toHaveCount(1);

            await choose.selectOption('late');
            const officeReason = 'Correction vérifiée par le secrétariat';
            await officeSheet.locator('input[name="reason"]').fill(officeReason);
            await officeSheet.locator('button[type="submit"]').press('Enter');
            await expect(officeRow).toContainText('متأخر');
            await expect(officePage.locator('.banner[role="status"]').filter({ hasText: pupilName })).toBeVisible();
            await expect(history.filter({ hasText: officeReason })).toHaveCount(1);
          });
        } finally {
          await office.close();
        }
      });
    } finally {
      await ctx.close();
    }
  });
});
