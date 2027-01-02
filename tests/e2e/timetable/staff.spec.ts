// The staff directory (feature 003 US2 T038; quickstart V3 and V5; FR-004 to FR-007).
//
// Runs against the devserver with a fresh seeded database (MANBITNA_FRESH_DATABASE, switched on by
// playwright.config.ts when DATABASE_URL_OWNER is set). Fixture people never sign in on their own: the
// cookies come from sessionCookies (auth/support.ts). The desktop and phone projects share one database,
// so the spec takes the `staff` lock (locks.ts) while it changes the directory, and it only changes staff
// it creates itself (names stamped per run): the seeded staff and their numbers are read, never changed.
// Staff have no delete by design (no hard deletes), so the stamped ones stay; nothing reads them.
//
// By the lead's rule (009 research R8) no pixel baselines here: the pages show live dates. RTL is
// asserted by structure (direction, language, no horizontal scroll), the rest by text and attributes.
// Fictional data only. Without DATABASE_URL_OWNER the suite skips, unless MANBITNA_REQUIRE_DB=1.
import { test, expect, type Browser, type Locator, type Page } from '@playwright/test';
import { AMINA, DIRECTOR, YUSUF, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

test.describe.configure({ mode: 'serial' });

const NOUR_DIRECTOR = 'director@nour.example.test';
const STAFF = '/s/sidr/director/office/staff';
// The seeded colleague of Amina (Hind, regular, no account): her record is not Amina's to read.
const HIND_ID = '01930000-0000-7000-8000-0000000b0012';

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

async function inContext<T>(browser: Browser, baseURL: string, email: string, body: (page: Page) => Promise<T>): Promise<T> {
  const context = await browser.newContext({ baseURL });
  await context.addCookies(await sessionCookies(browser, baseURL, email));
  try {
    return await body(await context.newPage());
  } finally {
    await context.close();
  }
}

type NewStaff = { name: string; kind?: string; title?: string; startsOn?: string; endsOn?: string };

/** The add form, filled and sent as the director. Returns the staff id from the record's address. */
async function addStaff(page: Page, s: NewStaff): Promise<string> {
  await page.goto(`${STAFF}/new`);
  await page.locator('#name_ar').fill(s.name);
  await page.locator('#kind').selectOption(s.kind ?? 'regular');
  await page.locator('#title').fill(s.title ?? 'معلّمة');
  await page.locator('#starts_on').fill(s.startsOn ?? inDays(1));
  if (s.endsOn) await page.locator('#ends_on').fill(s.endsOn);
  await page.locator('main form[action$="/office/staff"]').getByRole('button', { name: 'إضافة' }).click();
  await expect(page.locator('.banner')).toContainText('أُضيف الموظف');
  const id = /\/office\/staff\/([0-9a-f-]{36})/.exec(page.url())?.[1];
  expect(id, 'the record opens after adding').toBeTruthy();
  return id!;
}

/** Sets one weekly window in the grid's first free row and saves. */
async function setWindow(page: Page, row: number, weekday: string, from: string, to: string) {
  const rows = page.locator('details[data-week-rows]');
  // The grid's script folds the rows away when it starts: opening them before that is undone.
  await expect(page.locator('.freeweek')).toBeVisible();
  if (!(await rows.evaluate((d: HTMLDetailsElement) => d.open))) await rows.locator('summary').click();
  await page.locator(`[name="win-${row}_day"]`).selectOption(weekday);
  await page.locator(`[name="win-${row}_from"]`).fill(from);
  await page.locator(`[name="win-${row}_to"]`).fill(to);
}

/** Inline editing of staff facts and phone lives inside the first card (048 FR-014). */
async function openEdit(page: Page) {
  await page.locator('[data-testid=staff-facts] [data-inline-edit]').click();
  await expect(page.locator('#staff-inline-form')).toBeVisible();
}

async function setPhone(page: Page, phone: string) {
  await openEdit(page);
  const block = page.locator('[data-testid=staff-phone]');
  await block.locator('input[name=contact_phone]').fill(phone);
  await page.locator('#staff-inline-form .guardian-inline-save').click();
  await expect(page.locator('.banner')).toContainText('حُفظ');
}

/** The directory's search and filters are a plain GET form (htmx only makes it live where it is loaded). */
async function search(page: Page, q: string) {
  await page.waitForTimeout(800); // A search typed while the last swap settles is not picked up.
  await page.locator('.dv input[type=search]').fill(q);
  await page.waitForURL(/[?&]q=/);
}

function staffRow(page: Page, text: string): Locator {
  return page.locator('[data-testid=row]:visible', { hasText: text });
}

test('V3 the director adds three teachers with availability and a phone number each; the directory never lists a number', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const stamp = `${info.project.name.slice(0, 1)}${Date.now().toString(36)}`;
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const people = [
    { name: `معلمة ${stamp} صباح`, phone: '0555 90 10 01', windows: [['7', '08:00', '12:00'], ['1', '08:00', '12:00'], ['2', '08:00', '12:00']] },
    { name: `معلمة ${stamp} مساء`, phone: '0555 90 10 02', windows: [['3', '13:00', '17:00']] },
    { name: `معلمة ${stamp} حرة`, phone: '0555 90 10 03', windows: [] as string[][] },
  ];

  await withLock(port, 'staff', async () => {
    await page.goto(STAFF);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.locator('html')).toHaveAttribute('lang', 'ar');
    await expect(page.getByRole('heading', { level: 1, name: 'المعلّمون' })).toBeVisible();
    await noHorizontalScroll(page);
    // The seeded staff are there: regular, occasional and external, with their roles and no number.
    await expect(page.locator('[data-testid=row]:visible').first()).toBeVisible();
    await expect(staffRow(page, 'أمينة بوزيد')).toBeVisible();
    // A stint that ends soon is its own view (046).
    await page.goto(`${STAFF}?view=ending`);
    await expect(staffRow(page, 'رشيدة العمراني')).toContainText('خارجي');

    const ids: string[] = [];
    for (const p of people) {
      const id = await addStaff(page, { name: p.name });
      ids.push(id);
      await expect(page.locator('[data-testid=staff-facts]')).toContainText(p.name);
      await page.goto(`${STAFF}/${id}?tab=availability`);
      for (const [i, [day, from, to]] of p.windows.entries()) await setWindow(page, i, day, from, to);
      if (p.windows.length) {
        await page.getByRole('button', { name: 'حفظ أوقات التفرّغ' }).click();
        await expect(page.locator('.banner')).toContainText('حُفظت أوقات التفرّغ');
        // The grid shows what was saved, from the school's first day (Sunday) in order.
        await expect(page.locator('[data-testid=availability-row] select').first()).toHaveValue(p.windows[0][0]);
        await expect(page.locator('[name="win-0_from"]')).toHaveValue(p.windows[0][1]);
      }
      await page.goto(`${STAFF}/${id}`);
      // The director holds contact_visibility: the number block is there, and the number is saved.
      await setPhone(page, p.phone);
      await expect(page.locator('[data-testid=staff-phone-number]')).toContainText(p.phone);
    }

    // The directory: all three by their stamp, with kind and roles, and no number anywhere on the page.
    await page.goto(STAFF);
    await search(page, stamp);
    await expect(page.locator('[data-testid=row]:visible')).toHaveCount(3);
    for (const p of people) await expect(staffRow(page, p.name)).toContainText('دائم');
    expect(await page.locator('main').innerText()).not.toMatch(/0555 ?\d\d ?\d\d ?\d\d/);
    await noHorizontalScroll(page);

    // Arabic search without diacritics: «قدور» finds «سعيد قدّور» (the shadda is not typed), and the
    // kind filter narrows the list. The search box and the filters work without a reload.
    await search(page, 'قدور');
    await expect(page.locator('[data-testid=row]:visible')).toHaveCount(1);
    await expect(staffRow(page, 'سعيد قدّور')).toBeVisible();
    await page.goto(`${STAFF}?view=ending&kind=external`);
    await expect(staffRow(page, 'رشيدة العمراني')).toBeVisible();
    await expect(page.locator('[data-testid=row]:visible', { hasText: 'أمينة بوزيد' })).toHaveCount(0);
    // The htmx fragment of the same route is the rows alone (what typing in the box swaps in).
    const fragment = await page.request.get(`${STAFF}?q=${encodeURIComponent('قدور')}`, { headers: { 'HX-Request': 'true' } });
    const markup = await fragment.text();
    expect(markup).toContain('data-testid="row"');
    expect(markup).not.toContain('<html');
    expect(markup).not.toContain('أمينة بوزيد');

    // Occasional and external staff need a last day.
    await page.goto(`${STAFF}/new`);
    await page.locator('#name_ar').fill(`معلمة ${stamp} عرضية`);
    await page.locator('#kind').selectOption('occasional');
    await page.locator('#starts_on').fill(inDays(1));
    await page.locator('main form[action$="/office/staff"]').getByRole('button', { name: 'إضافة' }).click();
    await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('تاريخ الانتهاء مطلوب');
    // 003 FR-008d: a start before today is recorded as it was.
    await page.locator('#starts_on').fill(inDays(-5));
    await page.locator('#ends_on').fill(inDays(20));
    await page.locator('main form[action$="/office/staff"]').getByRole('button', { name: 'إضافة' }).click();
    await expect(page).toHaveURL(/\/office\/staff\/[0-9a-f-]{36}/);
    await expect(page.getByRole('heading', { level: 2, name: `معلمة ${stamp} عرضية` })).toBeVisible();
  });
});

