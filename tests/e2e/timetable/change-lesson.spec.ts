// Changing a lesson from the office's week (feature 066 US1, T019; FR-008, FR-009, FR-045): drag, length, Escape,
// keyboard, press then new time, typed time, no JavaScript, right to left and a narrow page. One change is confirmed
// and undone, so the seeded week is left as it was. Fictional data only.
import { test, expect, type Page } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';
import { nextWeekday } from './support';

needsDatabase(test.skip);
test.setTimeout(120_000);
test.use({ actionTimeout: 15_000, navigationTimeout: 20_000 });

const WEEK = '/s/sidr/director/office/timetables';
const mins = (t: string) => +t.slice(0, 2) * 60 + +t.slice(3);

type Target = { id: string; href: string; date: string; start: number; end: number; place: string; to: number };

/** A lesson of the week and a free time for it, on its own day, inside the hours the week shows. */
async function target(page: Page): Promise<Target> {
  await page.goto(`${WEEK}?week=${nextWeekday(7, 14)}`);
  const lessons = await page.locator('.wg-col a.wg-lesson[data-move]').evaluateAll((all) =>
    all.map((a) => ({
      id: a.getAttribute('data-lesson')!,
      href: a.getAttribute('href')!,
      date: a.closest('.wg-col')!.getAttribute('data-date')!,
      start: a.getAttribute('data-start')!,
      end: a.getAttribute('data-end')!,
    })),
  );
  const bottom = Math.max(...lessons.map((l) => mins(l.end)));
  const top = Number(await page.getByTestId('week-axis').getAttribute('data-from-minute'));
  for (const l of lessons) {
    await page.goto(`${l.href}&view=time`);
    const places = await page.locator('button[name=place]').evaluateAll((all) => all.map((b) => (b as HTMLButtonElement).value));
    const place = places.find((p) => {
      const [date, start, end] = p.split('|');
      return date === l.date && start !== l.start && mins(start) >= top && mins(end) <= bottom && mins(start) % 15 === 0;
    });
    if (place) return { ...l, start: mins(l.start), end: mins(l.end), place, to: mins(place.split('|')[1]) };
  }
  throw new Error('no lesson of the seeded week has a free time on its day');
}

const lessonOf = (page: Page, t: Target) => page.locator(`.wg-col a.wg-lesson[data-lesson="${t.id}"]`);

/** Holds the lesson by its middle and moves it by so many minutes. */
async function drag(page: Page, t: Target, minutes: number, grip = false) {
  const lesson = lessonOf(page, t);
  await lesson.scrollIntoViewIfNeeded();
  const handle = grip ? lesson.locator('.wg-grip') : lesson;
  const box = (await handle.boundingBox())!;
  const perMinute = (await lesson.boundingBox())!.height / (t.end - t.start);
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  // The lesson's blocks are asked for when it is pressed.
  await Promise.all([page.waitForResponse((r) => r.url().includes('/blocks')), page.mouse.down()]);
  await page.mouse.move(x, y + minutes * perMinute, { steps: 8 });
}

test.describe('066 US1: changing a lesson from the week', () => {
  test.beforeEach(async ({ page, browser, baseURL }) => {
    await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  });
  // One test moves a lesson of the shared week, so the others wait for it to be put back.
  test.describe.configure({ mode: 'serial' });

  test('drag, length, Escape and the keyboard', async ({ page }, info) => {
    test.skip(info.project.name !== 'desktop', 'a phone only scrolls the week');
    const t = await target(page);
    const week = `${WEEK}?week=${nextWeekday(7, 14)}`;
    await page.goto(week);
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');

    // Escape puts the lesson back and nothing opens.
    await drag(page, t, t.to - t.start);
    await expect(page.locator('.wg-tip')).toBeVisible();
    await page.keyboard.press('Escape');
    await page.mouse.up();
    await expect(page.locator('.wg-tip')).toHaveCount(0);
    await expect(page.getByTestId('lesson-window')).toHaveCount(0);

    // The bottom edge changes the length: the confirmation, or why not.
    await drag(page, t, 15, true);
    await expect(page.locator('.wg-tip')).toContainText('–');
    await page.keyboard.press('Escape');
    await page.mouse.up();

    // A drop on a free time asks before anything changes.
    await drag(page, t, t.to - t.start);
    await page.mouse.up();
    await expect(page.getByTestId('change-confirm')).toBeVisible();
    await expect(page.getByTestId('change-confirm').locator('input[name=scope][value=once]')).toBeChecked();

    // The keyboard: arrows move by a quarter hour, Enter asks, Escape puts back.
    await page.goto(week);
    const lesson = lessonOf(page, t);
    await lesson.focus();
    await page.keyboard.press(t.to > t.start ? 'ArrowDown' : 'ArrowUp');
    await expect(page.locator('#wg-live')).not.toBeEmpty();
    await page.keyboard.press('Escape');
    await expect(page.locator('.wg-tip')).toHaveCount(0);
    for (let at = t.start; at !== t.to; at += t.to > t.start ? 15 : -15) await page.keyboard.press(t.to > t.start ? 'ArrowDown' : 'ArrowUp');
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('change-confirm')).toBeVisible();
  });

  test('press a new time, type one, confirm and undo', async ({ page, baseURL }, info) => {
    test.skip(info.project.name !== 'desktop', 'one project changes the shared week');
    await withLock(portOf(baseURL), 'timetable', async () => {
      const t = await target(page);
      await page.goto(t.href);
      await page.getByTestId('choose-time').click();
      await expect(page.getByTestId('move-bar')).toBeVisible();
      await page.getByTestId('move-type').click();
      const typed = page.getByTestId('typed-time');
      const [date, start, end] = t.place.split('|');
      await typed.locator('[name=date]').selectOption(date);
      await typed.locator('[name=start]').fill(start);
      await typed.locator('[name=end]').fill(end);
      await typed.locator('button[type=submit]').click();
      await expect(page.getByTestId('change-confirm')).toBeVisible();

      await page.goto(`${t.href}&view=time`);
      await page.locator(`button[name=place][value="${t.place}"]`).click();
      await page.getByTestId('btn-confirm-change').click();
      const done = page.getByTestId('change-done');
      await expect(done).toBeVisible();
      await expect(lessonOf(page, t)).toHaveAttribute('data-start', start);
      await done.locator('button').click();
      // The address drops `notice=` once the page has loaded, so the message is what says it was undone.
      await expect(page.locator(".banner").first()).toContainText("تم التراجع");
      await expect(lessonOf(page, t)).toHaveAttribute('data-start', new RegExp(`^${String((t.start / 60) | 0).padStart(2, '0')}:`));
    });
  });

  test('without JavaScript, and on a narrow page', async ({ browser, baseURL, page }) => {
    const t = await target(page);
    const context = await browser.newContext({ baseURL, javaScriptEnabled: false, viewport: { width: 375, height: 800 } });
    await context.addCookies(await page.context().cookies());
    const plain = await context.newPage();
    await plain.goto(t.href);
    await expect(plain.getByTestId('lesson-window')).toBeVisible();
    // A bottom sheet: it reaches the bottom of the page and is as wide.
    const box = (await plain.getByTestId('lesson-window').boundingBox())!;
    expect(Math.round(box.y + box.height)).toBe(800);
    expect(box.width).toBeGreaterThan(360);
    await plain.getByTestId('choose-time').click();
    await plain.locator(`button[name=place][value="${t.place}"]`).click();
    await expect(plain.getByTestId('change-confirm')).toBeVisible();
    expect(await plain.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(375);
    await context.close();
  });
});
