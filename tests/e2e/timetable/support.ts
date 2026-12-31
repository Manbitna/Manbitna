// Helpers of the timetable editor suites (feature 003 US4 T071, T072). Fictional fixtures only.
//
// The suites build a *special* timetable of their own (several may exist; a regular draft is one per school and
// the seeded published regular timetable is never touched), publish it where they need to, and withdraw it at the
// end, so the shared seeded data is back as it was. They take the `timetable` lock (locks.ts) for the whole
// run, because every published special timetable of a school must not overlap another.
import { expect, type Page } from '@playwright/test';

export const TIMETABLES = '/s/sidr/director/office/timetables/versions';
// The fixtures' ids (tools/seed): groups, staff and rooms of Sidr.
export const FIRST_A = '01930000-0000-7000-8000-0000000c0011';
export const THIRD_A = '01930000-0000-7000-8000-0000000c0013';
export const AMINA = '01930000-0000-7000-8000-0000000b0011';
export const HIND = '01930000-0000-7000-8000-0000000b0012';
export const ROOM_1 = '01930000-0000-7000-8000-0000000a0009';
export const ROOM_2 = '01930000-0000-7000-8000-0000000a000a';
export const SUNDAY = '7';

export function inDays(days: number): string {
  return new Intl.DateTimeFormat('en-CA', { timeZone: 'Africa/Algiers' }).format(new Date(Date.now() + days * 86_400_000));
}

/** Creates a special timetable (the last covered day is asked for, as the form does); returns its editor path. */
export async function createSpecial(page: Page, label: string, fromDays: number, lastDays: number): Promise<string> {
  await page.goto(TIMETABLES);
  await page.locator('.band-actions a[href="#prepare-sheet"]').click();
  const form = page.locator('#prepare-sheet form');
  await form.locator('#create_kind').selectOption('special');
  await form.locator('#create_clone_from_id').selectOption('');
  await form.locator('#create_label').fill(label);
  await form.locator('#create_effective_from').fill(inDays(fromDays));
  await form.locator('#create_effective_to').fill(inDays(lastDays));
  await form.getByRole('button', { name: 'إنشاء المسودة' }).click();
  await expect(page.locator('.banner')).toContainText('أُنشئت المسودة');
  const id = /\/office\/timetables\/([0-9a-f-]{36})/.exec(page.url())?.[1];
  expect(id, 'the editor opens after creating the draft').toBeTruthy();
  return `/s/sidr/director/office/timetables/${id}`;
}

export type SlotInput = { group: string; day: string; start: string; end: string; teacher?: string; room?: string };

/** Fills the slot sheet (already open) and saves it. */
export async function fillSlot(page: Page, s: SlotInput) {
  const sheet = page.locator('#slot-sheet');
  await sheet.locator('#slot_group_id').selectOption(s.group);
  await sheet.locator('#slot_weekday').selectOption(s.day);
  await sheet.locator('#slot_start_time').fill(s.start);
  await sheet.locator('#slot_end_time').fill(s.end);
  await sheet.locator('#slot_teacher_id').selectOption(s.teacher ?? '');
  await sheet.locator('#slot_room_id').selectOption(s.room ?? '');
  await sheet.getByRole('button', { name: 'حفظ' }).click();
}

/** Adds a slot with the editor's add button (JavaScript opens the sheet as a modal). */
export async function addSlot(page: Page, editor: string, s: SlotInput) {
  await page.goto(`${editor}?day=${s.day}`);
  await page.getByTestId('tt-add').click();
  await expect(page.locator('#slot-sheet')).toBeVisible();
  await fillSlot(page, s);
}

/** Withdraws a published special timetable (it has not started) with the dialog's reason. */
export async function withdraw(page: Page, editor: string) {
  await page.goto(editor);
  await page.getByRole('button', { name: 'سحب الجدول' }).first().click();
  await page.locator('#withdraw-dialog-reason').fill('انتهى الاختبار');
  await page.locator('#withdraw-dialog button[data-confirm]').click();
  await expect(page.locator('.banner').first()).toContainText('سُحب الجدول');
}

