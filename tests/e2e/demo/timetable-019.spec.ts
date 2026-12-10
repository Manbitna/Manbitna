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
  const label = await page.getByTestId('week-label').innerText();
  await tabs.and(page.locator(':not([aria-current=page])')).first().click();
  await expect(page).not.toHaveURL(new RegExp(first));
  await expect(page.getByTestId('week-label')).toHaveText(label);
  await expect(page.locator('table.wg')).toHaveCount(1);
});

test('a student opens their week from the navigation', async ({ page }) => {
  const root = await enter(page, 'student');
  await follow(page, `${root}/schedule`);
  await expect(page).toHaveURL(new RegExp(`${root}/schedule$`));
  await expect(page.locator('table.wg')).toHaveCount(1);
  await expect(page.getByTestId('child-switch')).toHaveCount(0);
});
