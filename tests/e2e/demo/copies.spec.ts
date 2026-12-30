// Each visitor works in a copy of their own (feature 010 T027; quickstart V6 to V8; US2, FR-008,
// FR-009). Two browser contexts pick a role, each enrols a student with the same name and withdraws a
// different one; each sees only its own change, start over restores the template data for one of them,
// and reopening the demo keeps the copy. The tests create their own copies, so they share no fixture
// person with each other or with another spec. Fictional data only.
import { test, expect, type Browser, type BrowserContext, type Page } from '@playwright/test';
import { needsDatabase } from '../auth/support';
import { openBar } from './support';

needsDatabase(test.skip);

const NEW_STUDENT = 'سارة التجريبية';

async function visitor(browser: Browser, baseURL: string | undefined, use: object) {
  const context = await browser.newContext({ ...use, baseURL, storageState: undefined });
  const page = await context.newPage();
  await page.goto('/');
  await page.getByTestId('persona-administrator').click();
  await page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/administrator\/$/);
  const slug = new URL(page.url()).pathname.split('/')[2];
  return { context, page, slug };
}

const directory = (slug: string) => `/s/${slug}/administrator/students`;

/** The names of the students in the directory's first rows, in the order the directory lists them. */
async function firstNames(page: Page, slug: string, count: number): Promise<string[]> {
  await page.goto(directory(slug));
  const names = await page.locator('main [data-testid="row"] .dv-id').allTextContents();
  return names.slice(0, count).map((n) => n.trim());
}

/** Enrols the student with one guardian; returns once the record is open. */
async function enrol(page: Page, slug: string) {
  await page.goto(`${directory(slug)}/new`);
  await page.fill('#name_ar', NEW_STUDENT);
  await page.getByLabel('أنثى').check();
  await page.fill('#date_of_birth', '2016-02-02');
  await page.fill('#g0_name_ar', 'وليّة سارة');
  await page.locator('#g0_relationship').selectOption('mother');
  await page.getByRole('button', { name: 'تسجيل الطالب' }).click();
  await expect(page).toHaveURL(new RegExp(`/s/${slug}/administrator/students/[0-9a-f-]{36}`));
}

/** Withdraws the student with this name through the status dialog of their record. */
async function withdraw(page: Page, slug: string, name: string) {
  await page.goto(`${directory(slug)}?q=${encodeURIComponent(name)}`);
  await page.locator('main [data-testid="row"] a.dv-id').filter({ hasText: name }).first().click();
  // On a phone the status changes are behind «المزيد» (048 FR-024).
  if ((page.viewportSize()?.width ?? 1280) < 600) await page.getByRole('button', { name: 'المزيد' }).first().click();
  const withdraw = page.getByRole('button', { name: 'تسجيل الانسحاب' });
  if (!(await withdraw.isVisible())) await page.locator('[popovertarget="record-more"]').click();
  await withdraw.click();
  const dialog = page.locator('dialog[data-testid="status-dialog"][data-status="withdrawn"][open]');
  await expect(dialog).toBeVisible();
  await dialog.locator('textarea[name="reason"]').fill('انتقلت الأسرة إلى مدينة أخرى');
  await dialog.getByRole('button', { name: /تأكيد الانسحاب/ }).click();
  await expect(page.locator('.banner')).toContainText('تم تغيير الحالة');
}

/** How many rows of the directory (enrolled students) carry this name. */
async function listed(page: Page, slug: string, name: string): Promise<number> {
  await page.goto(`${directory(slug)}?q=${encodeURIComponent(name)}`);
  return page.locator('main [data-testid="row"] a.dv-id', { hasText: name }).count();
}

