import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { needsDatabase } from '../auth/support';

needsDatabase(test.skip);
const shots = process.env.MANBITNA_013_SHOTS;

for (const persona of ['teacher', 'guardian', 'director', 'student', 'adult_learner']) {
  test(`013 ${persona}: weekend visible and screenshot evidence`, async ({ page }, info) => {
    const phone = info.project.name === 'demo-phone';
    await page.setViewportSize(phone ? { width: 390, height: 844 } : { width: 1440, height: 900 });
    const errors: string[] = [];
    page.on('pageerror', e => errors.push(e.message));
    await page.goto('/');
    await page.getByTestId(`persona-${persona}`).click();
    await page.waitForURL(/\/s\/demo-[0-9a-f]{8}\/[a-z_]+\/$/);
    const home = new URL(page.url()).pathname;
    const root = home.slice(0, -1);
    if (persona === 'guardian') {
      const child = await page.locator('a[href*="/child/"]').first().getAttribute('href');
      expect(child).toBeTruthy();
      await page.goto(`${child}/schedule?day=6`);
    } else if (persona === 'director') {
      await page.goto(`${root}/office/timetables/versions?day=6`);
      await expect(page.locator('[data-testid=tt-row][data-state=current]')).toHaveCount(1);
      if (shots) await page.screenshot({ path: `${shots}/A-index-${phone ? 'phone' : 'desktop'}.png`, scale: 'css' });
      await page.locator('[data-testid=tt-row][data-state=current] a.dv-id').click();
      if (phone) await page.locator('.wg-day-picker a[data-weekday="6"]').click();
    } else {
      await page.goto(`${root}/schedule?day=6`);
    }
    await expect(page.locator('.wg-head')).toHaveCount(7);
    if (persona !== 'student') {
      await expect(page.locator('.wg-col[data-weekday="6"]')).toContainText('العربية للمبتدئين');
    }
    if (phone) {
      await expect(page.locator('.wg-head:visible')).toHaveCount(1);
      await expect(page.locator('.wg-day-picker a[data-weekday="6"]')).toContainText('السبت');
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth)).toBe(false);
    if (shots && ['teacher', 'guardian', 'director'].includes(persona)) await page.screenshot({ path: `${shots}/A-${persona}-${phone ? 'phone' : 'desktop'}.png`, scale: 'css' });
    if (persona === 'director') {
      // 027 FR-007: a published slot opens this week's session, not the details pop-up.
      // The click lands on the middle of the block, not on its time: the whole block opens it.
      await page.locator('.wg-slot[data-testid=session-row]:visible').first().click();
      await page.waitForURL(/\/sessions\/[0-9a-f-]+\/register\?ret=/);
      await page.goBack();
    }
    const results = await new AxeBuilder({ page }).include('table.wg').analyze();
    expect(results.violations).toEqual([]);
    await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; });
    expect((await new AxeBuilder({ page }).include('table.wg').analyze()).violations).toEqual([]);
    expect(errors).toEqual([]);
  });
}
