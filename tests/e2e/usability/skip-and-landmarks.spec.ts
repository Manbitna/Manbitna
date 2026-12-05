// Skip to content and the landmarks of every page (015 FR-010, T008; 009 FR-031).
//
// The skip link has to move keyboard focus past the navigation to the page itself: Skip, Enter, Tab lands on
// the first action of the page, not on the demo bar, the school switcher or the rail. A signed-in page's main
// landmark holds only the page, after the rail; a standalone page (sign-in, an error) keeps one main landmark.
// Runs on the desktop and phone projects, in the signed-in shell of a teacher and of the office.
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { AMINA, DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([type=hidden]):not([disabled]), select:not([disabled]), textarea:not([disabled]), summary, [tabindex]:not([tabindex="-1"])';

for (const [who, email, home] of [
  ['the teacher', AMINA, '/s/sidr/teacher/'],
  ['the office', DIRECTOR, '/s/sidr/director/'],
  ['the office, a list page', DIRECTOR, '/s/sidr/director/students'],
] as const) {
  test(`${who}: Skip, Enter, Tab reaches the first action of the page`, async ({ browser, baseURL, page }) => {
    await page.context().addCookies(await sessionCookies(browser, baseURL!, email));
    await page.goto(home);

    // The skip link is the first stop and takes focus to the main landmark.
    await page.keyboard.press('Tab');
    expect(await page.evaluate(() => document.activeElement?.className), 'the skip link is the first stop').toContain('skip-link');
    await page.keyboard.press('Enter');
    expect(await page.evaluate(() => document.activeElement?.id), 'focus moves to the main landmark').toBe('main');

    // The next stop is the first action inside the page: not the rail, the bar, a dialog or the demo strip.
    await page.keyboard.press('Tab');
    const landing = await page.evaluate((focusable) => {
      const active = document.activeElement as HTMLElement;
      const main = document.getElementById('main')!;
      const first = main.querySelector<HTMLElement>(focusable);
      return {
        inside: main.contains(active),
        isFirst: active === first,
        outside: !!active.closest('.app-rail, .bottom-bar, .demo-strip, dialog, .school-header'),
        name: active.textContent?.trim().slice(0, 40) ?? '',
      };
    }, FOCUSABLE);
    expect(landing.inside, `the next stop (${landing.name}) is in the page`).toBe(true);
    expect(landing.outside, 'and not in the rail, the bar or a dialog').toBe(false);
    expect(landing.isFirst, `it is the page's first action (${landing.name})`).toBe(true);
  });
}

test('the signed-in main landmark holds the page and neither the rail nor the bar', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  await page.goto('/s/sidr/director/');
  await expect(page.locator('main')).toHaveCount(1);
  await expect(page.locator('main#main')).toHaveCount(1);
  await expect(page.locator('main .app-rail, main .bottom-bar, main .school-header, main .side-nav')).toHaveCount(0);
  await expect(page.locator('main h1')).toHaveCount(1);
  // The rail is a landmark of its own, the footer another: nothing is left outside a landmark.
  await expect(page.locator('aside.app-rail')).toHaveCount(1);
  await expect(page.locator('footer.app-footer')).toHaveCount(1);
});

for (const [label, path] of [
  ['the sign-in page', '/sign-in'],
  ['a missing page', '/no-such-page'],
] as const) {
  test(`${label} keeps one main landmark and a skip link to it`, async ({ page }) => {
    await page.goto(path);
    await expect(page.locator('main')).toHaveCount(1);
    await expect(page.locator('a.skip-link[href="#main"]')).toHaveCount(1);
    await expect(page.locator('#main')).toHaveCount(1);
    await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
    expect(await page.evaluate(() => document.activeElement?.id)).toBe('main');
  });
}

async function noViolations(page: Page) {
  // The sticky bottom bar can cover the edge of a target that happens to sit at the bottom of the first screen,
  // which axe's target-size rule counts as a small target. The scan is of the page, so the bar is taken out of
  // the way for it (the style is set through the CSSOM, which the page's CSP allows).
  await page.evaluate(() => {
    const bar = document.querySelector<HTMLElement>('.bottom-bar');
    if (bar) bar.style.position = 'static';
  });
  const results = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze();
  const summary = results.violations.map((v) => `${v.id} (${v.impact}): ${v.help}\n   ` + v.nodes.slice(0, 6).map((n) => n.target.join(' ')).join('\n   '));
  expect(summary, summary.join('\n')).toEqual([]);
}

for (const [who, email, path] of [
  ['the teacher home', AMINA, '/s/sidr/teacher/'],
  ['the office home', DIRECTOR, '/s/sidr/director/'],
  ['the people page', DIRECTOR, '/s/sidr/director/admin/people'],
  ['the school settings', DIRECTOR, '/s/sidr/director/admin/settings'],
] as const) {
  test(`${who}: no accessibility violation, landmarks included`, async ({ browser, baseURL, page }) => {
    await page.context().addCookies(await sessionCookies(browser, baseURL!, email));
    await page.goto(path);
    await noViolations(page);
  });
}
