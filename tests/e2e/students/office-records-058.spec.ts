import { test, expect, type Cookie } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);
test.setTimeout(180_000);

const student = '/s/sidr/director/students/01930000-0000-7000-8000-000000090041';
const guardian = '/s/sidr/director/guardians/01930000-0000-7000-8000-000000090031';
const group = '/s/sidr/director/office/groups/01930000-0000-7000-8000-0000000c0011';
const pages = [student, `${student}?tab=guardians`, '/s/sidr/director/guardians', guardian, group, `${student}/progress`];
const widths = [860, 960, 1024, 1058, 1068, 1120, 1180, 1280, 1400];
let director: Cookie[] = [];

test.beforeAll(async ({ browser, baseURL }) => {
  director = await sessionCookies(browser, baseURL!, DIRECTOR);
});

test('desktop pages fit and inline editing keeps the cards and fields in place', async ({ page }) => {
  await page.context().addCookies(director);
  for (const width of widths) {
    await page.setViewportSize({ width, height: 960 });
    for (const path of pages) {
      const response = await page.goto(path);
      expect(response?.status(), path).toBe(200);
      await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth), `${path} at ${width}`).toBe(true);
      const section = page.locator(path === student ? '[data-student-inline]' : path === guardian ? '[data-guardian-inline]' : 'nonexistent-selector');
      if (await section.count() === 0) continue;
      const fields = section.locator('dl > div');
      const geometry = async () => section.evaluate((root) => {
        const rect = (el: Element) => {
          const r = el.getBoundingClientRect();
          return [r.x + window.scrollX, r.y + window.scrollY, r.width, r.height];
        };
        return [rect(root), ...Array.from(root.querySelectorAll('dl > div, dl dt, dl dd')).map(rect)];
      });
      const before = await geometry();
      await section.locator('[data-inline-edit]').click();
      expect(await fields.count()).toBeGreaterThan(0);
      expect(await geometry(), `${path} after edit at ${width}`).toEqual(before);
      await section.locator('[data-inline-cancel]').click();
      expect(await geometry(), `${path} after cancel at ${width}`).toEqual(before);
    }
  }
});

test('reordering previews and cancels without changing priority', async ({ page }) => {
  await page.context().addCookies(director);
  await page.goto(`${student}?tab=guardians`);
  const editor = page.locator('[data-guardian-order]');
  await editor.locator('summary').click();
  const names = editor.locator('[data-order-item] > span');
  const first = await names.first().innerText();
  await editor.locator('[data-order-down]').first().click();
  await expect(names.last()).toHaveText(first);
  await editor.locator('[data-order-cancel]').click();
  await editor.locator('summary').click();
  await expect(names.first()).toHaveText(first);
});

test('permission editing keeps each card in place', async ({ page }) => {
  await page.context().addCookies(director);
  for (const width of [860, 1058, 1400]) {
    await page.setViewportSize({ width, height: 960 });
    for (const path of [`${student}?tab=guardians`, guardian]) {
      await page.goto(path);
      const form = page.locator('[data-inline-permissions]').first();
      await expect(form).toBeVisible();
      const geometry = () => form.evaluate((root) => {
        const rect = (el: Element) => {
          const r = el.getBoundingClientRect();
          return [r.x, r.y, r.width, r.height];
        };
        return [rect(root), ...Array.from(root.querySelectorAll('.inline-permissions-field')).map(rect)];
      });
      const before = await geometry();
      await form.locator('[data-permission-edit]').click();
      expect(await geometry(), `${path} after edit at ${width}`).toEqual(before);
      await form.locator('[data-permission-cancel]').click();
      expect(await geometry(), `${path} after cancel at ${width}`).toEqual(before);
    }
  }
});

test('a roster invitation targets the guardian shown in its row', async ({ page }) => {
  await page.context().addCookies(director);
  await page.goto(group);
  const rows = page.locator('#dv-roster tbody tr.dv-r');
  let checked = false;
  for (const row of await rows.all()) {
    const guardianLink = row.locator('a.dv-cell[href*="/guardians/"]').first();
    const invite = row.locator('.dv-act').first();
    if (!(await guardianLink.count()) || !(await invite.count())) continue;
    const guardianHref = await guardianLink.getAttribute('href');
    const inviteInput = row.locator('form:has(.dv-act) input[name="person_id"]');
    const invitePerson = (await inviteInput.count() ? await inviteInput.first().getAttribute('value') : null)
      ?? new URL((await invite.getAttribute('href')) ?? '', page.url()).searchParams.get('person');
    if (!guardianHref || !invitePerson) continue;
    await page.goto(guardianHref);
    const account = page.locator('.guardian-record-account');
    const guardianInput = account.locator('input[name="person_id"]');
    const guardianInvite = account.locator('a[href*="person="]');
    const guardianPerson = (await guardianInput.count() ? await guardianInput.first().getAttribute('value') : null)
      ?? new URL((await guardianInvite.count() ? await guardianInvite.first().getAttribute('href') : '') ?? '', page.url()).searchParams.get('person');
    expect(invitePerson).toBe(guardianPerson);
    checked = true;
    break;
  }
  expect(checked, 'a visible guardian with an invitation action').toBe(true);
});
