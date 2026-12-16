import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { TIMETABLES, FIRST_A, SECOND_B, THIRD_A, QURAN, addSlot, createSpecial, discard } from './support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

// Like the editor suite, these tests may wait while another spec holds the shared timetable lock.
test.setTimeout(120_000);
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

test('013 dense concurrent slots remain readable and selectable through native disclosure', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  await withLock(portOf(baseURL), 'timetable', async () => {
    const editor = await createSpecial(page, 'تزامن تجريبي 013', 8, 20);
    try {
      for (const group of [FIRST_A, SECOND_B, THIRD_A, QURAN]) {
        await addSlot(page, editor, { group, day: '3', start: '13:00', end: '14:00' });
        await expect(page.locator('.banner').first()).toContainText('أُضيفت الحصة');
      }
      await page.goto(`${editor}?day=3`);
      const overflow = page.locator('.wg-col[data-weekday="3"] .wg-overflow');
      await expect(overflow).toHaveCount(1);
      await overflow.locator('summary').click();
      await expect(overflow.locator('.wg-slot:visible')).toHaveCount(4);
      await overflow.locator('.wg-slot').first().click();
      await expect(page.locator('#slot-sheet')).toBeVisible();
    } finally {
      await discard(page, editor);
    }
  });
});

test('013 overview: current, preparing, folded history and labelled default copy', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  await withLock(portOf(baseURL), 'timetable', async () => {
    await page.goto(TIMETABLES);
    await expect(page.getByTestId('tt-current')).toContainText('الجدول المعمول به');
    await expect(page.getByTestId('week-overview')).toBeVisible();
    await expect(page.getByTestId('tt-history')).not.toHaveAttribute('open');
    await page.locator('.band-actions a').click();
    await expect(page.locator('#prepare-sheet')).toBeVisible();
    await expect(page.locator('#create_clone_from_id option:checked')).toContainText('نسخة من الجدول المعمول به');
    await page.keyboard.press('Escape');
    await expect(page.locator('#prepare-sheet')).toBeHidden();
    const editor = await createSpecial(page, 'فترة تجريبية 013', 100, 120);
    try {
      await page.goto(TIMETABLES);
      await expect(page.getByTestId('tt-drafts')).toContainText('فترة تجريبية 013');
      await expect(page.getByTestId('tt-drafts')).toContainText('جدول فارغ');
      await expect(page.getByTestId('tt-drafts').getByRole('link', { name: 'معاينة قبل النشر' })).toHaveAttribute('href', `${editor}/publish`);
      const results = await new AxeBuilder({ page }).include('.tt-index').analyze();
      expect(results.violations).toEqual([]);
    } finally {
      await discard(page, editor);
    }
  });
});

test('013 preparation sheet works without JS and refused submit keeps values', async ({ browser, baseURL }, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL, javaScriptEnabled: false });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();
  await page.goto(TIMETABLES);
  await page.locator('.band-actions a').click();
  await expect(page.locator('#prepare-sheet')).toBeVisible();
  await page.locator('#create_label').fill('اسم محفوظ');
  await page.locator('#create_clone_from_id').selectOption('');
  await page.locator('#prepare-sheet button[type=submit]').click();
  await expect(page.locator('#prepare-sheet')).toHaveAttribute('open');
  await expect(page.locator('#create_label')).toHaveValue('اسم محفوظ');
  await expect(page.locator('#create_clone_from_id')).toHaveValue('');
  expect(await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth)).toBe(false);
  await context.close();
});
