// 009 FR-035: a form with a missing or unreadable field is not sent, and typed text stays.
import { test, expect } from '@playwright/test';
import { needsDatabase, sessionCookies, DIRECTOR } from './auth/support';

needsDatabase(test.skip);

test('adding a student with fields missing sends nothing and says which', async ({ page, browser, baseURL }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const posts: string[] = [];
  page.on('request', (r) => r.method() === 'POST' && posts.push(r.url()));
  await page.goto('/s/sidr/director/students/new');
  const dob = page.locator('#date_of_birth');
  const send = page.locator('.task-foot button[type="submit"]');

  await send.click();
  await expect(page.locator('#name_ar')).toBeFocused();
  for (const field of ['#name_ar', '#date_of_birth']) await expect(page.locator(field)).toHaveAttribute('aria-invalid', 'true');
  await expect(page.locator('.fmsg[data-client]').first()).toBeVisible();

  await dob.fill('12/5');
  await dob.blur();
  await send.click();
  await expect(dob).toHaveValue('12/5');
  expect(posts).toEqual([]);

  await dob.fill('12052015');
  await dob.blur();
  await expect(page.locator('input[type="hidden"][name="date_of_birth"]')).toHaveValue('2015-05-12');
  // 009 FR-038: the field shows day, month, year.
  await expect(dob).toHaveValue('12/05/2015');
});