test('the administrator without contact_visibility sees the directory and the record but never a number; the director does', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const stamp = `${info.project.name.slice(0, 1)}${Date.now().toString(36)}`;
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const name = `معلمة ${stamp} هاتف`;
  const phone = '0555 90 20 01';
  await withLock(port, 'staff', async () => {
    const id = await addStaff(page, { name });
    await setPhone(page, phone);

    await inContext(browser, baseURL!, YUSUF, async (admin) => {
      await admin.goto('/s/sidr/administrator/office/staff');
      await expect(staffRow(admin, name)).toBeVisible();
      await admin.goto(`/s/sidr/administrator/office/staff/${id}`);
      await expect(admin.getByRole('heading', { level: 2, name })).toBeVisible();
      // Not even the block: its label is not in the page, and no digit of the number is.
      await expect(admin.locator('[data-testid=staff-phone]')).toHaveCount(0);
      const html = await admin.content();
      expect(html).not.toContain('90 20 01');
      expect(html).not.toContain('555902001');
      expect(html).not.toContain('رقم الهاتف');
      // He manages the rest: the availability grid is his, and the change form.
      await admin.goto(`/s/sidr/administrator/office/staff/${id}?tab=availability`);
      await expect(admin.locator('.freeweek-grid')).toBeVisible();
      // A write of the number from the same origin is refused by the server, not just hidden.
      const status = await admin.evaluate(async (target) => {
        const r = await fetch(`${target}/contact`, {
          method: 'POST',
          headers: { 'content-type': 'application/x-www-form-urlencoded' },
          body: 'contact_phone=0555000000',
          redirect: 'manual',
        });
        return r.status;
      }, `/s/sidr/administrator/office/staff/${id}`);
      expect(status).toBe(403);
    });

    // The director holds it: the number is there, as a left-to-right isolate.
    await page.goto(`${STAFF}/${id}`);
    await expect(page.locator('[data-testid=staff-phone-number]')).toHaveText(phone);
    await expect(page.locator('[data-testid=staff-phone-number]')).toHaveAttribute('dir', 'ltr');
    // Replacing a number prompts for a reason, and the old number stays in the history (002).
    await openEdit(page);
    await page.locator('input[name=contact_phone]').fill('0555 90 20 02');
    await page.locator('#staff-inline-form .guardian-inline-save').click();
    await expect(page.locator('#staff-phone-reason')).toBeVisible();
    await page.locator('#staff-phone-reason-input').fill('رقم جديد');
    await page.locator('#staff-phone-reason [data-confirm]').click();
    await expect(page.locator('.banner')).toContainText('حُفظ');
    await expect(page.locator('[data-testid=staff-phone-number]')).toContainText('0555 90 20 02');
    await openEdit(page);
    // A number that is not a number is refused with the same words as for guardians.
    await page.locator('input[name=contact_phone]').fill('abc');
    await page.locator('#staff-inline-form .guardian-inline-save').click();
    await expect(page.locator('#staff-phone-reason')).toBeVisible();
    await page.locator('#staff-phone-reason-input').fill('خطأ');
    await page.locator('#staff-phone-reason [data-confirm]').click();
    await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('رقم الهاتف غير صحيح');
  });
});

