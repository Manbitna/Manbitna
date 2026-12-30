import { test, expect, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import path from 'node:path';
import { INVITE_ACTION, needsDatabase, openInvite } from '../auth/support';

needsDatabase(test.skip);
test.setTimeout(120_000);

async function shot(page: Page, name: string) {
  await page.evaluate(() => document.fonts.ready);
  if (process.env.MANBITNA_013_SHOTS) {
    await page.screenshot({ path: path.join(process.env.MANBITNA_013_SHOTS, `C-${name}.png`), scale: 'css' });
  }
}

test('013 director action sheets and directory match the approved desktop and phone flows', async ({ browser, baseURL }, info) => {
  const phone = info.project.name === 'demo-phone';
  const size = phone ? { width: 390, height: 844 } : { width: 1440, height: 900 };
  const context = await browser.newContext({ ...info.project.use, baseURL, viewport: size });
  const page = await context.newPage();
  const errors: string[] = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.goto('/');
  await page.getByTestId('persona-director').click();
  await page.waitForURL(/\/director\/$/);
  const root = new URL(page.url()).pathname.replace(/\/$/, '');
  await page.goto(`${root}/office/groups`);
  await page.locator('a[href*="/office/groups/"]:visible', { hasText: 'الأولى أ' }).first().click();
  const group = new URL(page.url()).pathname;
  const add = page.locator('.band-actions a[href="#add-pupil"]');
  await expect(add).toBeInViewport();
  await add.click();
  const sheet = page.locator('#add-pupil');
  await expect(sheet).toBeVisible();
  const box = (await sheet.boundingBox())!;
  // Adding pupils opens a centred dialog, no longer a panel at the side.
  if (!phone) expect(Math.abs(box.x + box.width / 2 - size.width / 2)).toBeLessThan(10);
  else expect(box.y + box.height).toBeCloseTo(size.height, 0);
  await shot(page, `group-add-${phone ? 'phone' : 'desktop'}`);
  await page.keyboard.press('Escape');
  await expect(add).toBeFocused();
  await page.goto(`${root}/admin/people?show=all`);
  await expect(page.locator('main .dv')).toHaveCount(1);
  await shot(page, `people-${phone ? 'phone' : 'desktop'}`);
  // 056 FR-020: access status is off until chosen.
  await page.locator('.dv [popovertarget^="dv-c-"]').first().click();
  await page.locator('.dv-cols form:visible').getByLabel('حالة الوصول').check();
  await page.locator('.dv-cols form:visible').getByRole('button', { name: 'حفظ' }).click();
  await expect(page.locator(INVITE_ACTION)).toBeInViewport();
  const inviteSheet = await openInvite(page);
  await expect(page.locator('#invite-sheet input[name="grants"]:checked')).toHaveCount(0);
  await shot(page, `invite-${phone ? 'phone' : 'desktop'}`);
  await page.keyboard.press('Escape');
  await expect(inviteSheet).toBeHidden();
  for (const [label, tag] of [['بلا حساب', 'unlinked'], ['حساب مرتبط', 'linked']] as const) {
    const row = page.locator('tr[data-testid=row]').filter({ hasText: label }).first();
    await row.locator('a.dv-id').click();
    await expect(page.locator('#person-editor')).toBeVisible();
    await expect(page.locator('#person-editor').getByRole('button', { name: 'حفظ التغييرات' })).toBeInViewport({ ratio: 1 });
    await shot(page, `edit-${tag}-${phone ? 'phone' : 'desktop'}`);
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations).toEqual([]);
    await page.keyboard.press('Escape');
  }
  await page.goto(`${root}/office/calendar?tab=rooms`);
  await page.locator('.band-actions a[href="#new-room"]').click();
  await shot(page, `calendar-${phone ? 'phone' : 'desktop'}`);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  expect(errors).toEqual([]);
  const plain = await browser.newContext({ ...info.project.use, baseURL, viewport: size, javaScriptEnabled: false });
  await plain.addCookies(await context.cookies());
  const p = await plain.newPage();
  await p.goto(group);
  await p.locator('.band-actions a[href="#add-pupil"]').click();
  await expect(p.locator('#add-pupil')).toBeVisible();
  const plainBox = (await p.locator('#add-pupil').boundingBox())!;
  if (!phone) expect(Math.abs(plainBox.x + plainBox.width / 2 - size.width / 2)).toBeLessThan(10);
  else expect(plainBox.y + plainBox.height).toBeCloseTo(size.height, 0);
  await shot(p, `group-no-js-${phone ? 'phone' : 'desktop'}`);
  await plain.close();
  await context.close();
});

test('013 French directory and editor retain LTR and enlarged text', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL, viewport: info.project.name === 'demo-phone' ? { width: 390, height: 844 } : { width: 1440, height: 900 } });
  const page = await context.newPage();
  await page.goto('/?lang=fr');
  await page.getByTestId('persona-director').click();
  await page.waitForURL(/\/director\/$/);
  const root = new URL(page.url()).pathname.replace(/\/$/, '');
  await page.goto(`${root}/admin/people`);
  await expect(page.locator('html')).toHaveAttribute('dir', 'ltr');
  await page.locator('tr[data-testid=row]').first().locator('a.dv-id').click();
  await expect(page.locator('#person-editor')).toBeVisible();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  expect(await page.locator('#person-editor').evaluate(d => d.scrollWidth <= d.clientWidth)).toBe(true);
  await shot(page, `edit-fr-zoom-${info.project.name === 'demo-phone' ? 'phone' : 'desktop'}`);
  await context.close();
});
