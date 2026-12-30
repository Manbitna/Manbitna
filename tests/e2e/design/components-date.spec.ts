// Visual and behaviour checks for #9 date picker (009 T042, date group).
import { test, expect } from '@playwright/test';
import { looks, open, shot, noHorizontalOverflow } from './matrix-forms';

const PATH = '/design/components/date';

for (const look of looks) {
  test(`date page ${look.style} ${look.theme} ${look.palette}`, async ({ page }) => {
    await open(page, PATH, look);
    await page.locator('.date[data-enhanced="true"]').first().waitFor();
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(shot('date', look), { fullPage: true, animations: 'disabled' });
  });

  test(`date calendar open ${look.style} ${look.theme} ${look.palette}`, async ({ page }) => {
    await open(page, PATH, look);
    await page.locator('#d_rest').locator('xpath=ancestor::div[contains(@class,"field")][1]').locator('.date-open').click();
    await expect(page.locator('.date-pop:visible')).toHaveCount(1);
    await expect(page).toHaveScreenshot(shot('date-open', look), { animations: 'disabled' });
  });
}

test('without the island the field is a native date input', async ({ browser }) => {
  const ctx = await browser.newContext({ javaScriptEnabled: false, locale: 'ar-DZ' });
  const page = await ctx.newPage();
  await page.goto(PATH);
  await expect(page.locator('#d_rest')).toHaveAttribute('type', 'date');
  await expect(page.locator('.date-open')).toHaveCount(0);
  await ctx.close();
});

test('the calendar shows the school weekends, Hijri under Gregorian, and picks a day', async ({ page }) => {
  await page.goto(PATH);
  const field = page.locator('.date').first();
  await field.locator('.date-open').click();
  const pop = field.locator('.date-pop');
  await expect(pop).toBeVisible();
  // Algeria: Friday and Saturday are the weekend; the Hijri day is under each Gregorian one.
  await expect(pop.locator('.cal-day[data-weekend="true"]').first()).toBeVisible();
  const weekdays = await pop.locator('.cal-day').evaluateAll((els) => els.map((e) => e.getAttribute('data-weekend')));
  expect(weekdays.filter(Boolean).length).toBeGreaterThanOrEqual(8); // December 2026 has 4 Fridays and 5 Saturdays
  await expect(pop.locator('.cal-h').first()).toBeVisible();
  // Dec 3 2026 is selected; pick the 17th.
  await expect(pop.locator('.cal-day[aria-pressed="true"] .cal-d')).toHaveText('3');
  await pop.locator('.cal-day[data-d="17"]').click();
  await expect(pop).toBeHidden();
  await expect(field.locator('input[type="hidden"][name="d_rest"]')).toHaveValue('2026-12-17');
  await expect(page.locator('#d_rest')).toHaveValue('17/12/2026');
});

test('typing a date in Arabic-Indic digits is understood', async ({ page }) => {
  await page.goto(PATH);
  const input = page.locator('#d_empty');
  await input.fill('٢٠٢٦-١٢-٢٥');
  await input.blur();
  await expect(page.locator('input[type="hidden"][name="d_empty"]')).toHaveValue('2026-12-25');
});

test('Escape closes the calendar and returns focus to its button', async ({ page }) => {
  await page.goto(PATH);
  const btn = page.locator('.date').first().locator('.date-open');
  await btn.click();
  await page.keyboard.press('Escape');
  await expect(page.locator('.date-pop:visible')).toHaveCount(0);
  await expect(btn).toBeFocused();
});

test('a second school gets its own weekend, Hijri-only days and Arabic-Indic digits', async ({ page }) => {
  await page.goto(PATH);
  const field = page.locator('.date').filter({ has: page.locator('#e_rest') });
  await field.locator('.date-open').click();
  const pop = field.locator('.date-pop');
  await expect(pop.locator('.cal-h')).toHaveCount(0);
  await expect(pop.locator('.cal-title')).toContainText(/[٠-٩]/);
  await expect(pop.locator('.cal-wd').first()).toHaveText('السبت'); // the week starts on Saturday
  await expect(page.locator('#e_rest')).toHaveValue(/^[٠-٩]{2}\/[٠-٩]{2}\/[٠-٩]{4}$/);
});

test('a range takes two picks', async ({ page }) => {
  await page.goto(PATH);
  const field = page.locator('.date').filter({ has: page.locator('#e_range') });
  await field.locator('.date-open').first().click();
  const pop = field.locator('.date-pop');
  await pop.locator('.cal-day[data-d="5"]').click();
  await pop.locator('.cal-day[data-d="9"]').click();
  await expect(pop).toBeHidden();
  await expect(field.locator('input[type="hidden"][name="e_range"]')).toHaveValue(/-\d\d-05$/);
  await expect(field.locator('input[type="hidden"][name="e_range_to"]')).toHaveValue(/-\d\d-09$/);
});

test('calendar days are at least 44 px', async ({ page }) => {
  await page.goto(PATH);
  const field = page.locator('.date').first();
  await field.locator('.date-open').click();
  const box = (await field.locator('.cal-day').first().boundingBox())!;
  expect(box.height).toBeGreaterThanOrEqual(44);
  expect(box.width).toBeGreaterThanOrEqual(40);
});
