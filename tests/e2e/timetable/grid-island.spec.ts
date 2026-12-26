// The timetable grid island (feature 003 US4 T072; research R10): drag and resize snap to 5 minutes, Arrow and
// Shift+Arrow with the aria-live announcement, a clash shows a toast and the slot returns, the island loads only on
// the editor page, `timetable-grid.js` is at most 4 KB compressed and the editor page's JavaScript (htmx included)
// at most 30 KB compressed.
//
// Desktop only: the island is for wide screens, the phone uses the day list (editor.spec.ts). It builds a special
// timetable of its own under the `timetable` lock and discards it at the end, so nothing seeded changes. No
// `toHaveScreenshot` (009 research R8): behaviour is asserted by attributes and text. Fictional data only.
import { gzipSync } from 'node:zlib';
import { test, expect, type Locator, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';
import { AMINA, FIRST_A, ROOM_1, ROOM_2, SUNDAY, THIRD_A, addSlot, createSpecial, discard } from './support';

needsDatabase(test.skip);
// The suites take turns on the shared database (locks.ts): a test may wait for the others' locks.
test.setTimeout(120_000);
// A step that cannot be done fails soon with its own message, so a failure never waits for the lock's timeout.
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

/** Runs a gesture and waits for the server's answer to the post it sends. */
async function gesture(page: Page, body: () => Promise<void>) {
  await Promise.all([page.waitForResponse((r) => r.url().includes('/timetable-slots/') && r.request().method() === 'POST'), body()]);
}

const gz = (buffer: Buffer) => gzipSync(buffer, { level: 6 }).length;

function slot(page: Page, group: string): Locator {
  return page.locator('.wg-slot', { hasText: group });
}

test('the island drags, resizes and moves slots by keyboard, shows a clash as a toast, and stays within its budget', async ({ browser, baseURL, page }, info) => {
  test.skip(info.project.name !== 'desktop', 'the island is for wide screens');
  const port = portOf(baseURL);
  const stamp = Date.now().toString(36);
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));

  await withLock(port, 'timetable', async () => {
    let editor = '';
    try {
      editor = await createSpecial(page, `شبكة ${stamp}`, 8, 20);
      await addSlot(page, editor, { group: FIRST_A, day: SUNDAY, start: '08:00', end: '09:00', teacher: AMINA, room: ROOM_1 });
      await addSlot(page, editor, { group: THIRD_A, day: SUNDAY, start: '12:00', end: '13:00', teacher: AMINA, room: ROOM_2 });

      // The island loads on the editor page only, and the grid replaces the list on a wide screen.
      await page.goto(editor);
      await expect(page.locator('script[src$="timetable-grid.js"]')).toHaveCount(1);
      await expect(page.locator('.wg-wrap')).toHaveAttribute('data-ready', '');
      await expect(page.locator('.wg-head')).toHaveCount(7);
      await expect(page.locator('.tt-days')).toHaveCount(0);
      const wide = page.viewportSize()!;
      await page.setViewportSize({ width: 768, height: wide.height });
      await expect(page.locator('.wg-col:visible')).toHaveCount(1);
      await expect(page.locator('.wg-wrap')).not.toHaveAttribute('data-ready', '');
      await page.setViewportSize(wide);
      await expect(page.locator('.wg-wrap')).toHaveAttribute('data-ready', '');
      await page.goto('/s/sidr/director/office/timetables/versions');
      await expect(page.locator('script[src$="timetable-grid.js"]')).toHaveCount(0);

      // Budgets: the island at most 4 KB compressed, the editor page's JavaScript at most 30 KB.
      await page.goto(editor);
      const srcs = await page.locator('script[src]').evaluateAll((nodes) => nodes.map((n) => (n as HTMLScriptElement).getAttribute('src')!));
      let total = 0;
      for (const src of srcs) {
        const body = await (await page.request.get(src)).body();
        total += gz(body);
        if (src.endsWith('timetable-grid.js')) expect(gz(body), 'the island, compressed').toBeLessThanOrEqual(4096);
      }
      expect(total, `the editor page's JavaScript, compressed (${srcs.join(', ')})`).toBeLessThanOrEqual(30 * 1024);

      const first = slot(page, 'الأولى أ');
      await expect(first).toHaveAttribute('data-start', '08:00');

      // Keyboard: ArrowDown moves by 5 minutes and announces it; Shift+ArrowDown resizes the end.
      await first.focus();
      await page.keyboard.press('ArrowDown');
      await expect(page.locator('.wg-live')).toContainText('نُقلت الحصة إلى');
      await expect(page.locator('.wg-live')).toContainText('08:05');
      await expect(slot(page, 'الأولى أ')).toHaveAttribute('data-start', '08:05');
      await expect(slot(page, 'الأولى أ')).toHaveAttribute('data-end', '09:05');
      await slot(page, 'الأولى أ').focus();
      // The keys are sent to the server together, after a short pause: wait for that one post.
      const saved = page.waitForResponse((r) => r.url().includes('/timetable-slots/') && r.request().method() === 'POST');
      await page.keyboard.press('Shift+ArrowDown');
      await expect(page.locator('.wg-live')).toContainText('تغيّرت مدة الحصة إلى');
      await expect(slot(page, 'الأولى أ')).toHaveAttribute('data-end', '09:10');
      // The server saved both (the revision moved on); a reload shows the same times.
      await saved;
      await page.reload();
      await expect(slot(page, 'الأولى أ')).toHaveAttribute('data-start', '08:05');
      await expect(slot(page, 'الأولى أ')).toHaveAttribute('data-end', '09:10');

      // Drag: one 5-minute row is 0.25rem; 12 rows move the slot by an hour, snapped to the step.
      const row = await page.locator('.wg-col').first().evaluate((el, hours) => el.getBoundingClientRect().height / (hours * 12), Number(await page.locator('.wg').getAttribute('data-hours')));
      const box = (await slot(page, 'الأولى أ').boundingBox())!;
      const x = box.x + box.width / 2;
      await gesture(page, async () => {
        await page.mouse.move(x, box.y + 10);
        await page.mouse.down();
        await page.mouse.move(x, box.y + 10 + row * 12 + row * 0.4, { steps: 6 });
        await page.mouse.up();
      });
      await expect(slot(page, 'الأولى أ')).toHaveAttribute('data-start', '09:05', { timeout: 10_000 });
      await expect(slot(page, 'الأولى أ')).toHaveAttribute('data-end', '10:10');
      for (const attr of ['data-start', 'data-end']) {
        const minutes = Number((await slot(page, 'الأولى أ').getAttribute(attr))!.slice(3));
        expect(minutes % 5, `${attr} snaps to 5 minutes`).toBe(0);
      }

      // Resize: the bottom edge, three rows down, adds 15 minutes.
      const moved = (await slot(page, 'الأولى أ').boundingBox())!;
      await gesture(page, async () => {
        await page.mouse.move(moved.x + moved.width / 2, moved.y + moved.height - 2);
        await page.mouse.down();
        await page.mouse.move(moved.x + moved.width / 2, moved.y + moved.height - 2 + row * 3, { steps: 4 });
        await page.mouse.up();
      });
      await expect(slot(page, 'الأولى أ')).toHaveAttribute('data-end', '10:25', { timeout: 10_000 });

      // A clash: «الثالثة أ» at 12:00 (Amina, room 2) dragged onto «الأولى أ» (Amina) is refused; the slot returns
      // to its place and the server's message is a toast.
      const third = (await slot(page, 'الثالثة أ').boundingBox())!;
      const other = (await slot(page, 'الأولى أ').boundingBox())!;
      await gesture(page, async () => {
        await page.mouse.move(third.x + third.width / 2, third.y + 10);
        await page.mouse.down();
        await page.mouse.move(third.x + third.width / 2, other.y + 12, { steps: 8 });
        await page.mouse.up();
      });
      await expect(page.locator('#mb-toasts .toast')).toContainText('أمينة', { timeout: 10_000 });
      await expect(slot(page, 'الثالثة أ')).toHaveAttribute('data-start', '12:00');
    } finally {
      if (editor) await discard(page, editor).catch(() => undefined);
    }
  });
  void info;
});
