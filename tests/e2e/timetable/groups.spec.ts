// Groups and memberships (feature 003 US3 T053; quickstart V6 and V7; FR-008 to FR-010, SC-004).
//
// Runs against the devserver with a fresh seeded database (MANBITNA_FRESH_DATABASE, switched on by
// playwright.config.ts when DATABASE_URL_OWNER is set). Fixture people never sign in on their own: the
// cookies come from sessionCookies (auth/support.ts). The desktop and phone projects share one database,
// so the spec makes groups of its own (names stamped per run), takes the `groups` lock (locks.ts) while it
// changes or counts groups, and puts back what it changed: the groups it made are archived at the end and
// the seeded groups, their rosters and their teachers are only read.
//
// By the lead's rule (009 research R8) no pixel baselines on app pages: they show live dates. RTL is
// asserted by structure (direction, language, no horizontal scroll), the rest by text and attributes.
// Fictional data only. Without DATABASE_URL_OWNER the suite skips, unless MANBITNA_REQUIRE_DB=1.
import { test, expect, type Browser, type Locator, type Page } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

test.describe.configure({ mode: 'serial' });

const NOUR_DIRECTOR = 'director@nour.example.test';
const GROUPS = '/s/sidr/director/office/groups';
// The fixtures' ids (tools/seed): the first term, the Arabic programme and the Qur'an circle programme.
const ACADEMIC_YEAR = '01930000-0000-7000-8000-0000000a0001';
const ARABIC = '01930000-0000-7000-8000-0000000a0007';
const QURAN = '01930000-0000-7000-8000-0000000a0008';
const SECOND_B = '01930000-0000-7000-8000-0000000c0012';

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

async function expectRtl(page: Page) {
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.locator('html')).toHaveAttribute('lang', 'ar');
  await noHorizontalScroll(page);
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

/** Creates a group with the list page's form; returns its id from the address of the group page. */
async function createGroup(page: Page, g: { label: string; programme: string; capacity?: string }): Promise<string> {
  await page.goto(GROUPS);
  const form = page.locator('form[data-testid=group-create]');
  await page.locator('.band-actions a[href="#new-group"]').click();
  await form.locator('#create_programme_id').selectOption(g.programme);
  await form.locator('#create_academic_year_id').selectOption(ACADEMIC_YEAR);
  await form.locator('#create_label').fill(g.label);
  await form.locator('#create_capacity').fill(g.capacity ?? '');
  await form.getByRole('button', { name: 'إضافة' }).click();
  await expect(page.locator('.banner')).toContainText('أُضيفت المجموعة');
  const id = /\/office\/groups\/([0-9a-f-]{36})/.exec(page.url())?.[1];
  expect(id, 'the group page opens after adding').toBeTruthy();
  return id!;
}

/** Finds a student by name with the page's own search and adds them from `from`. */
async function addStudent(page: Page, group: string, name: string, from: string, reason?: string) {
  await page.goto(`${GROUPS}/${group}`);
  await page.locator('.band-actions a[href="#add-pupil"]').click();
  await page.locator('#add_starts_on').fill(from);
  await page.locator('[data-testid=group-add] #pq').fill(name);
  await expect(page.locator('#add_student_id option', { hasText: name }).first()).toHaveCount(1);
  await expect(page.locator('#add_starts_on')).toHaveValue(from);
  const value = await page.locator('#add_student_id option', { hasText: name }).first().getAttribute('value');
  expect(value, `${name} is found`).toBeTruthy();
  await page.locator('#add_student_id').selectOption(value!);
  if (reason !== undefined) await page.locator('#add_capacity_override_reason').fill(reason);
  await page.locator('[data-testid=add-form]').getByRole('button', { name: 'إضافة الطالب' }).click();
}

function rosterRow(page: Page, name: string): Locator {
  return page.locator('[data-testid=roster-row]', { hasText: name });
}

/** Archives a group of this run (the dialog asks for a reason): the seeded list is back as it was. */
async function archive(page: Page, group: string) {
  await page.goto(`${GROUPS}/${group}`);
  await page.getByRole('button', { name: 'أرشفة المجموعة' }).first().click();
  await page.locator('#archive_reason').fill('انتهى الاختبار');
  await page.locator('#archive-dialog button[data-confirm]').click();
  await expect(page.locator('.banner')).toContainText('أُرشفت المجموعة');
}

