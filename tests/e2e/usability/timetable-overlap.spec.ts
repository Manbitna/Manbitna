// Overlapping lessons stay readable and selectable at every width (015 FR-005, T008; 013 FR-006, FR-007).
//
// The Sidr fixture teaches two groups at the same time, 08:00-09:00 from Sunday to Thursday (the first group A
// with Amina in room 1 and the second group B with Hala in room 2), so the office's published timetable has two
// simultaneous lessons on five days. The table measures its own container, which is what is left beside the
// tablet rail, not the screen: one day at a time with the seven-day switcher when it is too narrow for seven
// readable days, the whole week with a count to open and choose from when lanes would be clipped. A page that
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

/** The text of a block lies inside the block: nothing is cut off by its edges (no clipped letters). */
async function textInside(block: Locator) {
  return block.evaluate((el) => {
    const box = el.getBoundingClientRect();
    const clipped: string[] = [];
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      if (!n.textContent?.trim()) continue;
      const range = document.createRange();
      range.selectNodeContents(n);
      for (const r of range.getClientRects()) {
        if (r.width === 0) continue;
        if (r.left < box.left - 1 || r.right > box.right + 1 || r.top < box.top - 1 || r.bottom > box.bottom + 1) {
          clipped.push(`${n.textContent!.trim()} (${Math.round(r.left)}..${Math.round(r.right)} of ${Math.round(box.left)}..${Math.round(box.right)}, ${Math.round(r.bottom)} of ${Math.round(box.bottom)})`);
        }
      }
    }
    return clipped;
  });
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

/** Both lessons of Sunday 08:00, however the table shows them: side by side, or from the count's disclosure. */
async function bothLessons(page: Page) {
  const column = page.locator('.wg-col[data-weekday="7"]');
  const lanes = column.locator('.wg-slot[data-testid=session-row]:visible');
  const count = column.locator('.wg-overflow[data-alt]:visible');
  if (await count.count()) {
    // The count says how many there are ("حصتان", Arabic for two) and opens to choose between them.
    await expect(count.locator('summary')).toContainText('حصتان');
    await count.locator('summary').click();
    await expect(count.locator('.wg-slot:visible')).toHaveCount(2);
    return { mode: 'count' as const, blocks: count.locator('.wg-slot:visible') };
  }
  await expect(lanes.filter({ hasText: '08:00' })).toHaveCount(2);
  return { mode: 'lanes' as const, blocks: lanes.filter({ hasText: '08:00' }) };
}

for (const text of ['100%', '200%']) {
  test(`two simultaneous lessons can be read and selected at ${WIDTHS.join(', ')} px with ${text} text`, async ({ browser, baseURL, page }, info) => {
    test.skip(info.project.name !== 'desktop', 'this spec sets its own viewport sizes');
    await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
    const seen: string[] = [];
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 900 });
      await openTable(page);
      if (text === '200%') await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
      const where = `${width}px, ${text}`;
      await noSidewaysScroll(page, `${where}: no sideways scroll`, text);

      const { mode, blocks } = await bothLessons(page);
      seen.push(`${width}:${mode}`);
      expect(await blocks.count(), `${where}: both lessons`).toBe(2);
      await expect(blocks.filter({ hasText: FIRST }), where).toHaveCount(1);
      await expect(blocks.filter({ hasText: SECOND }), where).toHaveCount(1);
      for (const block of await blocks.all()) {
        // Group, time and room are all there, whole, and the block is on top where it can be reached.
        await expect(block, where).toContainText(/08:00/);
        await expect(block, where).toContainText(/09:00/);
        await expect(block, where).toContainText(/قاعة|الغرفة|\d/);
        expect(await textInside(block), `${where}: no clipped text in ${(await block.innerText()).replace(/\s+/g, ' ')}`).toEqual([]);
        expect(await reachable(block), `${where}: reachable`).toBe(true);
        const box = (await block.boundingBox())!;
        expect(box.height, `${where}: at least a 44 px target`).toBeGreaterThanOrEqual(43.5);
        expect(box.width, `${where}: at least a 44 px target`).toBeGreaterThanOrEqual(43.5);
      }
      // Side by side lanes do not sit on top of each other.
      if (mode === 'lanes') {
        const [a, b] = await Promise.all([blocks.nth(0).boundingBox(), blocks.nth(1).boundingBox()]);
        expect(a!.x + a!.width <= b!.x + 1 || b!.x + b!.width <= a!.x + 1, `${where}: lanes do not overlap`).toBe(true);
      }
      // Either lesson opens: its own page (the slot's details) follows the tap.
      await blocks.filter({ hasText: SECOND }).click();
      await expect(page.locator('#slot-sheet'), where).toBeVisible();
      await expect(page.locator('#slot-sheet'), where).toContainText(SECOND);
      await noSidewaysScroll(page, `${where}: no sideways scroll with the details open`, text);
    }
    // The whole week needs room: at 100% text only 1280 px has it, and then a cluster is a count to open.
    if (text === '100%') expect(seen).toEqual(['390:lanes', '600:lanes', '768:lanes', '1024:lanes', '1280:count']);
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