test('a teacher reads only their own record and number; a colleague, the directory and the guardian context are refused', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, AMINA));
  await page.goto('/s/sidr/teacher/me');
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.getByRole('heading', { level: 1, name: 'بياناتي' })).toBeVisible();
  await expect(page.locator('[data-testid=staff-facts]')).toContainText('معلّمة العربية');
  // Her own number is hers to see; her weekly availability is listed; no form is on the page.
  await expect(page.locator('[data-testid=staff-phone-number]')).toHaveText('0555 01 00 01');
  await expect(page.getByTestId('window').first()).toContainText('الأحد');
  await expect(page.locator('[data-testid=staff-facts] form, [data-testid=staff-phone] form')).toHaveCount(0);
  await noHorizontalScroll(page);

  // The directory and a colleague's record are the 403 page, for the teacher's own context.
  for (const path of ['/s/sidr/teacher/office/staff', `/s/sidr/teacher/office/staff/${HIND_ID}`]) {
    const response = await page.goto(path);
    expect(response?.status(), path).toBe(403);
    await expect(page.locator('body')).not.toContainText('0555 01 00 02');
    await expect(page.locator('[data-testid=staff-phone]')).toHaveCount(0);
  }
  // A write from the same origin is refused by the server too.
  const status = await page.evaluate(async (path) => {
    const r = await fetch(path, { method: 'POST', headers: { 'content-type': 'application/x-www-form-urlencoded' }, body: 'change_title=x&change_kind=regular', redirect: 'manual' });
    return r.status;
  }, `/s/sidr/teacher/office/staff/${HIND_ID}`);
  expect(status).toBe(403);
  // «My record» is the teacher context's page: the guardian context has none.
  const guardian = await page.goto('/s/sidr/guardian/me');
  expect(guardian?.status()).toBe(404);
  const asGuardianOffice = await page.goto('/s/sidr/guardian/office/staff');
  expect(asGuardianOffice?.status()).toBe(403);
});

