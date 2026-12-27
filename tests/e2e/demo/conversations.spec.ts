import { test, expect } from '@playwright/test';
import { needsDatabase } from '../auth/support';

needsDatabase(test.skip);
test.setTimeout(120_000);

test('054 director opens a private message from the create list, replies and finds it again', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('persona-director').click();
  await page.waitForURL(/\/director\/$/);
  const base = `${new URL(page.url()).pathname}conversations`;

  await page.goto(base);
  await page.getByTestId('conv-new-message').click();
  const person = page.getByTestId('conv-recipient').first();
  const name = (await person.locator('.conv-entry-name').innerText()).trim();
  await person.click();
  await expect(page.getByTestId('conv-composer')).toBeVisible();

  const text = 'رسالة خيالية للاختبار';
  await page.getByTestId('conv-composer').locator('textarea').fill(text);
  await page.getByTestId('conv-composer').locator('button[type="submit"]').click();
  await expect(page.getByTestId('conv-stream')).toContainText(text);

  await page.goto(`${base}?q=${encodeURIComponent(name)}`);
  await expect(page.getByTestId('conversations-list')).toContainText(name);
});
