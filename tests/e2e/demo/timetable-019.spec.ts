// 019 US4 (T030; quickstart steps 6 and 7): the guardian opens the children's timetable from the
// navigation and switches child on the same week; the student opens their own week from the navigation.
// The demo's guardian persona has two children linked today (tests/access/tests/demo_template.rs).
import { test, expect, type Page } from '@playwright/test';
import { needsDatabase } from '../auth/support';

needsDatabase(test.skip);

async function enter(page: Page, persona: string): Promise<string> {
  await page.goto('/');
  await page.getByTestId(`persona-${persona}`).click();
  await page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/[a-z_]+\/$/);
  return new URL(page.url()).pathname.slice(0, -1);
}

/** The navigation entry to `path`, followed the way the user would: its address, from the rendered navigation. */
async function follow(page: Page, path: string) {
  const entry = page.locator(`a[href$="${path}"]`).first();
  await expect(entry).toHaveCount(1);
  await page.goto((await entry.getAttribute('href'))!);
}

test('a guardian opens the children timetable from the navigation and switches child on the same week', async ({ page }) => {
  const root = await enter(page, 'guardian');
  await follow(page, `${root}/schedule`);
  await expect(page).toHaveURL(/\/guardian\/child\/[^/]+\/schedule/);
  const first = new URL(page.url()).pathname;
  const tabs = page.getByTestId('child-switch').locator('a.tab');
  expect(await tabs.count()).toBeGreaterThanOrEqual(2);
  await expect(tabs.and(page.locator('[aria-current=page]'))).toHaveCount(1);

  // The next week, then the other child: the week stays.
  await page.getByTestId('week-next').click();
  const week = new URL(page.url()).searchParams.get('week');
  expect(week).toBeTruthy();
  await tabs.and(page.locator(':not([aria-current=page])')).first().click();
  await expect(page).not.toHaveURL(new RegExp(first));
  expect(new URL(page.url()).searchParams.get('week')).toBe(week);
  await expect(page.locator('table.wg')).toHaveCount(1);
});

// 019 US1 (T016): a covered session carries the cover mark on its group's week and on the substitute's.
// The demo's story: the teacher persona was absent on Tuesday of last week and the external substitute
// took «الأولى أ» (tools/seed/src/demo/attendance.rs).
test('the office sees last week\'s cover on the group week and on the substitute\'s week', async ({ page }) => {
  const root = await enter(page, 'director');
  await page.goto(`${root}/office/groups`);
  // The group's own page, by the address its row links to (the phone and desktop lists differ in layout).
  const group = await page.locator('a[href*="/office/groups/"]').evaluateAll((links) =>
    links.find((a) => a.textContent?.includes('الأولى أ') && /\/office\/groups\/[0-9a-f-]{36}$/.test(a.getAttribute('href') ?? ''))?.getAttribute('href'));
  expect(group, 'a row for الأولى أ').toBeTruthy();
  await page.goto(`${group}/timetable`);
  await page.getByTestId('week-prev').click();
  await page.goto(`${page.url()}&day=2`);
  const covered = page.locator('.wg-col[data-weekday="2"] .wg-lesson').filter({ has: page.locator('em', { hasText: 'تعويض' }) });
  await expect(covered).toHaveCount(1);
  const week = new URL(page.url()).searchParams.get('week');
  expect(week).toBeTruthy();

  // The lesson prints its teacher and room as plain text; the staff list links each person's week.
  const words = (await covered.locator('span').allInnerTexts()).flatMap((t) => t.split('·').map((w) => w.trim())).filter(Boolean);
  // The office week's «show» list holds every teaching person as `teacher:<id>`; that id is the staff page's.
  await page.goto(`${root}/office/timetables?week=${week}`);
  const values = await page.getByTestId('week-subject').locator('option').evaluateAll((all, names) =>
    all.filter((o) => names.includes(o.textContent!.trim())).map((o) => (o as HTMLOptionElement).value), words);
  const id = values.find((v) => v.startsWith('teacher:'))?.slice('teacher:'.length);
  expect(id, `a teacher option for one of ${words.join(' | ')}`).toBeTruthy();
  const staff = `${root}/office/staff/${id}/timetable`;
  await page.goto(`${staff}?week=${week}&day=2`);
  expect(new URL(page.url()).searchParams.get('week')).toBe(week);
  await expect(page.locator('.wg-col[data-weekday="2"] .wg-lesson em', { hasText: 'تعويض' }).first()).toBeVisible();
});

test('a student opens their week from the navigation', async ({ page }) => {
  const root = await enter(page, 'student');
  await follow(page, `${root}/schedule`);
  await expect(page).toHaveURL(new RegExp(`${root}/schedule$`));
  await expect(page.locator('table.wg')).toHaveCount(1);
  await expect(page.getByTestId('child-switch')).toHaveCount(0);
});
