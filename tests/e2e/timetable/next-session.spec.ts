// The teacher's home shows the next session within five seconds on a slow phone (feature 003 US6 T108; quickstart V19;
// SC-005). The `slow-4g` project of playwright.config.ts emulates a low-end Android on a slow 4G link: a Pixel 7 viewport,
// 150 ms latency, about 1.6 Mbit/s down and 750 kbit/s up, and a CPU four times slower (Chrome DevTools protocol).
//
// Runs against the devserver with a fresh seeded database, which holds Sidr's published timetable (tools/seed T090); Amina
// is a teacher there with sessions every day from Sunday to Thursday. Fixture people never sign in on their own:
// cookies come from sessionCookies (auth/support.ts). Reads only: nothing is changed. No `toHaveScreenshot` (009 R8).
import { test, expect } from '@playwright/test';
import { AMINA, needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

test('V19 SC-005 the teacher home shows the next session (group, time, room) within five seconds on slow 4G', async ({ browser, baseURL }, info) => {
  test.skip(info.project.name !== 'slow-4g', 'the throttled project only');
  const context = await browser.newContext({ ...info.project.use, baseURL, storageState: undefined });
  await context.addCookies(await sessionCookies(browser, baseURL!, AMINA));
  const page = await context.newPage();
  const cdp = await context.newCDPSession(page);
  await cdp.send('Network.enable');
  await cdp.send('Network.emulateNetworkConditions', { offline: false, latency: 150, downloadThroughput: (1.6 * 1024 * 1024) / 8, uploadThroughput: (750 * 1024) / 8 });
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 });

  const started = Date.now();
  await page.goto('/s/sidr/teacher/', { waitUntil: 'commit' });
  const next = page.getByTestId('next-session');
  await expect(next).toBeVisible({ timeout: 5_000 });
  const shown = Date.now() - started;
  expect(shown, `the next session is on screen after ${shown} ms`).toBeLessThan(5_000);
  // Group, time and room are all there.
  await expect(next.getByTestId('session-row')).toHaveCount(1);
  await expect(next).toContainText(/الأولى أ|الثالثة أ/);
  await expect(next.locator('.tt-time')).toHaveText(/\u2066\d+:\d\d\u200e–\u200e\d+:\d\d\u2069/);
  await expect(next.getByTestId('session-room')).toContainText('غرفة');
  await expect(page.locator('[data-section=next_session]')).toContainText('الحصة التالية');
  await context.close();
});
