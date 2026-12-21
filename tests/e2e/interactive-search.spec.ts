// Feature 025 FR-002–FR-004: exercise the real picker attributes and htmx without a database.
import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';
import { DIRECTOR, needsDatabase, sessionCookies } from './auth/support';

test('a later search cancels a slow earlier request and preserves the action form', async ({ page }) => {
  await page.route('https://search-fixture.example.test/**', async (route) => {
    const url = new URL(route.request().url());
    if (url.pathname === '/') {
      await route.fulfill({ contentType: 'text/html', body: '<html><body></body></html>' });
      return;
    }
    const query = url.searchParams.get('pq') ?? '';
    if (query === 'قديم') await new Promise((resolve) => setTimeout(resolve, 150));
    // The browser may have aborted the request after a newer keystroke.
    await route.fulfill({ contentType: 'text/html', body: `<div id="group-student-choices">${query}</div>` }).catch(() => {});
  });
  await page.goto('https://search-fixture.example.test/');
  await page.addScriptTag({ content: readFileSync('static/js/htmx.min.js', 'utf8') });
  await page.addScriptTag({ content: readFileSync('static/js/forms.js', 'utf8') });
  const template = readFileSync('crates/app/templates/office/group.html', 'utf8');
  const start = template.indexOf('<div class="filter-bar" hx-get=');
  expect(start).toBeGreaterThanOrEqual(0);
  const opening = template.slice(start, template.indexOf('>', start) + 1).replace('{{ picker_action }}', '/picker');
  await page.evaluate(({ opening }) => {
    document.body.innerHTML = `<form>${opening}<input id="pq" name="pq"></div><input id="keep" value="kept"><div id="group-student-choices"></div></form>`;
    (window as any).htmx.process(document.body);
  }, { opening });
  await Promise.all([
    page.waitForRequest((request) => new URL(request.url()).searchParams.get('pq') === 'قديم'),
    page.fill('#pq', 'قديم'),
  ]);
  await page.fill('#pq', 'جديد');
  await page.waitForTimeout(220);
  await expect(page.locator('#group-student-choices')).not.toContainText('قديم');
  await expect(page.locator('#group-student-choices')).toHaveText('جديد');
  await expect(page.locator('#keep')).toHaveValue('kept');
});

test('the rail and search page update without submitting', async ({ browser, baseURL }, info) => {
  needsDatabase(test.skip);
  test.skip(info.project.name !== 'desktop', 'the rail is visible on the desktop');
  const context = await browser.newContext({ baseURL: baseURL! });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();
  await page.goto('/s/sidr/director/');
  await expect(page.locator('#rail-search-results')).toBeHidden();
  await page.locator('.rail-search input').fill('أمين');
  await expect(page.locator('#rail-search-results')).toBeVisible();
  await expect(page.locator('#rail-search-results')).toContainText('أمين');
  const searchHref = await page.locator('.rail-search').getAttribute('action');
  expect(searchHref).toBeTruthy();
  await page.goto(searchHref!);
  await page.locator('main input[name="q"]').fill('أمين');
  await expect(page.locator('main #search-results')).toContainText('أمين');
  await page.locator('main input[name="q"]').fill('لايوجدمطابق');
  await expect(page.locator('main #search-results')).not.toContainText('أمين');
  await context.close();
});

test('adding staff searches people without resetting the form', async ({ browser, baseURL }) => {
  needsDatabase(test.skip);
  const context = await browser.newContext({ baseURL: baseURL! });
  await context.addCookies(await sessionCookies(browser, baseURL!, DIRECTOR));
  const page = await context.newPage();
  await page.goto('/s/sidr/director/office/staff/new');
  // 003 FR-022: the name field itself surfaces school-local matches; the lookup is only the no-script fallback.
  await page.locator('#title').fill('عنوان محفوظ');
  await page.locator('#name_ar').fill('أمين');
  await expect(page.locator('#staff-person-choices [data-person-id]').first()).toContainText('أمين');
  await expect(page.locator('#title')).toHaveValue('عنوان محفوظ');
  await page.locator('#name_ar').fill('لايوجدمطابق');
  await expect(page.locator('#staff-person-choices [data-person-id]')).toHaveCount(0);
  await expect(page.locator('#name_ar')).toHaveValue('لايوجدمطابق');
  await expect(page.locator('#title')).toHaveValue('عنوان محفوظ');
  await context.close();
});
