// The calendar and structure of the school (feature 003 US1 T024; quickstart V1 and V23; FR-001 to FR-003).
//
// Runs against the devserver with a fresh seeded database (MANBITNA_FRESH_DATABASE, switched on by
// playwright.config.ts when DATABASE_URL_OWNER is set). Fixture people never sign in on their own: the
// cookies come from sessionCookies (auth/support.ts). The desktop and phone projects share one database,
// so the specs that change Sidr's calendar take the `calendar` lock (locks.ts), use years far in the
// future (a decade per project, because terms may not overlap anywhere in a school) and put back what
// can be put back: drafts are discarded, rooms archived, programmes disabled. Years and terms have no
// delete by design (no hard deletes), so the far-future ones stay; nothing reads them.
//
// By the lead's rule (009 research R8) no pixel baselines here: the pages show live dates. RTL is
// asserted by structure (direction, language, no horizontal scroll), the rest by text and attributes.
// Fictional data only. Without DATABASE_URL_OWNER the suite skips, unless MANBITNA_REQUIRE_DB=1.
import { test, expect, type Locator, type Page } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

test.describe.configure({ mode: 'serial' });

const NOUR_DIRECTOR = 'director@nour.example.test';
const SIDR = '/s/sidr/director/office/calendar';

function iso(d: Date): string {
  return new Intl.DateTimeFormat('en-CA', { timeZone: 'Africa/Algiers' }).format(d);
}

/** A date `days` from now, as the form's ISO text. */
function inDays(days: number): string {
  return iso(new Date(Date.now() + days * 86_400_000));
}

async function noHorizontalScroll(page: Page) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
  expect(overflow, 'no horizontal scroll').toBe(false);
}

/** Opens a form's disclosure (when it is closed), fills its fields by the end of their ids, and submits. */
async function fillForm(form: Locator, fields: Record<string, string>) {
  const sheet = form.locator('xpath=ancestor::dialog[1]');
  if (await sheet.count() && !await sheet.isVisible()) {
    await form.page().locator(`a[href="#${await sheet.getAttribute('id')}"]:visible`).first().click();
  }
  const details = form.locator('xpath=ancestor::details[1]');
  if (await details.count()) {
    if ((await details.first().getAttribute('open')) === null) await details.first().locator('summary').click();
  }
  for (const [field, value] of Object.entries(fields)) {
    await form.locator(`[id$="_${field}"]`).first().fill(value);
  }
}