test('013 forty pupils keep the labelled action visible at the logical end with no-JS refusal recovery', async ({ browser, baseURL, page }, info) => {
  test.setTimeout(120_000);
  const cookies = await sessionCookies(browser, baseURL!, DIRECTOR);
  await page.context().addCookies(cookies);
  await page.setViewportSize(info.project.name === 'phone' ? { width: 390, height: 844 } : { width: 1280, height: 800 });
  await withLock(portOf(baseURL), 'groups', async () => {
    const group = await createGroup(page, { label: `أربعون ${Date.now()}`, programme: ARABIC });
    try {
      const token = cookies.find(c => c.name === '__Host-mb_session')!.value;
      const headers = { authorization: `Bearer ${token}` };
      const api = '/api/v1/m/01930000-0000-7000-8000-000000003001';
      const ids: string[] = [];
      let cursor: string | null = null;
      do {
        const students = await (await page.request.get(`${api}/students?status=enrolled&limit=50${cursor ? '&cursor=' + encodeURIComponent(cursor) : ''}`, { headers })).json();
        ids.push(...students.items.map((s: { student_id: string }) => s.student_id));
        cursor = students.next_cursor;
      } while (ids.length < 40 && cursor);
      const stamp = Date.now();
      while (ids.length < 40) {
        const created = await page.request.post(`${api}/students`, { headers, data: {
          name_ar: `طالب ضغط ${stamp}-${ids.length}`, sex: 'male',
          date_of_birth: `${1980 + ids.length % 20}-01-01`, adult_learner: true,
          status: 'enrolled', enrolled_on: inDays(0),
        } });
        expect(created.status(), await created.text()).toBe(201);
        ids.push((await created.json()).student_id);
      }
      for (const student of ids.slice(0, 40)) {
        const reply = await page.request.post(`${api}/groups/${group}/enrolments`, { headers, data: { student_id: student, starts_on: inDays(0) } });
        expect(reply.status()).toBe(201);
      }
      await page.goto(`${GROUPS}/${group}`);
      await expect(page.getByTestId('roster-row')).toHaveCount(40);
      const action = page.locator('.band-actions a[href="#add-pupil"]');
      await expect(action).toBeInViewport();
      const band = (await page.locator('header.band').boundingBox())!;
      const end = (await action.boundingBox())!;
      expect(end.x - band.x).toBeLessThan(65);
      await action.click();
      await page.keyboard.press('Escape');
      await expect(action).toBeFocused();
      await page.evaluate(() => { document.documentElement.dir = 'ltr'; });
      const mirrored = (await action.boundingBox())!;
      expect(band.x + band.width - mirrored.x - mirrored.width).toBeLessThan(65);
      const plain = await browser.newContext({ ...info.project.use, baseURL, javaScriptEnabled: false });
      await plain.addCookies(cookies);
      const p = await plain.newPage();
      await p.goto(`${GROUPS}/${group}`);
      await p.locator('.band-actions a[href="#add-pupil"]').click();
      await expect(p.locator('#add-pupil')).toBeVisible();
      await p.locator('#add-pupil').getByRole('button', { name: 'إضافة الطالب' }).click();
      await expect(p.locator('#add-pupil')).toBeVisible();
      await p.locator('#add-pupil .sheet-close').click();
      await expect(p.locator('#add-pupil')).not.toBeVisible();
      await plain.close();
    } finally {
      await archive(page, group);
    }
  });
});

