// One person, several roles or schools (feature 001 T065; US4, FR-013, FR-014, SC-004; quickstart V8
// and V9; components #16 school header and #17 context switcher).
//
// Amina is a teacher and a guardian at Sidr; Yusuf is the Sidr administrator and a teacher at Nour.
// Switching from the header takes two taps (open the switcher, choose a row) and changes the header,
// the navigation, the home and the look of the school. Runs against the devserver with a fresh seeded
// database; the sign-in codes are read from the dev mailer. Fictional data only.
import { test, expect, type Page } from '@playwright/test';
import { AMINA, YUSUF, needsDatabase, sessionCookies } from './support';
import { portOf, withLock } from '../locks';

needsDatabase(test.skip);

/** Switches context from the header: tap 1 opens the switcher, tap 2 chooses the row. Returns the taps. */
async function switchTo(page: Page, row: string): Promise<number> {
  let taps = 0;
  await page.locator('.school-trigger').click();
  taps++;
  await expect(page.locator('dialog.context-switcher')).toBeVisible();
  await page.locator('dialog.context-switcher').locator(`a.switch-row[href="${row}"]`).click();
  taps++;
  await page.waitForURL(`**${row}`);
  return taps;
}

test('Amina signs in to a chooser with her two contexts and switches teacher to guardian in two taps', async ({
  browser,
  baseURL,
}, info) => {
  const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  await context.addCookies(await sessionCookies(browser, baseURL!, AMINA));
  const page = await context.newPage();

  // Two contexts: the chooser lists both as "school · role · person".
  await page.goto('/choose');
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  const rows = page.locator('[data-testid="contexts"] a.switch-row');
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toContainText('مدرسة السدر');
  await expect(page.locator('[data-testid="contexts"]')).toContainText('المعلّم · أمينة بوزيد');
  await expect(page.locator('[data-testid="contexts"]')).toContainText('وليّ الأمر · أمينة بوزيد');

  // The teacher context: her home, her header.
  await page.locator('a.switch-row[href="/s/sidr/teacher/"]').click();
  await expect(page).toHaveURL(/\/s\/sidr\/teacher\/$/);
  await expect(page.locator('.school-name')).toHaveText('مدرسة السدر');
  await expect(page.locator('.school-person')).toContainText('المعلّم');
  await expect(page.locator('[data-section="next_session"]')).toBeVisible();

  // V8: switching to the guardian view is two taps, and the header follows the active role.
  const taps = await switchTo(page, '/s/sidr/guardian/');
  expect(taps, 'SC-004: at most two taps').toBeLessThanOrEqual(2);
  await expect(page).toHaveURL(/\/s\/sidr\/guardian\/$/);
  // The guardian home belongs to user story 3 (it answers the 404 page until then); what 004 proves is
  // that the teacher's pages are not readable from here and the context is the one that was chosen.
  await expect(page.locator('[data-section="next_session"]')).toHaveCount(0);
  await expect(page.locator('[data-section="registers_due"]')).toHaveCount(0);

  // Back to the teacher: the teacher home again, nothing of the guardian view.
  await page.goto('/s/sidr/teacher/');
  await expect(page.locator('.school-person')).toContainText('المعلّم');
  await expect(page.locator('dialog.context-switcher a.switch-row[aria-current="true"]')).toHaveAttribute('href', '/s/sidr/teacher/');
  await context.close();
});

test('Yusuf switches school in two taps and nothing of the other school stays', async ({ browser, baseURL }, info) => {
  // Nour's name is read below; the settings spec renames Nour under this lock (feature 001 V7).
  await withLock(portOf(baseURL), 'nour-settings', async () => {
    const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
    await context.addCookies(await sessionCookies(browser, baseURL!, YUSUF));
    const page = await context.newPage();

    // V9: administrator at Sidr. His account prefers French, so the pages are French, left to right.
    await page.goto('/s/sidr/administrator/');
    await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
    await expect(page.locator('html')).toHaveAttribute('dir', 'ltr');
    await expect(page.locator('.school-person')).toContainText('Responsable administratif');
    await expect(page.locator('html')).toHaveAttribute('data-palette', 'sidr');
    await expect(page.locator('.school-name')).toHaveText('مدرسة السدر');
    // 012 FR-025: the administrator's home is the director's layout, restricted to what he may see.
    // 027 view 1: the quick tasks (enrolment is one of them); 012 FR-045: the rows that wait for him.
    await expect(page.locator('[data-block="decisions"]')).toBeVisible();
    await expect(page.locator('[data-block="quick-tasks"] a[href$="/students/new"]')).toBeVisible();

    // Two taps to Nour, where he is a teacher.
    const taps = await switchTo(page, '/s/nour/teacher/');
    expect(taps).toBeLessThanOrEqual(2);
    await expect(page.locator('html')).toHaveAttribute('data-palette', 'nour');
    await expect(page.locator('html')).toHaveAttribute('data-style', 'waha');
    await expect(page.locator('.school-name')).toHaveText('مدرسة النور');
    await expect(page.locator('.school-person')).toContainText('Enseignant');
    // The counts and the navigation are the teacher's, not the administrator's.
    // Yusuf is Nour's cover coordinator in the 004 fixtures (T040/T076), so his teacher home includes cover_desk.
    // 012 FR-022: the registers to take are a section only while there is one, which depends on the hour.
    const due = await page.locator('.home-section[data-section="registers_due"]').count();
    expect(await page.locator('.home-section').count()).toBe(3 + due);
    await expect(page.locator('[data-decision]')).toHaveCount(0);
    await expect(page.locator('[data-section="office_inbox"]')).toHaveCount(0);
    await expect(page.locator('.app-page')).not.toContainText('مدرسة السدر'); // the page itself; the switcher rightly lists both
    // The switcher still offers the way back, and marks where he is.
    await page.locator('.school-trigger').click();
    await expect(page.locator('dialog.context-switcher a.switch-row[aria-current="true"]')).toHaveAttribute('href', '/s/nour/teacher/');
    await expect(page.locator('dialog.context-switcher a.switch-row[href="/s/sidr/administrator/"]')).toBeVisible();

    // Direct links to the other school's pages in the wrong role are refused with no data.
    const refused = await page.goto('/s/sidr/teacher/');
    expect(refused?.status()).toBe(403);
    await expect(page.locator('body')).not.toContainText('Prochaine séance');
    const noOverflow = await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth);
    expect(noOverflow, 'no horizontal scroll').toBe(true);
    await context.close();
  });
});