test('V6: two visitors enrol the same name and withdraw different students and each sees only their own changes', async ({ browser, baseURL }, info) => {
  const a = await visitor(browser, baseURL, info.project.use);
  const b = await visitor(browser, baseURL, info.project.use);
  expect(a.slug).not.toBe(b.slug);

  const [first, second] = await firstNames(a.page, a.slug, 2);
  expect(first && second && first !== second).toBeTruthy();
  expect(await listed(a.page, a.slug, first)).toBe(1);

  await Promise.all([enrol(a.page, a.slug), enrol(b.page, b.slug)]);
  await withdraw(a.page, a.slug, first);
  await withdraw(b.page, b.slug, second);

  // Each sees its own «سارة», its own withdrawal, and the other's student untouched.
  for (const [who, mine, theirs] of [
    [a, first, second],
    [b, second, first],
  ] as const) {
    expect(await listed(who.page, who.slug, NEW_STUDENT), 'the new student').toBe(1);
    expect(await listed(who.page, who.slug, mine), 'the withdrawn one is out of the directory').toBe(0);
    expect(await listed(who.page, who.slug, theirs), 'the other visitor withdrew this one, not me').toBe(1);
  }

  // A third visitor meets the template as it was: neither change, no «سارة».
  const c = await visitor(browser, baseURL, info.project.use);
  expect(await listed(c.page, c.slug, NEW_STUDENT)).toBe(0);
  expect(await listed(c.page, c.slug, first)).toBe(1);
  expect(await listed(c.page, c.slug, second)).toBe(1);
  await Promise.all([a.context.close(), b.context.close(), c.context.close()]);
});

test('V8: start over replaces the copy with a fresh one as the same role; the other visitor is untouched', async ({ browser, baseURL }, info) => {
  const a = await visitor(browser, baseURL, info.project.use);
  const b = await visitor(browser, baseURL, info.project.use);
  await Promise.all([enrol(a.page, a.slug), enrol(b.page, b.slug)]);
  expect(await listed(a.page, a.slug, NEW_STUDENT)).toBe(1);

  // Start over from the bar: the dialog asks first, and Cancel changes nothing.
  await a.page.goto(`/s/${a.slug}/administrator/`);
  await openBar(a.page);
  await a.page.locator('button[data-testid^="demo-start-over-"]:visible').first().click();
  const dialog = a.page.locator('dialog#demo-start-over[open]');
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'إلغاء' }).click();
  await expect(dialog).toBeHidden();
  expect(new URL(a.page.url()).pathname).toBe(`/s/${a.slug}/administrator/`);

  await openBar(a.page);
  await a.page.locator('button[data-testid^="demo-start-over-"]:visible').first().click();
  await a.page.getByTestId('demo-start-over-confirm').click();
  await a.page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/administrator\/$/);
  const fresh = new URL(a.page.url()).pathname.split('/')[2];
  expect(fresh).not.toBe(a.slug);
  expect(await listed(a.page, fresh, NEW_STUDENT), 'the earlier change is gone').toBe(0);
  // The old copy no longer exists: its address is refused.
  const gone = await a.page.goto(`/s/${a.slug}/administrator/`);
  expect(gone!.status()).toBe(403);
  // The other visitor still has the student they enrolled.
  expect(await listed(b.page, b.slug, NEW_STUDENT)).toBe(1);
  await Promise.all([a.context.close(), b.context.close()]);
});

test('V7: reopening the demo keeps the copy and the entrance offers to continue', async ({ browser, baseURL }, info) => {
  const a = await visitor(browser, baseURL, info.project.use);
  await enrol(a.page, a.slug);
  const state = await a.context.storageState();
  await a.context.close();

  // The browser is closed and opened again: the cookies of the visit and the session are all that comes back.
  const context: BrowserContext = await browser.newContext({ ...info.project.use, baseURL, storageState: state });
  const page = await context.newPage();
  await page.goto('/?lang=en');
  await expect(page.locator('.banner[data-kind="success"]')).toContainText('You have a copy of the school');
  await page.getByTestId('persona-administrator').click();
  await page.waitForURL(/\/administrator\/$/);
  expect(new URL(page.url()).pathname.split('/')[2], 'the same copy').toBe(a.slug);
  expect(await listed(page, a.slug, NEW_STUDENT), 'the copy opens as left').toBe(1);
  await context.close();
});