test('048 the week of free times is drawn, changed and discarded on the grid; the job title is changed in the dialog', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const stamp = `${info.project.name.slice(0, 1)}${Date.now().toString(36)}`;
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  await withLock(port, 'staff', async () => {
    const id = await addStaff(page, { name: `معلمة ${stamp} أسبوع` });
    await page.goto(`${STAFF}/${id}?tab=availability`);
    const sunday = page.locator('.freeweek-col[data-day="7"]');
    await sunday.scrollIntoViewIfNeeded();
    const box = (await sunday.boundingBox())!;
    const hour = box.height / 13; // 07:00 to 20:00
    await page.mouse.move(box.x + box.width / 2, box.y + hour * 1 + 2);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width / 2, box.y + hour * 5, { steps: 5 });
    await page.mouse.up();
    await expect(page.locator('[name="win-0_from"]')).toHaveValue('08:00');
    await expect(page.locator('[name="win-0_to"]')).toHaveValue('12:00');
    await expect(page.locator('[data-week-dirty]')).toBeVisible();

    // Copied to another day from the selected block, then saved as one week.
    await page.getByRole('button', { name: 'نسخ إلى أيام أخرى' }).click();
    await page.locator('.freeweek-bar').getByRole('button', { name: 'الاثنين' }).click();
    await page.getByRole('button', { name: 'حفظ أوقات التفرّغ' }).click();
    await expect(page.locator('.banner')).toContainText('حُفظت أوقات التفرّغ');
    await expect(page.locator('.freeweek-block')).toHaveCount(2);

    // Removed, then discarded: the saved week is back.
    await page.locator('.freeweek-block').first().click();
    await page.locator('.freeweek-bar').getByRole('button', { name: 'حذف' }).click();
    await expect(page.locator('.freeweek-block')).toHaveCount(1);
    await page.locator('[data-week-discard]').click();
    await expect(page.locator('.freeweek-block')).toHaveCount(2);

    await page.goto(`${STAFF}/${id}`);
    await openEdit(page);
    await page.locator('input[name=change_title]').fill('معلّمة التجويد');
    await page.locator('#staff-inline-form .guardian-inline-save').click();
    await expect(page.locator('.page-header .page-sub')).toHaveText('معلّمة التجويد');
    await noHorizontalScroll(page);
  });
});

/** 003 FR-022: type the name and choose the school-local match, reusing the existing person. */
async function pickExisting(page: Page, name: string) {
  await page.locator('#name_ar').fill(name);
  await page.locator('#staff-person-choices [data-person-id]', { hasText: name }).click();
}