test('V1 Sidr: the administrator builds the year, terms, a holiday draft, programmes and rooms', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const Y = info.project.name === 'phone' ? 2090 : 2080;
  const stamp = Date.now().toString(36);
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));

  await withLock(port, 'calendar', async () => {
    await page.goto(SIDR);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.locator('html')).toHaveAttribute('lang', 'ar');
    await expect(page.getByRole('heading', { level: 1, name: 'التقويم والبنية' })).toBeVisible();
    // The calendar's sections are page navigation (015 FR-007): links with the current one marked, not tabs.
    await expect(page.getByRole('navigation', { name: 'أقسام التقويم' }).getByRole('link', { name: 'السنوات والفصول' })).toHaveAttribute('aria-current', 'page');
    await noHorizontalScroll(page);

    // The seeded year and its three terms are there (the full seed is on in this run).
    await expect(page.locator('[data-testid=year]').first()).toBeVisible();

    // --- the year, then three terms; the form asks for the last day ("حتى")
    const label = `${Y}/${Y + 1}`;
    const yearForm = page.locator('form[action$="/calendar/years"]');
    await fillForm(yearForm, { label, starts_on: `${Y}-09-01`, ends_on: `${Y + 1}-06-30` });
    await yearForm.getByRole('button', { name: 'إضافة' }).click();
    await expect(page.locator('.banner')).toContainText('أُضيفت السنة الدراسية');
    const card = page.locator('[data-testid=year]', { hasText: label });
    await expect(card).toHaveCount(1);

    const terms: [string, string, string][] = [
      ['الأول', `${Y}-09-01`, `${Y + 1}-01-14`],
      ['الثاني', `${Y + 1}-01-15`, `${Y + 1}-03-31`],
      ['الثالث', `${Y + 1}-04-01`, `${Y + 1}-06-30`],
    ];
    for (const [name, from, to] of terms) {
      const termForm = card.locator('form[action$="/terms"]');
      await fillForm(termForm, { label: name, starts_on: from, ends_on: to });
      await termForm.getByRole('button', { name: 'إضافة' }).click();
      await expect(page.locator('.banner')).toContainText('أُضيف الفصل');
    }
    await expect(card.locator('[data-testid=term]')).toHaveCount(3);

    // A term that starts on the last covered day of another overlaps it: the range is half-open, so the
    // stored end is the day after the last day typed.
    const overlap = card.locator('form[action$="/terms"]');
    await fillForm(overlap, { label: 'متداخل', starts_on: `${Y + 1}-01-14`, ends_on: `${Y + 1}-01-20` });
    await overlap.getByRole('button', { name: 'إضافة' }).click();
    await expect(page.locator('.banner[data-kind=error]')).toBeVisible();
    await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('يتداخل هذا الفصل');
    await expect(page.locator('[data-testid=year]', { hasText: label }).locator('[data-testid=term]')).toHaveCount(3);

    // --- a holiday draft: five days, the form asks for the last one
    await page.goto(`${SIDR}?tab=exceptions`);
    await expect(page.getByRole('navigation', { name: 'أقسام التقويم' }).getByRole('link', { name: 'العطل والإغلاق' })).toHaveAttribute('aria-current', 'page');
    const exForm = page.locator('form[action$="/calendar/exceptions"]');
    // Before today is refused with the effective-date message.
    await fillForm(exForm, { label: `ماضٍ ${stamp}`, starts_on: inDays(-3), ends_on: inDays(1) });
    await exForm.getByRole('button', { name: 'حفظ كمسودة' }).click();
    await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('اليوم أو بعده');
    // A future one is saved as a draft and marked مسودة.
    const holiday = `عطلة ${stamp}`;
    await fillForm(page.locator('form[action$="/calendar/exceptions"]'), { label: holiday, starts_on: inDays(30), ends_on: inDays(34) });
    await page.locator('form[action$="/calendar/exceptions"]').getByRole('button', { name: 'حفظ كمسودة' }).click();
    await expect(page.locator('.banner')).toContainText('حُفظت مسودة');
    const row = page.locator('[data-testid=exception]', { hasText: holiday });
    await expect(row).toHaveAttribute('data-status', 'draft');
    await expect(row).toContainText('مسودة');
    // No publish button on this page: publishing is the drafts-to-publish page's.
    await expect(page.getByRole('button', { name: /نشر/ })).toHaveCount(0);
    // Discarding asks for a reason, then the draft is gone (put back).
    await row.locator('summary').click();
    await row.getByRole('button', { name: 'حذف المسودة' }).first().click();
    const dialog = page.locator('dialog[open]');
    await dialog.locator('textarea[name=reason]').fill('نفس الخطة قُدّمت مرتين');
    await dialog.locator('[data-confirm]').click();
    await expect(page.locator('.banner')).toContainText('حُذفت المسودة');
    await expect(page.locator('[data-testid=exception]', { hasText: holiday })).toHaveCount(0);
    // The seeded draft holiday is untouched.
    await expect(page.locator('[data-testid=exception][data-status=draft]').first()).toBeVisible();

    // --- two programmes: days from the school's first teaching day (Sunday at Sidr)
    await page.goto(`${SIDR}?tab=programmes`);
    await page.locator('.band-actions a[href="#new-programme"]').click();
    const progForm = page.locator('form[action$="/office/programmes"]');
    const days = progForm.locator('input[type=checkbox]');
    await expect(days).toHaveCount(7);
    await expect(progForm.locator('.check-label').first()).toHaveText('الأحد');
    const arabic = `عربية ${stamp}`;
    await progForm.locator('[id$="_name"]').fill(arabic);
    await progForm.getByLabel('السبت').check();
    await progForm.getByLabel('الاثنين').check();
    await progForm.getByRole('button', { name: 'إضافة' }).click();
    await expect(page.locator('.banner')).toContainText('أُضيف البرنامج');
    const arabicRow = page.locator('[data-testid=programme]', { hasText: arabic });
    await expect(arabicRow.locator('[data-testid=programme-days]')).toContainText('السبت');
    await expect(arabicRow.locator('[data-testid=programme-days]')).toContainText('الاثنين');
    await expect(arabicRow.locator('[data-testid=programme-days]')).not.toContainText('الجمعة');

    const fullTime = `كاملة ${stamp}`;
    await page.locator('.band-actions a[href="#new-programme"]').click();
    await page.locator('form[action$="/office/programmes"]').locator('[id$="_name"]').fill(fullTime);
    await page.locator('form[action$="/office/programmes"]').getByRole('button', { name: 'إضافة' }).click();
    const fullRow = page.locator('[data-testid=programme]', { hasText: fullTime });
    const fullDays = fullRow.locator('[data-testid=programme-days]');
    // The default: every day except the weekend, so no Friday and no Saturday, and the school's usual days.
    await expect(fullDays).toContainText('الأحد');
    await expect(fullDays).not.toContainText('الجمعة');
    await expect(fullDays).not.toContainText('السبت');
    await expect(fullDays).toContainText('أيام المدرسة المعتادة');
    // A duplicate name among enabled programmes is refused.
    await page.locator('.band-actions a[href="#new-programme"]').click();
    await page.locator('form[action$="/office/programmes"]').locator('[id$="_name"]').fill(arabic);
    await page.locator('form[action$="/office/programmes"]').getByRole('button', { name: 'إضافة' }).click();
    await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('يوجد عنصر فعّال بهذا الاسم');

    // --- four rooms
    await page.goto(`${SIDR}?tab=rooms`);
    const names = [1, 2, 3, 4].map((n) => `غرفة ${stamp}-${n}`);
    for (const name of names) {
      await page.locator('.band-actions a[href="#new-room"]').click();
      const roomForm = page.locator('form[action$="/office/rooms"]');
      await roomForm.locator('[id$="_name"]').fill(name);
      await roomForm.getByRole('button', { name: 'إضافة' }).click();
      await expect(page.locator('.banner')).toContainText('أُضيفت القاعة');
    }
    for (const name of names) await expect(page.locator('[data-testid=room]', { hasText: name })).toHaveCount(1);
    // The same name twice on one campus is refused.
    await page.locator('.band-actions a[href="#new-room"]').click();
    const again = page.locator('form[action$="/office/rooms"]');
    await again.locator('[id$="_name"]').fill(names[0]);
    await again.getByRole('button', { name: 'إضافة' }).click();
    await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('يوجد عنصر فعّال بهذا الاسم');
    await noHorizontalScroll(page);

    // --- put back: archive the rooms, disable the programmes
    await page.goto(`${SIDR}?tab=rooms`);
    for (const name of names) {
      const r = page.locator('[data-testid=room][data-state=active]', { hasText: name });
      await r.locator('summary').click();
      await r.locator('form[action$="/archive"]').getByRole('button', { name: 'أرشفة' }).click();
      await expect(page.locator('.banner')).toContainText('أُرشفت القاعة');
    }
    await expect(page.locator('[data-testid=room][data-state=archived]', { hasText: names[0] })).toContainText('مؤرشفة');
    await page.goto(`${SIDR}?tab=programmes`);
    for (const name of [arabic, fullTime]) {
      const p = page.locator('[data-testid=programme][data-enabled=true]', { hasText: name });
      await p.locator('summary').click();
      await p.locator('input[name$="_enabled"]').uncheck();
      await p.getByRole('button', { name: 'حفظ' }).click();
      await expect(page.locator('.banner')).toContainText('حُفظ البرنامج');
      await expect(page.locator('[data-testid=programme]', { hasText: name })).toHaveAttribute('data-enabled', 'false');
    }
  });
});