test('V6 the director fills an Arabic group and a Qur\'an circle, transfers next month, over-fills with a reason and reads the roster by date', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const stamp = `${info.project.name.slice(0, 1)}${Date.now().toString(36)}`;
  const arabicA = `عربية ${stamp} أ`;
  const arabicB = `عربية ${stamp} ب`;
  const quran = `قرآن ${stamp}`;
  const small = `صغيرة ${stamp}`;
  const student = 'طالب ٠٣';
  const nextMonth = inDays(30);
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const made: string[] = [];

  await withLock(port, 'groups', async () => {
    try {
      // The list: right to left in Arabic, the five seeded groups with the roster against the capacity.
      await page.goto(GROUPS);
      await expectRtl(page);
      await expect(page.getByRole('heading', { level: 1, name: 'المجموعات' })).toBeVisible();
      await expect(page.locator('[data-testid=group-row]:visible')).toHaveCount(5);
      const first = page.locator('[data-testid=group-row]:visible', { hasText: 'الأولى أ' });
      await expect(first).toContainText('25 من 30');
      await expect(first).toContainText('أمينة بوزيد');
      await expect(page.locator('[data-testid=group-row]:visible', { hasText: 'الثالثة أ' })).toContainText('ممتلئة');
      expect(await page.locator('main').innerText()).not.toMatch(/\+?213|0555/);

      // Create the groups of this run: two Arabic groups and a Qur'an circle.
      const a = await createGroup(page, { label: arabicA, programme: ARABIC });
      const q = await createGroup(page, { label: quran, programme: QURAN });
      const b = await createGroup(page, { label: arabicB, programme: ARABIC });
      made.push(a, q, b);
      // A duplicate label in the same term and programme is refused next to the field; a bad capacity too.
      await page.goto(GROUPS);
      await page.locator('.band-actions a[href="#new-group"]').click();
      await page.locator('#create_programme_id').selectOption(ARABIC);
      await page.locator('#create_academic_year_id').selectOption(ACADEMIC_YEAR);
      await page.locator('#create_label').fill(arabicA);
      await page.locator('form[data-testid=group-create]').getByRole('button', { name: 'إضافة' }).click();
      await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('توجد مجموعة بهذا الاسم');
      await page.locator('#create_label').fill(`${arabicA} جديدة`);
      await page.locator('#create_capacity').fill('abc');
      await page.locator('form[data-testid=group-create]').getByRole('button', { name: 'إضافة' }).click();
      await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('أدخل عددًا صحيحًا موجبًا');

      // The same student joins the Arabic group and the Qur'an circle today.
      await addStudent(page, a, student, inDays(0));
      await expect(page.locator('.banner')).toContainText('أُضيف الطالب إلى المجموعة');
      await expect(rosterRow(page, student)).toBeVisible();
      await addStudent(page, q, student, inDays(0));
      await expect(rosterRow(page, student)).toBeVisible();
      await expectRtl(page);

      // Transfer next month from the Arabic group to the second Arabic group, with a reason.
      await page.goto(`${GROUPS}/${a}`);
      await rosterRow(page, student).getByRole('link', { name: 'نقل' }).click();
      await expectRtl(page);
      const transfer = page.locator('dialog.action-sheet:visible');
      await expect(transfer.locator('[data-testid=transfer-from]')).toContainText(arabicA);
      await expect(transfer.locator('[data-testid=transfer-stays]')).toContainText('تبقى في');
      const toValue = await transfer.locator('[name$="_to_group_id"] option', { hasText: arabicB }).first().getAttribute('value');
      await transfer.locator('[name$="_to_group_id"]').selectOption(toValue!);
      await transfer.locator('[id$="_effective_on"]').fill(nextMonth);
      await transfer.locator('[name$="_reason"]').fill('انتقل إلى الفوج المسائي');
      await page.getByRole('button', { name: 'نقل الطالب' }).click();
      // 027 FR-024: the review (pupil, groups, date, effect) comes before anything is written.
      await expect(page.getByTestId('enrolment-review')).toContainText('تنتهي عضويته');
      await page.getByTestId('review-confirm').click();
      await expect(page.locator('.banner')).toContainText('نُقل الطالب إلى المجموعة الجديدة');
      expect(page.url()).toContain(`/office/groups/${b}`);
      // The new group lists them from the transfer date; the roster today is empty.
      await expect(page.locator('#on')).toHaveValue(nextMonth);
      await expect(rosterRow(page, student)).toBeVisible();

      // The roster date changes over htmx: only the roster is swapped, the page is not reloaded.
      await page.evaluate(() => ((window as unknown as { __kept: boolean }).__kept = true));
      // The date field is the picker's text field: leaving it is its `change`, which the form listens to.
      await page.locator('#on').fill(inDays(0));
      await page.locator('#on').press('Tab');
      await expect(page.locator('[data-testid=roster-count]')).toContainText('0 طالبًا');
      await expect(page.locator('[data-testid=roster-row]')).toHaveCount(0);
      expect(await page.evaluate(() => (window as unknown as { __kept?: boolean }).__kept), 'no full reload').toBe(true);
      await page.locator('#on').fill(nextMonth);
      await page.locator('#on').press('Tab');
      await expect(page.locator('[data-testid=roster-count]')).toContainText('1 طالبًا');

      // The old group: today's roster has the student, the transfer day's does not; the history keeps both.
      await page.goto(`${GROUPS}/${a}?on=${inDays(0)}`);
      await expect(rosterRow(page, student)).toBeVisible();
      await page.goto(`${GROUPS}/${a}?on=${nextMonth}`);
      await expect(page.locator('[data-testid=roster-row]')).toHaveCount(0);
      await expect(page.locator('[data-testid=group-history]')).toContainText('انتقل إلى الفوج المسائي');
      // The Qur'an circle is untouched by the transfer.
      await page.goto(`${GROUPS}/${q}?on=${nextMonth}`);
      await expect(rosterRow(page, student)).toBeVisible();
      // The student's own group history lists the three memberships' groups, linked from the record.
      const studentId = await rosterRow(page, student).locator('input[name$="_student_id"]').inputValue();
      expect(studentId).toBeTruthy();
      await page.goto(`/s/sidr/director/office/students/${studentId}/groups`);
      await expect(page.locator('[data-testid=student-group-row]', { hasText: arabicA })).toContainText('انتقل');
      await expect(page.locator('[data-testid=student-group-row]', { hasText: arabicB })).toContainText('من');
      await expect(page.locator('[data-testid=student-group-row]', { hasText: quran })).toBeVisible();
      await page.goto(`/s/sidr/director/students/${studentId}`);
      // The record's Groups tab (002 US5) lists the memberships through the port and links to this page.
      await expect(page.locator(`[role=tablist] a[href$="/students/${studentId}?tab=groups"]`)).toContainText('المجموعات');
      await page.goto(`/s/sidr/director/students/${studentId}?tab=groups`);
      await expect(page.locator(`a[href="/s/sidr/director/office/students/${studentId}/groups"]`)).toBeVisible();

      // Over-fill: a group of capacity 1. The second add is refused with a warning and asks for a reason.
      const s = await createGroup(page, { label: small, programme: ARABIC, capacity: '1' });
      made.push(s);
      await addStudent(page, s, 'طالب ٠٤', inDays(0));
      await expect(page.locator('.banner')).toContainText('أُضيف الطالب إلى المجموعة');
      await addStudent(page, s, 'طالب ٠٥', inDays(0));
      await expect(page.locator('.banner[data-kind=warning]')).toContainText('المجموعة ممتلئة');
      await expect(page.locator('#add_capacity_override_reason')).toBeVisible();
      await expect(page.locator('[data-testid=roster-row]')).toHaveCount(1);
      // Sent again without a reason it stays refused; with one it goes through and the reason is recorded.
      await page.locator('[data-testid=add-form]').getByRole('button', { name: 'إضافة الطالب' }).click();
      await expect(page.locator('.banner[data-kind=warning]')).toContainText('المجموعة ممتلئة');
      // A reason that is too short is refused next to its field.
      await page.locator('#add_capacity_override_reason').fill('ab');
      await page.locator('[data-testid=add-form]').getByRole('button', { name: 'إضافة الطالب' }).click();
      await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('اكتب السبب');
      await page.locator('#add_capacity_override_reason').fill('طلب من ولي الأمر');
      await page.locator('[data-testid=add-form]').getByRole('button', { name: 'إضافة الطالب' }).click();
      await expect(page.locator('.banner')).toContainText('أُضيف الطالب إلى المجموعة');
      await page.goto(`${GROUPS}/${s}`);
      await expect(page.locator('[data-testid=roster-row]')).toHaveCount(2);
      await expect(page.locator('[data-testid=group-history]')).toContainText('طلب من ولي الأمر');
      await expect(page.locator('[data-testid=group-facts]')).toContainText('2 من 1');

      // Teachers: assign a teacher from today and end the assignment from next week with a reason.
      const assign = page.locator('[data-testid=assign-form]');
      await page.locator('[data-testid=group-teachers] details', { hasText: 'تكليف معلّم' }).locator('summary').click();
      await assign.locator('#assign_staff_id').selectOption({ label: 'هند الراشدي' });
      await assign.locator('#assign_starts_on').fill(inDays(0));
      await assign.getByRole('button', { name: 'تكليف المعلّم' }).click();
      await expect(page.locator('.banner')).toContainText('كُلّف المعلّم');
      await expect(page.locator('[data-testid=teacher-row]')).toContainText('هند الراشدي');
      const row = page.locator('[data-testid=teacher-row]').first();
      await row.locator('summary').click();
      await row.locator('[id$="_effective_on"]').fill(inDays(7));
      await row.locator('[id$="_reason"]').fill('تغيير التوزيع');
      await row.getByRole('button', { name: 'إنهاء التكليف' }).click();
      await expect(page.locator('.banner')).toContainText('انتهى تكليف المعلّم');
      await expect(page.locator('[data-testid=teacher-row]')).toContainText('حتى');
    } finally {
      // Put back: the groups of this run are archived, the seeded ones were only read.
      for (const g of made) await archive(page, g).catch(() => undefined);
    }
    await page.goto(GROUPS);
    await expect(page.locator('[data-testid=group-row]:visible')).toHaveCount(5);
  });

  // The same pages in the other school: right to left, Arabic-Indic digits, its own groups only.
  await inContext(browser, baseURL!, NOUR_DIRECTOR, async (nour) => {
    await nour.goto('/s/nour/director/office/groups');
    await expectRtl(nour);
    await expect(nour.locator('[data-testid=group-row]:visible')).toHaveCount(2);
    await expect(nour.locator('[data-testid=group-row]:visible', { hasText: 'الفوج الأول' })).toContainText('٨ من ١٠');
    await expect(nour.locator('main')).not.toContainText('الأولى أ');
    // A Sidr group is not there for Nour, even by its address.
    const response = await nour.goto(`/s/nour/director/office/groups/${SECOND_B}`);
    expect(response?.status()).toBe(404);
  });
});

