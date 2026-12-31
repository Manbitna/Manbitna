// Helpers of the signed-in end-to-end suites (feature 001 T065, T070; feature 009 T070).
//
// They run against the devserver with a fresh seeded database and its dev mailer: a sign-in code
// and an invitation link are read from /dev/outbox, like the person would read their email. Fictional
// data only.
//
// A sign-in code can be asked for 3 times per address per 15 minutes, and the desktop and phone
// projects share one database. So a fixture person signs in once per run: the cookies are kept in a
// temporary file named after the port and the address, and reused while they still work. Sign-ins
// take turns (the code to read is the last one mailed, and it must be this worker's own); the lock
// is the one staff-invite.spec.ts uses.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Browser, type BrowserContext, type Cookie, type Page } from '@playwright/test';

export const haveDb = !!process.env.DATABASE_URL_OWNER;

/** Without DATABASE_URL_OWNER the suites skip, unless MANBITNA_REQUIRE_DB=1 (CI), which makes it a failure. */
export function needsDatabase(skip: (condition: boolean, description: string) => void): void {
  if (!haveDb && process.env.MANBITNA_REQUIRE_DB === '1') {
    throw new Error('DATABASE_URL_OWNER is not set, and MANBITNA_REQUIRE_DB=1 makes a missing database a failure');
  }
  skip(!haveDb, 'needs DATABASE_URL_OWNER (a throwaway PostgreSQL server)');
}

export const DIRECTOR = 'director@sidr.example.test';
export const AMINA = 'amina@example.test';
export const YUSUF = 'yusuf@example.test';

type Mail = { to: string; subject: string; text: string };

export async function mailTo(request: APIRequestContext, to: string, match: RegExp): Promise<RegExpMatchArray> {
  for (let i = 0; i < 50; i++) {
    const mails: Mail[] = await (await request.get('/dev/outbox')).json();
    for (const m of mails.reverse()) {
      const hit = m.to === to ? match.exec(m.text) : null;
      if (hit) return hit;
    }
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`no email to ${to} matching ${match}`);
}

export async function withSignInLock<T>(port: string, body: () => Promise<T>): Promise<T> {
  const lock = join(tmpdir(), `manbitna-e2e-signin-${port}.lock`);
  const queued = Date.now();
  for (;;) {
    try {
      mkdirSync(lock);
      break;
    } catch {
      await new Promise((r) => setTimeout(r, 200));
    }
  }
  // Waiting for another spec's sign-in is not this test being slow: give the time back.
  test.info().setTimeout(test.info().timeout + Date.now() - queued);
  try {
    return await body();
  } finally {
    rmSync(lock, { recursive: true, force: true });
  }
}

function cacheFile(port: string, email: string): string {
  return join(tmpdir(), `manbitna-e2e-session-${port}-${email.replace(/[^a-z0-9]/gi, '_')}.json`);
}

/** Whether the cookies still open the app (the database may be a fresh one since they were made). */
async function stillWorks(baseURL: string, cookies: Cookie[]): Promise<boolean> {
  const header = cookies.map((c) => `${c.name}=${c.value}`).join('; ');
  const response = await fetch(new URL('/choose', baseURL), { redirect: 'manual', headers: { cookie: header } });
  return response.status === 200 || (response.status === 303 && response.headers.get('location') !== '/sign-in');
}

/** The session cookies of a fixture person, signing in by email code the first time. */
export async function sessionCookies(browser: Browser, baseURL: string, email: string): Promise<Cookie[]> {
  const port = new URL(baseURL).port;
  return withSignInLock(port, async () => {
    try {
      const cached: Cookie[] = JSON.parse(readFileSync(cacheFile(port, email), 'utf8'));
      if (await stillWorks(baseURL, cached)) return cached;
    } catch {
      // No usable file: sign in.
    }
    const context = await browser.newContext({ baseURL });
    const page = await context.newPage();
    await page.goto('/sign-in');
    await page.fill('#email', email);
    await page.getByRole('button', { name: 'إرسال الرمز' }).click();
    await expect(page).toHaveURL(/\/sign-in\/code\?email=/);
    const [, code] = await mailTo(context.request, email, /\b(\d{6})\b/);
    await page.fill('#code', code); // six digits submit the form
    try {
      await page.waitForURL((url) => !url.pathname.startsWith('/sign-in'), { timeout: 5_000 });
    } catch {
      if (new URL(page.url()).pathname.startsWith('/sign-in')) {
        await page.locator('form[action="/sign-in/code"] button[type="submit"]').click();
      }
      await page.waitForURL((url) => !url.pathname.startsWith('/sign-in'));
    }
    const cookies = await context.cookies();
    await context.close();
    writeFileSync(cacheFile(port, email), JSON.stringify(cookies));
    return cookies;
  });
}