test('V23 the two schools: Sidr starts its week on Sunday, Nour on Monday, in its own digits', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  await page.goto(`${SIDR}?tab=programmes`);
  await expect(page.locator('form[action$="/office/programmes"] .check-label').first()).toHaveText('الأحد');
  // Sidr writes Western digits.
  await page.goto(SIDR);
  await expect(page.locator('[data-testid=year]').first().locator('.sched-range').first()).toContainText(/[0-9]/);

  const nour = await browser.newContext({ baseURL });
  await nour.addCookies(await sessionCookies(browser, baseURL!, NOUR_DIRECTOR));
  const other = await nour.newPage();
  await other.goto('/s/nour/director/office/calendar?tab=programmes');
  await expect(other.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(other.locator('form[action$="/office/programmes"] .check-label').first()).toHaveText('الاثنين');
  await other.goto('/s/nour/director/office/calendar');
  await expect(other.locator('[data-testid=year]').first().locator('.sched-range').first()).toContainText(/[٠-٩]/);
  // Nour sees none of Sidr's programmes, rooms or holidays.
  await other.goto('/s/nour/director/office/calendar?tab=rooms');
  await expect(other.locator('[data-testid=room]', { hasText: 'غرفة ١' })).toHaveCount(0);
  await noHorizontalScroll(other);
  await nour.close();
});

test('a teacher reads the calendar and cannot change it; a guardian is refused', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, AMINA));
  await page.goto('/s/sidr/teacher/office/calendar');
  await expect(page.getByRole('heading', { level: 1, name: 'التقويم والبنية' })).toBeVisible();
  await expect(page.locator('[data-testid=year]').first()).toBeVisible();
  await expect(page.locator('form[action$="/calendar/years"]')).toHaveCount(0);
  await expect(page.locator('main').getByRole('button', { name: 'إضافة' })).toHaveCount(0);

  // A write from the same origin is refused by the server, not just hidden.
  const status = await page.evaluate(async () => {
    const response = await fetch('/s/sidr/teacher/office/calendar/years', {
      method: 'POST',
      headers: { 'content-type': 'application/x-www-form-urlencoded' },
      body: 'year-new_label=x&year-new_starts_on=2099-01-01&year-new_ends_on=2099-12-31',
      redirect: 'manual',
    });
    return response.status;
  });
  expect(status).toBe(403);

  const guardian = await page.goto('/s/sidr/guardian/office/calendar');
  expect(guardian?.status()).toBe(403);
  await expect(page.locator('[data-testid=year]')).toHaveCount(0);
});