test('V7 accepts a late teacher assignment and shows feedback for invalid effective dates', async ({ browser, baseURL, page }, info) => {
  const port = portOf(baseURL);
  const stamp = `${info.project.name.slice(0, 1)}${Date.now().toString(36)}`;
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const made: string[] = [];

  await withLock(port, 'groups', async () => {
    try {
      const a = await createGroup(page, { label: `ماضٍ ${stamp} أ`, programme: ARABIC });
      const b = await createGroup(page, { label: `ماضٍ ${stamp} ب`, programme: ARABIC });
      made.push(a, b);
      // A start date before today is refused with the contract's message next to the field.
      await addStudent(page, a, 'طالب ٠٦', inDays(-1));
      await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('اليوم أو بعده');
      await expect(page.locator('[data-testid=roster-row]')).toHaveCount(0);
      // Today is fine.
      await addStudent(page, a, 'طالب ٠٦', inDays(0));
      await expect(page.locator('.banner')).toContainText('أُضيف الطالب إلى المجموعة');
      // The assignment may start in the past, within the teacher's recorded staff stint.
      await page.locator('[data-testid=group-teachers] details', { hasText: 'تكليف معلّم' }).locator('summary').click();
      const assign = page.getByTestId('assign-form');
      const staffId = (await assign.locator('#assign_staff_id').selectOption({ label: 'خالد بن صالح' }))[0];
      await assign.locator('#assign_starts_on').fill(inDays(-75));
      await assign.getByRole('button', { name: 'تكليف المعلّم' }).click();
      await expect(assign.locator('#assign_starts_on-error')).toBeVisible();
      await expect(assign.locator('#assign_starts_on-error')).toContainText('المعلّم غير نشط في هذا التاريخ');
      await expect(assign.locator('#assign_staff_id')).toHaveValue(staffId);
      await expect(assign.locator('[name="assign_starts_on"]')).toHaveValue(inDays(-75));
      await expect(page.locator('[data-testid=teacher-row]')).toHaveCount(0);
      await assign.locator('#assign_starts_on').fill(inDays(-1));
      await assign.getByRole('button', { name: 'تكليف المعلّم' }).click();
      await expect(page.locator('.banner')).toContainText('كُلّف المعلّم');
      await expect(page.getByTestId('teacher-row')).toContainText('خالد بن صالح');
      // A transfer dated yesterday: refused, the membership stays where it is.
      await page.goto(`${GROUPS}/${a}`);
      await rosterRow(page, 'طالب ٠٦').getByRole('link', { name: 'نقل' }).click();
      const transfer = page.locator('dialog.action-sheet:visible');
      const toValue = await transfer.locator('[name$="_to_group_id"] option', { hasText: `ماضٍ ${stamp} ب` }).first().getAttribute('value');
      await transfer.locator('[name$="_to_group_id"]').selectOption(toValue!);
      await transfer.locator('[id$="_effective_on"]').fill(inDays(-1));
      await transfer.locator('[name$="_reason"]').fill('نقل بأثر رجعي');
      await page.getByRole('button', { name: 'نقل الطالب' }).click();
      // 027 FR-024: the review (pupil, groups, date, effect) comes before anything is written.
      await expect(page.getByTestId('enrolment-review')).toContainText('تنتهي عضويته');
      await page.getByTestId('review-confirm').click();
      await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('اليوم أو بعده');
      await page.goto(`${GROUPS}/${a}`);
      await expect(rosterRow(page, 'طالب ٠٦')).toBeVisible();
      await page.goto(`${GROUPS}/${b}`);
      await expect(page.locator('[data-testid=roster-row]')).toHaveCount(0);
      // An end dated yesterday is refused too.
      await page.goto(`${GROUPS}/${a}`);
      const history = page.locator('[data-testid=history-row]').first();
      await history.getByRole('link', { name: 'إنهاء العضوية', exact: true }).click();
      await history.locator('[id$="_effective_on"]').fill(inDays(-1));
      await history.locator('[id$="_reason"]').fill('انتهت');
      await history.getByRole('button', { name: 'إنهاء العضوية' }).click();
      await expect(page.getByTestId('review-effect')).toContainText('تنتهي عضوية الطالب');
      await page.getByTestId('review-confirm').click();
      await expect(page.locator('.fmsg[data-kind=error]').first()).toContainText('اليوم أو بعده');
    } finally {
      for (const g of made) await archive(page, g).catch(() => undefined);
    }
  });
});

