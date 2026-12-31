// Overlapping lessons stay readable and selectable at every width (015 FR-005, T008; 013 FR-006, FR-007).
//
// The Sidr fixture teaches two groups at the same time, 08:00-09:00 from Sunday to Thursday (the first group A
// with Amina in room 1 and the second group B with Hala in room 2), so the office's published timetable has two
// simultaneous lessons on five days. The table measures its own container, which is what is left beside the
// tablet rail, not the screen: one day at a time with the seven-day switcher when it is too narrow for seven
// readable days; lessons that overlap share their day's width, none behind a count (066 FR-004). A page that
// merely has no horizontal overflow is not enough: each lesson's group, time and room must be readable, and
// each lesson must be reachable. Runs on the desktop project, which sets its own viewport sizes.
import { expect, test, type Locator, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

const WIDTHS = [390, 600, 768, 1024, 1280];
const SUNDAY = '7';
const SATURDAY = '6';
const FIRST = 'الأولى أ';
const SECOND = 'الثانية ب';

/** The published timetable's table, on the day asked for. */
async function openTable(page: Page, day = SUNDAY) {
  await page.goto('/s/sidr/director/office/timetables/versions');
  await page.locator('[data-testid=tt-row][data-state=current] a.dv-id').click();
  await expect(page.locator('table.wg')).toBeVisible();
  await page.goto(`${new URL(page.url()).pathname}?day=${day}`);
}

/** The block is on top at its centre: nothing covers it, so a tap or click reaches it. */
async function reachable(block: Locator) {
  await block.scrollIntoViewIfNeeded();
  return block.evaluate((el) => {
    const r = el.getBoundingClientRect();
    const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return !!top && el.contains(top);
  });
}

/**
 * Nothing makes the table scroll sideways. At 100% text the whole page must not (013 FR-007); at 200% the
 * facts above the grid can be a few pixels wider than a narrow tablet content area for reasons of their own
 * (the details list), so only the table's own box is held to it there.
 */
async function noSidewaysScroll(page: Page, why: string, text = '100%') {
  if (text === '100%') {
    expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth), why).toBeLessThanOrEqual(1);
  }
  const wrap = page.locator('.wg-wrap');
  expect(await wrap.evaluate((el) => el.scrollWidth - el.clientWidth), `${why} (the table's box)`).toBeLessThanOrEqual(1);
  const box = (await wrap.boundingBox())!;
  expect(box.x + box.width, `${why} (the table ends inside the page)`).toBeLessThanOrEqual((page.viewportSize()?.width ?? 0) + 1);
}

/** Both lessons of Sunday 08:00, side by side on the week drawn to scale (066 FR-004). */
async function bothLessons(page: Page) {
  const lessons = page.locator('.wg-col[data-weekday="7"] .wg-lesson[data-start="08:00"]:visible');
  await expect(lessons).toHaveCount(2);
  return lessons;
}

for (const text of ['100%', '200%']) {
  test(`two simultaneous lessons can be read and selected at ${WIDTHS.join(', ')} px with ${text} text`, async ({ browser, baseURL, page }, info) => {
    test.skip(info.project.name !== 'desktop', 'this spec sets its own viewport sizes');
    await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 900 });
      await openTable(page);
      if (text === '200%') await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
      const where = `${width}px, ${text}`;
      await noSidewaysScroll(page, `${where}: no sideways scroll`, text);

      const blocks = await bothLessons(page);
      expect(await blocks.count(), `${where}: both lessons`).toBe(2);
      await expect(blocks.filter({ hasText: FIRST }), where).toHaveCount(1);
      await expect(blocks.filter({ hasText: SECOND }), where).toHaveCount(1);
      for (const block of await blocks.all()) {
        // The hours are on the axis and in the block's full text; the group is read on the block.
        await expect(block, where).toHaveAttribute('aria-label', /08:00.*09:00/);
        expect(await reachable(block), `${where}: reachable`).toBe(true);
        const box = (await block.boundingBox())!;
        expect(box.height, `${where}: at least a 44 px target`).toBeGreaterThanOrEqual(43.5);
        expect(box.width, `${where}: at least a 44 px target`).toBeGreaterThanOrEqual(43.5);
      }
      // Side by side lanes do not sit on top of each other.
      const [a, b] = await Promise.all([blocks.nth(0).boundingBox(), blocks.nth(1).boundingBox()]);
      expect(a!.x + a!.width <= b!.x + 1 || b!.x + b!.width <= a!.x + 1, `${where}: lanes do not overlap`).toBe(true);
      // Either lesson opens: its own page (the slot's details) follows the tap.
      await blocks.filter({ hasText: SECOND }).click();
      await expect(page.locator('#slot-sheet'), where).toBeVisible();
      await expect(page.locator('#slot-sheet'), where).toContainText(SECOND);
      await noSidewaysScroll(page, `${where}: no sideways scroll with the details open`, text);
    }
  });
}

test('the table is the whole week where it has room and one day with a seven-day switcher where it has not', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'this spec sets its own viewport sizes');
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 900 });
    await openTable(page);
    const whole = width >= 1280;
    // Every day stays in the table and in the switcher, Saturday included.
    await expect(page.locator('.wg-head[scope=col]')).toHaveCount(7);
    await expect(page.locator('.wg-day-picker a')).toHaveCount(7);
    await expect(page.locator('.wg-head:visible'), `${width}px`).toHaveCount(whole ? 7 : 1);
    await expect(page.locator('.wg-day-picker'), `${width}px`).toBeVisible({ visible: !whole });
    if (!whole) {
      const picker = page.locator('.wg-day-picker a');
      for (const link of await picker.all()) {
        const box = (await link.boundingBox())!;
        expect(box.height, `${width}px: the day links are 44 px targets`).toBeGreaterThanOrEqual(43.5);
      }
      await page.locator(`.wg-day-picker a[data-weekday="${SATURDAY}"]`).click();
      await expect(page.locator('.wg-head:visible')).toContainText('السبت');
      await expect(page.locator('.wg-col:visible')).toContainText('العربية للمبتدئين');
    } else {
      await expect(page.locator(`.wg-col[data-weekday="${SATURDAY}"]`)).toContainText('العربية للمبتدئين');
      await expect(page.locator(`.wg-col[data-weekday="${SATURDAY}"]`)).toBeVisible();
    }
    await noSidewaysScroll(page, `${width}px`);
  }
});
