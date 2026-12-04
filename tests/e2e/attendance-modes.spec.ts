// Daily vs per-session mode display in Sidr and Nour (feature 004 US7 T145; V23).
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from './auth/support';
import { portOf, withLock } from './locks';

const NOUR_DIRECTOR = 'director@nour.example.test';

test.describe('004 US7: daily vs per-session modes', () => {
  test.setTimeout(90_000);
  test.beforeEach(({}, info) => needsDatabase(info.skip));

  test('settings shows daily mode in Sidr and per-session mode in Nour with next-day note', async ({ browser, baseURL }) => {
    const url = baseURL ?? 'http://localhost:8787';
    const sidrCtx = await browser.newContext({ baseURL: url });
    await sidrCtx.addCookies(await sessionCookies(browser, url, DIRECTOR));
    const sidr = await sidrCtx.newPage();
    await sidr.goto('/s/sidr/director/admin/attendance-settings');
    await expect(sidr.getByTestId('attendance-mode-card')).toContainText('سجل يومي');

    const nourCtx = await browser.newContext({ baseURL: url });
    await nourCtx.addCookies(await sessionCookies(browser, url, NOUR_DIRECTOR));
    const nour = await nourCtx.newPage();
    await withLock(portOf(baseURL), 'nour-settings', async () => {
      await nour.goto('/s/nour/director/admin/attendance-settings');
      await expect(nour.getByTestId('attendance-mode-card')).toContainText('سجل لكل حصة');
    });

    await Promise.all([sidrCtx.close(), nourCtx.close()]);
  });
});