test('a teacher reads the roster of her own groups by name only and is refused every other group', async ({ browser, baseURL }) => {
  await inContext(browser, baseURL!, AMINA, async (page) => {
    await page.goto('/s/sidr/teacher/groups');
    await expectRtl(page);
    await expect(page.getByRole('heading', { level: 1, name: 'مجموعاتي' })).toBeVisible();
    await expect(page.locator('[data-testid=teacher-group-row]')).toHaveCount(2);
    await expect(page.locator('main')).toContainText('الأولى أ');
    await expect(page.locator('main')).toContainText('الثالثة أ');
    await expect(page.locator('main')).not.toContainText('الثانية ب');

    await page.locator('[data-testid=teacher-group-row]', { hasText: 'الأولى أ' }).getByRole('link').first().click();
    await expectRtl(page);
    await expect(page.locator('[data-testid=roster-row]')).toHaveCount(25);
    await expect(page.locator('[data-testid=roster-count]')).toContainText('25 طالبًا');
    // Names only: no number, no guardian, nothing to change.
    const text = await page.locator('main').innerText();
    expect(text).not.toMatch(/\+?213|0555/);
    // The only form is 040's GET selection for a behaviour note (FR-004): ticks and hidden fields, nothing saved here.
    const roster = page.locator('[data-testid=teacher-roster]');
    await expect(roster.locator('form:not([method=get])')).toHaveCount(0);
    await expect(roster.locator('input:not([type=hidden]):not([data-testid=bn-select])')).toHaveCount(0);

    // Another teacher's group is a 403 page with none of its data, by its exact address.
    const other = await page.goto(`/s/sidr/teacher/groups/${SECOND_B}`);
    expect(other?.status()).toBe(403);
    await expect(page.locator('body')).not.toContainText('سلمى');
    // The office pages are not hers.
    const office = await page.goto(GROUPS.replace('/director/', '/teacher/'));
    expect(office?.status()).toBe(403);
  });
});
