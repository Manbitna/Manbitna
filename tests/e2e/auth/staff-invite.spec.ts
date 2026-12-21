// Staff invitation, sign-in by email code and role homes (feature 001 T038; quickstart V2 to V4).
//
// Runs against the devserver with a fresh seeded database (MANBITNA_FRESH_DATABASE, switched on by
// playwright.config.ts when DATABASE_URL_OWNER is set) and its dev mailer: the code and the
// invitation link are read from /dev/outbox, like the person would read their email. Fictional data
// only. Without DATABASE_URL_OWNER the suite skips, unless MANBITNA_REQUIRE_DB=1 (CI), which makes a
// missing database a failure.
import { test, expect, type APIRequestContext, type Cookie } from '@playwright/test';
import { pickPerson, sessionCookies } from './support';

const haveDb = !!process.env.DATABASE_URL_OWNER;
if (!haveDb && process.env.MANBITNA_REQUIRE_DB === '1') {
  throw new Error('DATABASE_URL_OWNER is not set, and MANBITNA_REQUIRE_DB=1 makes a missing database a failure');
}
test.skip(!haveDb, 'needs DATABASE_URL_OWNER (a throwaway PostgreSQL server)');

// The director signs in once per project; the sign-in code limit is three per address per 15 minutes.
test.describe.configure({ mode: 'serial' });

const DIRECTOR = 'director@sidr.example.test';

type Mail = { to: string; subject: string; text: string };

async function mailTo(request: APIRequestContext, to: string, match: RegExp): Promise<RegExpMatchArray> {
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

let directorCookies: Cookie[] = [];


// The director's session comes from the shared cache of ./support.ts (one sign-in per run: codes are
// limited per address, and other specs sign the same director in).
test.beforeAll(async ({ browser, baseURL }) => {
  directorCookies = await sessionCookies(browser, baseURL!, DIRECTOR);
});

test.beforeEach(async ({ page }) => {
  await page.context().addCookies(directorCookies);
});

/** The director adds a person and invites them as a teacher; returns the link's path. */
async function invite(page: import('@playwright/test').Page, request: APIRequestContext, name: string, email: string) {
  await page.goto('/s/sidr/director/admin/people');
  await page.locator('.band-actions a[href="#add-person"]').click();
  await page.fill('#name_ar', name);
  await page.fill('#email', email);
  await page.getByRole('button', { name: 'إضافة شخص' }).click();
  await expect(page.locator('.banner')).toContainText('تمت إضافة الشخص');
  await pickPerson(page, name);
  await page.locator('#role').selectOption('teacher');
  await page.getByRole('button', { name: 'إرسال الدعوة' }).click();
  await expect(page.locator('.banner')).toContainText('أُرسلت الدعوة');
  const [, path] = await mailTo(request, email, /https?:\/\/[^/\s]+(\/i\/[A-Za-z0-9_-]{43})/);
  return path;
}

test('an invitation lands the teacher on their home, and a direct link outside the role is refused', async ({
  page,
  browser,
  baseURL,
  request,
}, info) => {
  const stamp = `${info.project.name}${Date.now()}`;
  const name = `معلمة ${stamp}`;
  const email = `teacher.${stamp}@example.test`;
  await page.goto('/s/sidr/director/office/staff/new');
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  // 003 FR-022: the teacher form has no role selector; the invitation option appears with an email.
  const invitation = page.locator('input[name="send_invitation"]');
  await expect(page.locator('#access_role')).toHaveCount(0);
  await expect(invitation).toBeHidden();
  await expect(page.getByText('يجب أن يكون تاريخ السريان اليوم أو بعده.')).toBeVisible();
  await page.locator('#name_ar').fill(name);
  await page.locator('#email').fill(email);
  await page.locator('#title').fill('موظفة');
  const startsOn = new Intl.DateTimeFormat('en-CA', { timeZone: 'Africa/Algiers' }).format(new Date(Date.now() + 86_400_000));
  await page.locator('#starts_on').fill(startsOn);
  await expect(invitation).toBeVisible();
  await expect(invitation).toBeChecked();
  await page.locator('main form[action$="/office/staff"]').getByRole('button', { name: 'إضافة', exact: true }).click();
  await expect(page).toHaveURL(/\/office\/staff\/[0-9a-f-]+[?]notice=invite-submitted$/);
  await expect(page.locator('.banner')).toContainText('أُضيف الموظف وقُبلت الدعوة للمعالجة');
  const [, link] = await mailTo(request, email, /https?:\/\/[^/\s]+(\/i\/[A-Za-z0-9_-]{43})/);

  // The invitee opens the link in a browser of their own.
  const invitee = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  const tab = await invitee.newPage();
  await tab.goto(link);
  await expect(tab.getByRole('heading', { name: 'دعوة للانضمام' })).toBeVisible();
  await expect(tab.locator('main')).toContainText('مدرسة السدر');
  await expect(tab.locator('main')).toContainText(name);
  await tab.getByRole('button', { name: 'قبول الدعوة' }).click();

  // V2: the teacher home, Arabic right to left, with the school and the role in the header.
  await expect(tab).toHaveURL(/\/s\/sidr\/teacher\/$/);
  await expect(tab.locator('html')).toHaveAttribute('lang', 'ar');
  await expect(tab.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(tab.locator('.school-name')).toHaveText('مدرسة السدر');
  await expect(tab.locator('.school-person')).toContainText('المعلّم');
  await expect(tab.getByText('لا توجد حصة قادمة')).toBeVisible();
  const overflow = await tab.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
  expect(overflow, 'no horizontal scroll').toBe(false);

  // V3: a direct link outside her role is a 403 with nothing of the page.
  const refused = await tab.goto('/s/sidr/director/admin/people');
  expect(refused?.status()).toBe(403);
  await expect(tab.getByRole('heading', { name: 'تعذّر فتح هذه الصفحة' })).toBeVisible();
  await expect(tab.locator('body')).not.toContainText(name);
  expect((await tab.goto('/s/sidr/director/'))?.status()).toBe(403);

  // The link is single use.
  const used = await tab.goto(link);
  expect(used?.status()).toBe(410);
  await expect(tab.getByRole('heading', { name: 'هذه الدعوة غير متاحة' })).toBeVisible();
  await invitee.close();
});

test('a revoked invitation link returns 410', async ({ page, browser, baseURL, request }, info) => {
  const stamp = `${info.project.name}${Date.now()}`;
  const name = `زائرة ${stamp}`;
  const link = await invite(page, request, name, `visitor.${stamp}@example.test`);

  await page.locator('tr[data-person]', { hasText: name }).getByRole('link', { name: 'تعديل', exact: true }).click();
  const row = page.locator('.people-edit-form');
  await row.locator('details > summary').click();
  await row.getByRole('button', { name: 'إبطال الدعوة' }).click();
  const dialog = page.locator('dialog[id^="revoke-"]:visible');
  await dialog.locator('textarea[name="reason"]').fill('أُرسلت بالخطأ');
  await dialog.locator('[data-confirm]').click();
  await expect(page.locator('.banner')).toContainText('أُبطلت الدعوة');

  const stranger = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  const tab = await stranger.newPage();
  const response = await tab.goto(link);
  expect(response?.status()).toBe(410);
  await expect(tab.getByRole('heading', { name: 'هذه الدعوة غير متاحة' })).toBeVisible();
  await expect(tab.locator('main')).toContainText('مكتب المدرسة');
  await stranger.close();
});