/** Discards a draft. */
export async function discard(page: Page, editor: string) {
  await page.goto(editor);
  await page.getByRole('button', { name: 'حذف المسودة' }).first().click();
  await page.locator('#discard-dialog button[data-confirm]').click();
  await expect(page.locator('.banner').first()).toContainText('حُذفت المسودة');
}

// ---------------------------------------------------------------------------------------------
// Sessions, one-off changes and publishing them on their own (feature 003 US5, US6). The seeded published
// timetable (tools/seed T090) gives Sidr sessions every day: the full-time groups Sunday to Thursday, Arabic on
// Saturday and Monday, the Qur'an circle on Wednesday and Saturday.
export const SESSIONS = '/s/sidr/director/office/sessions';
export const CHANGES = '/s/sidr/director/office/changes';
export const CALENDAR = '/s/sidr/director/office/calendar';
export const SECOND_B = '01930000-0000-7000-8000-0000000c0012';
export const QURAN = '01930000-0000-7000-8000-0000000c0015';
export const ROOM_3 = '01930000-0000-7000-8000-0000000a000b';
export const ROOM_QURAN = '01930000-0000-7000-8000-0000000a000c';

/** The first date at least `minDaysAhead` days from now that falls on the ISO weekday (1 Monday to 7 Sunday). */
export function nextWeekday(isoWeekday: number, minDaysAhead: number): string {
  const from = new Date(Date.now() + minDaysAhead * 86_400_000);
  const day = from.getUTCDay() === 0 ? 7 : from.getUTCDay();
  const add = (isoWeekday - day + 7) % 7;
  return new Date(from.getTime() + add * 86_400_000).toISOString().slice(0, 10);
}

const DIRECTOR_API = '/api/v1/m/01930000-0000-7000-8000-000000003001';
const opened = new WeakMap<Page, string>();

/** Picks the one session of `group` on `date` for the drafts that follow. */
export async function openChange(page: Page, date: string, group: string) {
  await page.goto(`${SESSIONS}?from=${date}&from_to=${date}&group=${group}`);
  const href = await page.getByTestId('session-row').first().locator('a.dv-id').getAttribute('href');
  opened.set(page, /sessions\/([0-9a-f-]{36})/.exec(href!)![1]);
}

/**
 * Drafts a one-off change of that session: the fields that change (003 FR-024) and the reason. The office's change
 * page now leads to the week (066), which applies at once, so drafts are made through the API.
 */
export async function draftChange(page: Page, fields: Record<string, string>, reason: string) {
  const token = (await page.context().cookies()).find((c) => c.name === '__Host-mb_session')!.value;
  const kind = 'room_id' in fields ? 'room' : 'teacher_id' in fields ? 'teacher' : 'time';
  const reply = await page.request.post(`${DIRECTOR_API}/session-changes`, {
    headers: { authorization: `Bearer ${token}` },
    data: { kind, session_id: opened.get(page), reason, ...fields },
  });
  expect(reply.status(), await reply.text()).toBe(201);
}

/**
 * Keeps every drafted session change of the drafts-to-publish page ticked and, when `exceptionLabel` is given, the
 * drafted holiday of that name (the seeded draft holiday is unticked: publishing it cannot be undone), previews, and
 * publishes them together as one publication.
 */
export async function publishAll(page: Page, exceptionLabel?: string) {
  await page.goto(CHANGES);
  for (const box of await page.locator('input[name=session_change_ids]').all()) await box.check({ force: true });
  for (const box of await page.locator('input[name=calendar_exception_ids]').all()) await box.uncheck({ force: true });
  if (exceptionLabel) await page.locator('[data-testid=exception-draft-row]', { hasText: exceptionLabel }).locator('input[name=calendar_exception_ids]').check({ force: true });
  await page.getByRole('button', { name: 'معاينة ونشر' }).click();
  await expect(page.getByTestId('cp-items')).toBeVisible();
  await page.getByRole('button', { name: 'نشر الآن' }).click();
  await expect(page.locator('.banner').first()).toContainText('نُشرت التعديلات');
}
