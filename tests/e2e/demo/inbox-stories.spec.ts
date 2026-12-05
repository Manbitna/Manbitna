// FR-013–FR-017. Private demo enquiries and the student's own enquiry form.
import { test, expect, type Page } from '@playwright/test';
import { needsDatabase } from '../auth/support';

needsDatabase(test.skip);

async function choose(page: Page, persona: string) {
  const role = await page.request.post('/demo/role', {
    form: { persona, lang: 'ar' }, headers: { 'sec-fetch-site': 'same-origin' },
  });
  expect(role.ok()).toBeTruthy();
}

test('office assignment keeps family messages private and an audited review shows the reason', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('persona-guardian').click();
  await page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/guardian\/$/);
  const slug = new URL(page.url()).pathname.split('/')[2];
  const base = `/s/${slug}`;
  const secondChild = page.locator('.kids .kid').nth(1);
  const child = new URL((await secondChild.getAttribute('href'))!, page.url()).searchParams.get('child')!;
  await secondChild.click();
  await page.getByRole('link', { name: 'مراسلة المدرسة' }).click();
  await expect(page.locator('#enquiry-child')).toHaveValue(child);
  await expect(page.locator('#office-enquiry')).toBeInViewport();
  const first = 'هل موعد الحصة التجريبية يوم الأربعاء؟';
  await page.locator('#enquiry-message').fill(first);
  await page.locator('form:has(#enquiry-message) button[type="submit"]').click();
  await expect(page.getByTestId('inbox-thread-entries')).toContainText(first);
  const thread = new URL(page.url()).pathname.split('/').at(-1);

  await choose(page, 'administrator');
  await page.goto(`${base}/administrator/inbox/threads?view=office`);
  await page.locator(`a[href$="/threads/${thread}"]`).click();
  await expect(page.getByTestId('inbox-thread-entries')).toContainText(first);
  await page.locator('form[action$="/resolve"] button').click();
  await expect(page.locator('form[action$="/resolve"]')).toHaveCount(0);

  await choose(page, 'director');
  const review = `${base}/director/inbox/threads/${thread}`;
  expect((await page.goto(review))?.status()).toBe(404);
  await page.goto(`${review}?review=1`);
  await expect(page.getByTestId('inbox-thread-entries')).toHaveCount(0);
  const reason = 'مراجعة متابعة تجريبية';
  await page.locator('#thread-reason').fill(reason);
  await page.locator('form[action$="/reviews"] button').click();
  await expect(page.getByTestId('inbox-thread-entries')).toContainText(first);
  await expect(page.locator('form[action$="/messages"]')).toHaveCount(0);

  await choose(page, 'guardian');
  await page.goto(`${base}/guardian/inbox/threads/${thread}`);
  await expect(page.getByTestId('inbox-thread-entries')).toContainText(reason);
  const again = 'أرجو تأكيد الموعد التجريبي';
  await page.locator('#thread-message').fill(again);
  await page.locator('form[action$="/messages"] button').click();
  await expect(page.getByTestId('inbox-thread-entries')).toContainText(again);
  await choose(page, 'administrator');
  await page.goto(`${base}/administrator/inbox/threads/${thread}`);
  await expect(page.locator('form[action$="/resolve"] button')).toBeVisible();
});

test('the student enquiry offers one child and routes to the office', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('persona-student').click();
  await page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/student\/$/);
  const slug = new URL(page.url()).pathname.split('/')[2];
  await page.goto(`/s/${slug}/student/inbox/threads`);
  await expect(page.locator('#enquiry-child option')).toHaveCount(1);
  const message = 'أين تقام الحصة التجريبية؟';
  await page.locator('#enquiry-message').fill(message);
  await page.locator('form:has(#enquiry-message) button[type="submit"]').click();
  await expect(page.getByTestId('inbox-thread-entries')).toContainText(message);
});
