// Helpers of the timetable editor suites (feature 003 US4 T071, T072). Fictional fixtures only.
//
// The suites build a *special* timetable of their own (several may exist; a regular draft is one per school and
// the seeded published regular timetable is never touched), publish it where they need to, and withdraw it at the
// end, so the shared seeded data is back as it was. They take the `timetable` lock (locks.ts) for the whole
// run, because every published special timetable of a school must not overlap another.
import { expect, type Page } from '@playwright/test';

export const TIMETABLES = '/s/sidr/director/office/timetables';
// The fixtures' ids (tools/seed): groups, staff and rooms of Sidr.
export const FIRST_A = '01930000-0000-7000-8000-0000000c0011';
export const THIRD_A = '01930000-0000-7000-8000-0000000c0013';
export const AMINA = '01930000-0000-7000-8000-0000000b0011';
export const HIND = '01930000-0000-7000-8000-0000000b0012';
export const ROOM_1 = '01930000-0000-7000-8000-0000000a0009';
export const ROOM_2 = '01930000-0000-7000-8000-0000000a000a';
export const SUNDAY = '7';

export function inDays(days: number): string {
  return new Date(Date.now() + days * 86_400_000).toISOString().slice(0, 10);
}

/** Creates a special timetable (the last covered day is asked for, as the form does); returns its editor path. */
export async function createSpecial(page: Page, label: string, fromDays: number, lastDays: number): Promise<string> {
  await page.goto(TIMETABLES);
  const details = page.locator('[data-testid=tt-create] details');
  if ((await details.getAttribute('open')) === null) await details.locator('summary').click();
  const form = details.locator('form');
  await form.locator('#create_kind').selectOption('special');
  await form.locator('#create_label').fill(label);
  await form.locator('#create_effective_from').fill(inDays(fromDays));
  await form.locator('#create_effective_to').fill(inDays(lastDays));
  await form.getByRole('button', { name: 'إنشاء المسودة' }).click();
  await expect(page.locator('.banner')).toContainText('أُنشئت المسودة');
  const id = /\/office\/timetables\/([0-9a-f-]{36})/.exec(page.url())?.[1];
  expect(id, 'the editor opens after creating the draft').toBeTruthy();
  return `${TIMETABLES}/${id}`;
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
