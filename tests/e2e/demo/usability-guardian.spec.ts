// The demo guardian's two children stay distinguishable at 200% text (015 FR-023, T008).
//
// The demo school's guardian persona is the mother of two enrolled children, which is what the child switcher
// of the family home is for. On a phone at 200% text both children are identified by their full names, nothing
// swipes sideways, nothing is cut off, and choosing the second child shows that child's own page. The demo
// build's bar sits in the demo strip above the shell: the skip link still lands on the page, not on the strip.
// Runs on the demo devserver (playwright.config.ts: projects `demo` and `demo-phone`). Fictional data only.
import { expect, test, type Browser } from '@playwright/test';
import { needsDatabase } from '../auth/support';

needsDatabase(test.skip);

async function enterAsGuardian(browser: Browser, baseURL: string | undefined, use: object) {
  const context = await browser.newContext({ ...use, baseURL, storageState: undefined });
  const page = await context.newPage();
  await page.goto('/');
  await page.getByTestId('persona-guardian').click();
  await page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/guardian\/$/);
  return { context, page };
}

test('both children are told apart whole at 200% text, and the second opens its own page', async ({ browser, baseURL }, info) => {
  const { context, page } = await enterAsGuardian(browser, baseURL, info.project.use);
  await page.setViewportSize({ width: 390, height: 844 });
  const kids = page.locator('.kids .kid');
  await expect(kids).toHaveCount(2);

  for (const text of ['100%', '200%']) {
    if (text === '200%') await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
    expect(await page.locator('.kids').evaluate((el) => el.scrollWidth - el.clientWidth), `${text}: nothing to swipe`).toBeLessThanOrEqual(1);
    const names = new Set<string>();
    for (const kid of await kids.all()) {
      const name = (await kid.locator('b').innerText()).replace(/\s+/g, ' ').trim();
      names.add(name);
      const [k, n] = [(await kid.boundingBox())!, (await kid.locator('b').boundingBox())!];
      expect(k.x, `${text} ${name}`).toBeGreaterThanOrEqual(-0.5);
      expect(k.x + k.width, `${text} ${name}: inside the screen`).toBeLessThanOrEqual(390.5);
      expect(n.x + n.width, `${text} ${name}: the whole name is inside its pill`).toBeLessThanOrEqual(k.x + k.width + 1);
      expect(n.y + n.height, `${text} ${name}: and above the pill's bottom edge`).toBeLessThanOrEqual(k.y + k.height + 1);
      expect(await kid.locator('b').evaluate((el) => el.scrollWidth - el.clientWidth), `${text} ${name}: not cut off`).toBeLessThanOrEqual(1);
      expect(k.height, `${text} ${name}: a 44 px target`).toBeGreaterThanOrEqual(43.5);
    }
    expect(names.size, `${text}: two different names`).toBe(2);
    await expect(page.locator('.kids .kid[aria-current]')).toHaveCount(1);
  }

  // The second child's page says whose it is, and the switcher still marks the chosen one.
  const second = kids.nth(1);
  const secondName = (await second.locator('b').innerText()).replace(/\s+/g, ' ').trim();
  await second.click();
  await expect(page).toHaveURL(/child=/);
  await expect(page.locator('.kids .kid[aria-current] b')).toHaveText(secondName);
  await expect(page.locator('main .fam-who b').first()).toContainText(secondName.split(' ')[0]);
  await context.close();
});

test('the demo strip is not on the way: Skip, Enter, Tab reaches the page', async ({ browser, baseURL }, info) => {
  const { context, page } = await enterAsGuardian(browser, baseURL, info.project.use);
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  expect(await page.evaluate(() => document.activeElement?.id)).toBe('main');
  await page.keyboard.press('Tab');
  expect(await page.evaluate(() => !!document.activeElement?.closest('main'))).toBe(true);
  expect(await page.evaluate(() => !!document.activeElement?.closest('.demo-strip, .app-rail, dialog'))).toBe(false);
  await context.close();
});
