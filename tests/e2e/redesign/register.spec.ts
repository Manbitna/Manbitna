// The office fills and sends a register from the session page, reviews it, then corrects it (feature 027 T024;
// FR-008, FR-010–013, SC-002). A one-off session of the Nour fixtures keeps the permanent submit out of the shared ones.
import { expect, test } from '@playwright/test';
import { needsDatabase } from '../auth/support';
import { withOneOffRegister } from '../attendance-support';

test.describe('027 US2: the office register', () => {
  test.setTimeout(120_000);
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('mark, undo and refill, review, send, correct; the history keeps both', async ({ browser, baseURL }, info) => {
    const url = baseURL ?? 'http://localhost:8787';
    await withOneOffRegister(browser, await (await browser.newContext({ baseURL: url })).newPage(), url, info.project.name === 'phone' ? '00:35' : '00:20', async ({ href, officeCookies }) => {
      const ctx = await browser.newContext({ ...info.project.use, baseURL: url });
      await ctx.addCookies(officeCookies!);
      const page = await ctx.newPage();
      const office = href.replace('/teacher/', '/director/');
      await page.goto(`${office}?ret=${encodeURIComponent('/s/nour/director/office/today')}`);

      await expect(page.getByTestId('register-form')).toBeVisible();
      const rows = page.getByTestId('register-form').locator('[data-student-row]');
      const total = await rows.count();
      expect(total).toBeGreaterThan(2);
      const idOf = (i: number) => rows.nth(i).getAttribute('data-student-id');
      const [absent, late] = [(await idOf(0))!, (await idOf(1))!];

      await page.locator(`[data-student-id="${absent}"] label[data-status="absent"]:visible`).click({ force: info.project.name === 'phone' });
      await page.locator(`[data-student-id="${late}"] label[data-status="late"]:visible`).click({ force: info.project.name === 'phone' });

      // Mark the rest present fills blanks only; undo takes back exactly those and keeps the two choices.
      await page.getByTestId('btn-mark-remaining').click({ force: info.project.name === 'phone' });
      await expect(page.locator('input[value="present"]:checked')).toHaveCount(total - 2);
      await page.locator('[data-undo-remaining]').click({ force: info.project.name === 'phone' });
      await expect(page.locator('input:checked')).toHaveCount(2);
      await page.getByTestId('btn-mark-remaining').click({ force: info.project.name === 'phone' });
      await expect(page.locator('input:checked')).toHaveCount(total);

      // Review names the exceptions; nothing is sent until the confirmation.
      await page.getByTestId('btn-review').click({ force: info.project.name === 'phone' });
      await expect(page.getByTestId('register-review')).toBeVisible();
      await expect(page.getByTestId('review-exceptions').locator('li')).toHaveCount(2);
      await expect(page.getByTestId('register-state')).not.toHaveAttribute('data-register-state', 'submitted');
      await page.getByTestId('btn-confirm-submit').click({ force: info.project.name === 'phone' });

      await expect(page.getByTestId('register-state')).toHaveAttribute('data-register-state', 'submitted');
      await expect(page.getByTestId('register-submitter')).toBeVisible();
      await expect(page.getByTestId('return-link')).toHaveAttribute('href', /office\/today/);
      await expect(page.getByTestId('office-pupil-row')).toHaveCount(total);
      await expect(page.getByTestId('mark-origin').first()).not.toBeEmpty();

      // A correction asks for the state and a reason, and lands in the history; the register stays sent.
      const row = page.locator(`#pupil-${late}`);
      await row.locator('[data-sheet-open]').click();
      const sheet = page.locator(`#correct-${late}`);
      await sheet.locator('select[name="to_mark"]').selectOption('present');
      await sheet.locator('input[name="reason"]').fill('وصل متأخرًا وتبيّن أنه كان حاضرًا');
      await sheet.locator('button[type="submit"]').click();
      await expect(page.getByTestId('correction-history-row')).toHaveCount(1);
      await expect(page.getByTestId('register-state')).toHaveAttribute('data-register-state', 'submitted');
      await ctx.close();
    });
  });
});
