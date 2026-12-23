import { test } from '@playwright/test';
import { sessionCookies, DIRECTOR } from './auth/support';
test('shots', async ({ page, browser, baseURL }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  await page.setViewportSize({ width: 390, height: 600 });
  for (const p of ['registers/outstanding']) {
    await page.goto('/s/sidr/director/' + p);
    await page.waitForTimeout(1000);
    console.log('STATE', await page.evaluate(() => { const n = document.querySelector('nav.tabs')!; const r = n.getBoundingClientRect(); return JSON.stringify([r.x, r.y, r.width, r.height, n.scrollWidth, n.clientWidth, document.querySelectorAll('.tab-more .tab').length, document.title]); }));
    await page.screenshot({ path: '/private/tmp/claude-502/s/212662473960/scratchpad/tabs-390.png' });
    if (await page.locator('.tab-more').isVisible()) { await page.locator('.tab-more summary').click(); await page.screenshot({ path: '/private/tmp/claude-502/s/212662473960/scratchpad/tabs-390-open.png' }); }
  }
});