export type Invited = { name: string; email: string; context: BrowserContext; page: Page };

/**
 * The director adds a person and invites them to each of `roles`; the person accepts every link in a
 * browser of their own (no sign-in code needed, so no limit is spent). Returns that browser, left on
 * the home of the last role.
 */
export async function inviteAndAccept(
  browser: Browser,
  baseURL: string,
  directorCookies: Cookie[],
  stamp: string,
  roles: string[],
  use: Record<string, unknown> = {},
): Promise<Invited> {
  // The office invites with JavaScript even when the suite runs without it: the form's person search needs it.
  const staff = await browser.newContext({ ...use, baseURL, storageState: undefined, javaScriptEnabled: true });
  await staff.addCookies(directorCookies);
  const office = await staff.newPage();
  const name = `موظفة ${stamp}`;
  const email = `staff.${stamp}@example.test`;
  await office.goto('/s/sidr/director/admin/people');
  await office.locator('.band-actions a[href="#add-person"]').click();
  await office.fill('#name_ar', name);
  await office.fill('#email', email);
  await office.getByRole('button', { name: 'إضافة شخص' }).click();
  await expect(office.locator('.banner')).toContainText('تمت إضافة الشخص');

  const links: string[] = [];
  for (const role of roles) {
    await sendInvite(office, name, role);
    const mails: Mail[] = await (await staff.request.get('/dev/outbox')).json();
    const sent = mails.filter((m) => m.to === email).map((m) => /https?:\/\/[^/\s]+(\/i\/[A-Za-z0-9_-]{43})/.exec(m.text)?.[1]);
    links.push(sent[sent.length - 1]!);
  }
  await staff.close();

  const context = await browser.newContext({ ...use, baseURL, storageState: undefined });
  const page = await context.newPage();
  for (const link of links) {
    await page.goto(link);
    await page.getByRole('button', { name: 'قبول الدعوة' }).click();
    await page.waitForURL(/\/s\/sidr\/[a-z_]+\/$/);
  }
  return { name, email, context, page };
}

/** The people page searched for `name` (a school has hundreds of people; the list shows 30 a page). */
export function peopleFor(name: string): string {
  return `/s/sidr/director/admin/people?q=${encodeURIComponent(name)}`;
}

/** The People header's invite action; with JavaScript it opens the one invite form (057) over the page. */
export const INVITE_ACTION = '.band-actions a[href*="/invite?"]';

/**
 * Opens the invite form over the page.
 */
export async function openInvite(page: Page) {
  // Clicked before the deferred scripts run, the link would open the form as a page of its own.
  await page.waitForFunction(() => 'mbInvite' in window && 'htmx' in window);
  await page.locator(INVITE_ACTION).click();
  const sheet = page.locator('#invite-sheet:modal');
  await expect(sheet).toBeVisible();
  await wired(page, '#invite-q');
  return sheet;
}

/**
 * Waits until htmx has wired a swapped-in element: the sheet shows a moment before that, and a value set
 * in between raises no request.
 */
async function wired(page: Page, selector: string): Promise<void> {
  await page.waitForFunction((s) => (document.querySelector(s) as any)?.['htmx-internal-data']?.initHash, selector);
}

/** Invites `name` as `role` from the page open now, through the one invite form (057 FR-013, FR-014). */
export async function sendInvite(page: Page, name: string, role: string): Promise<void> {
  const sheet = await openInvite(page);
  await sheet.locator('#invite-q').fill(name);
  await sheet.locator('a.invite-choice', { hasText: name }).click();
  const select = sheet.locator('#role');
  if ((await select.inputValue()) !== role) {
    // Changing the role reloads the form with that role's permissions.
    await wired(page, '#invite-sheet [hx-trigger="change from:#role"]');
    const reloaded = page.waitForResponse((r) => r.url().includes(`role=${role}`) && r.request().method() === 'GET');
    await select.selectOption(role);
    await reloaded;
  }
  await sheet.getByRole('button', { name: 'إرسال الدعوة' }).click();
  await expect(page.locator('#invite-sheet')).toHaveCount(0);
  await expect(page.locator('.toast')).toContainText('أُرسلت الدعوة');
}

/** The person's row on the people page, as the director sees it. */
export async function personRow(page: Page, name: string) {
  await page.locator('tr[data-testid=row]', { hasText: name }).locator('a.dv-id').click();
  const editor = page.locator('.people-edit-form');
  await editor.locator('details > summary').click();
  return editor;
}