test('V5 ending a stint asks for a reason, shows how many sessions need a teacher, and a returning person gets a new stint', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const stamp = `${info.project.name.slice(0, 1)}${Date.now().toString(36)}`;
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const name = `معلمة ${stamp} راحلة`;
  const lastDay = inDays(12);

  await withLock(port, 'staff', async () => {
    const id = await addStaff(page, { name, title: 'معلّمة الرياضيات' });
    await page.goto(`${STAFF}/${id}`);

    // The end dialog: the confirm button waits for a reason of three characters.
    // A button of the header while it has room (048 FR-005); the phone keeps it in the menu.
    const more = page.getByTestId('staff-more');
    if (await more.isVisible()) {
      await more.click();
      await page.getByTestId('staff-end').click();
    } else {
      await page.getByTestId('staff-end-hero').click();
    }
    const dialog = page.locator('#end-dialog[open]');
    await expect(dialog).toBeVisible();
    await expect(dialog.locator('[data-confirm]')).toBeDisabled();
    // A last day before today is refused with the effective-date message, the dialog still open.
    await dialog.locator('#end_ends_on').fill(inDays(-4));
    await dialog.locator('textarea[name=end_reason]').fill('تاريخ في الماضي');
    await dialog.locator('[data-confirm]').click();
    await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('اليوم أو بعده');
    await expect(page.locator('dialog[open]')).toBeVisible();

    // A good one ends the stint, and the banner counts the later sessions that need a teacher.
    const open = page.locator('dialog[open]');
    await open.locator('#end_ends_on').fill(lastDay);
    await open.locator('textarea[name=end_reason]').fill('انتقلت إلى مدينة أخرى');
    await open.locator('[data-confirm]').click();
    await expect(page.locator('.banner')).toContainText('انتهى عمل الموظف');
    await expect(page.locator('.banner')).toContainText('0');
    await expect(page.locator('[data-testid=staff-facts]')).toContainText('انتقلت إلى مدينة أخرى');
    // The record shows the last covered day as "حتى", not the stored exclusive end.
    await expect(page.locator('[data-testid=staff-facts]')).toContainText(/حتى/);

    // In the directory her stint is listed with its dates (it starts tomorrow, so it is "upcoming";
    // the seeded leaving teacher, whose stint is running, is marked as leaving in V3).
    await page.goto(STAFF);
    await search(page, stamp);
    await expect(staffRow(page, name)).toBeVisible();
    await expect(staffRow(page, name)).toContainText('حتى');

    // She returns the day after her last day: a new stint of the same person, a second row.
    await page.goto(`${STAFF}/new`);
    await pickExisting(page, name);
    await page.locator('#starts_on').fill(inDays(13));
    await page.locator('main form[action$="/office/staff"]').getByRole('button', { name: 'إضافة' }).click();
    await expect(page.locator('.banner')).toContainText('أُضيف الموظف');
    await page.goto(STAFF);
    await search(page, stamp);
    await expect(page.locator('[data-testid=row]:visible', { hasText: name })).toHaveCount(2);
    // Overlapping the first stint is refused.
    await page.goto(`${STAFF}/new`);
    await pickExisting(page, name);
    await page.locator('#starts_on').fill(inDays(5));
    await page.locator('main form[action$="/office/staff"]').getByRole('button', { name: 'إضافة' }).click();
    await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('تتداخل');
  });
});

test('Nour has its own directory: its own staff, in its own digits, none of Sidr\'s', async ({ browser, baseURL }) => {
  await inContext(browser, baseURL!, NOUR_DIRECTOR, async (page) => {
    await page.goto('/s/nour/director/office/staff');
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.getByRole('heading', { level: 1, name: 'المعلّمون' })).toBeVisible();
    await expect(staffRow(page, 'يوسف مراد')).toContainText('دائم');
    await expect(page.locator('[data-testid=row]:visible', { hasText: 'أمينة بوزيد' })).toHaveCount(0);
    await expect(page.locator('[data-testid=row]:visible', { hasText: 'رشيدة العمراني' })).toHaveCount(0);
    // Nour writes Arabic-Indic digits.
    await expect(staffRow(page, 'يوسف مراد')).toContainText(/[٠-٩]/);
    await noHorizontalScroll(page);
    // Sidr's record is not found in Nour (another school's id is not a record here).
    const response = await page.goto(`/s/nour/director/office/staff/${HIND_ID}`);
    expect(response?.status()).toBe(404);
  });
});
