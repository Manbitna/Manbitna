// The one data view (046 FR-010, FR-011, FR-029), on Students, the reference list: what each part of a
// row does, the keyboard, a browser without JavaScript, three widths with axe, and WebKit for the
// link stretched over a table row. It only reads the fixtures.
import AxeBuilder from '@axe-core/playwright';
import { test, expect, webkit, type Cookie, type Page } from '@playwright/test';
import { needsDatabase, sessionCookies, DIRECTOR } from './auth/support';

needsDatabase(test.skip);

const LIST = '/s/sidr/director/students';
const RECORD = /\/students\/[0-9a-f-]{36}$/;

let director: Cookie[] = [];

test.beforeAll(async ({ browser, baseURL }) => {
  director = await sessionCookies(browser, baseURL!, DIRECTOR);
});

const rows = (page: Page) => page.locator('#dv-students [data-testid="row"]');

async function open(page: Page, path = LIST) {
  await page.context().addCookies(director);
  await page.goto(path);
  await expect(rows(page).first()).toBeVisible();
}

test.describe('desktop', () => {
  test.skip(({ isMobile }) => isMobile, 'the mouse areas of the wide layout');

  test('every heading fits its column and every row keeps its height (009 FR-040)', async ({ page }) => {
    await page.context().addCookies(director);
    for (const path of ['office/extra-sessions', 'office/groups', 'office/timetables/versions', 'office/today', 'students', 'admin/audit']) {
      await page.goto(`/s/sidr/director/${path}`);
      // A heading that does not fit its cell would run over the next one, or be cut.
      const cut = await page.locator('.dv thead th').evaluateAll((all) => all.filter((th) => th.clientWidth > 0 && th.scrollWidth > th.clientWidth + 1).map((th) => th.textContent!.trim()));
      expect(cut, path).toEqual([]);
      const heights = await page.locator('.dv tbody tr.dv-r').evaluateAll((all) => [...new Set(all.map((r) => Math.round(r.getBoundingClientRect().height)))]);
      expect(heights.length, `${path}: ${heights}`).toBeLessThanOrEqual(1);
    }
  });

  test('a portrait that fails to load leaves the initial', async ({ page }) => {
    await page.context().addCookies(director);
    await page.goto(LIST);
    // The same element the pages draw, with an address that answers 404.
    await page.evaluate(() => {
      document.body.insertAdjacentHTML('beforeend', '<span class="avatar profile-avatar" id="probe">س<img src="/missing-photo" alt=""></span>');
    });
    await expect(page.locator('#probe img')).toHaveCount(0);
    await expect(page.locator('#probe')).toHaveText('س');
  });

  test('each part of a row does one thing', async ({ page }) => {
    // The content security policy refuses inline styles, so a `style` attribute would be silently lost.
    const refused: string[] = [];
    page.on('console', (m) => m.type() === 'error' && refused.push(m.text()));
    await open(page);
    expect(refused).toEqual([]);
    const row = rows(page).first();
    // The select column ticks and does not navigate; the selection bar takes the bar's place.
    await row.locator('td.dv-ckc').click({ position: { x: 6, y: 6 } });
    await expect(row.locator('input[name="id"]')).toBeChecked();
    await expect(page.locator('.dv-bulk')).toBeVisible();
    await expect(page.locator('.dv-bulk b')).toContainText('1');
    await expect(page).toHaveURL(new RegExp(`${LIST}$`));
    await page.locator('[data-unselect]').click();
    await expect(page.locator('.dv-bulk')).toBeHidden();

    // ⋯ opens its menu, and Escape closes it.
    await row.locator('.dv-more').click();
    await expect(row.locator('.dv-menu')).toBeVisible();
    const left = async (part: string) => (await row.locator(part).boundingBox())!.x;
    await expect.poll(async () => Math.abs((await left('.dv-menu')) - (await left('.dv-more'))), 'the menu opens beside its button').toBeLessThan(2);
    await page.keyboard.press('Escape');
    await expect(row.locator('.dv-menu')).toBeHidden();

    // A linked cell opens its own record.
    const guardian = row.locator('a.dv-cell[href*="/guardians/"]');
    if (await guardian.count()) {
      await guardian.first().click();
      await expect(page).toHaveURL(/\/guardians\//);
      await page.goBack();
    }

    // The rest of the row opens the student.
    const box = (await rows(page).first().boundingBox())!;
    await page.mouse.click(box.x + box.width / 2, box.y + 4);
    await expect(page).toHaveURL(RECORD);
  });

  test('the keyboard reaches the row, its checkbox and its menu', async ({ page }) => {
    await open(page);
    const row = rows(page).first();
    await row.locator('input[name="id"]').focus();
    await page.keyboard.press('Space');
    await expect(row.locator('input[name="id"]')).toBeChecked();
    await row.locator('.dv-more').focus();
    await page.keyboard.press('Enter');
    await expect(row.locator('.dv-menu')).toBeVisible();
    await page.keyboard.press('Escape');
    await row.locator('a.dv-id').focus();
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(RECORD);
  });

  test('«عرض المزيد» adds the next rows and keeps the selection', async ({ page }) => {
    await open(page);
    await rows(page).first().locator('input[name="id"]').check();
    const before = await rows(page).count();
    await page.locator('[data-next]').evaluate((a: HTMLElement) => a.click());
    await expect.poll(() => rows(page).count()).toBeGreaterThan(before);
    await expect(rows(page).first().locator('input[name="id"]')).toBeChecked();
  });

  test('the link stretched over a row works in WebKit too', async ({ baseURL }) => {
    // The project's launch options carry a flag only Chromium knows.
    const browser = await webkit.launch({ args: [] });
    const context = await browser.newContext({ baseURL, viewport: { width: 1280, height: 900 }, locale: 'ar-DZ' });
    await context.addCookies(director.map((c) => ({ ...c, secure: false, name: c.name })));
    const page = await context.newPage();
    await page.goto(LIST);
    if (!(await rows(page).count())) {
      await browser.close();
      test.skip(true, 'WebKit does not send the Secure session cookie over plain http');
    }
    // Every row's link covers its own row and no other.
    for (const index of [0, 3]) {
      const row = rows(page).nth(index);
      const box = (await row.boundingBox())!;
      const href = await row.locator('a.dv-id').getAttribute('href');
      const hit = await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.closest('a')?.getAttribute('href'), [box.x + box.width / 2, box.y + 4]);
      expect(hit).toBe(href);
    }
    await browser.close();
  });
});

test('without JavaScript: views, search, filters, more rows, ⋯ and printing a selection', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  await context.addCookies(director);
  const page = await context.newPage();
  await page.goto(LIST);
  await page.locator('.dv-view[href*="view=applicant"]').click();
  await expect(page).toHaveURL(/view=applicant/);
  await page.locator('.dv-view').first().click();

  const filters = page.locator('.dv-fbtn');
  if (await filters.isVisible()) await filters.click();
  await page.locator('select[name="guardian"]').selectOption('unverified');
  await page.locator('.dv-apply').click();
  await expect(page).toHaveURL(/guardian=unverified/);

  await page.goto(LIST);
  const first = await rows(page).first().locator('a.dv-id').textContent();
  await page.locator('[data-next]').click();
  await expect(page).toHaveURL(/cursor=/);
  await expect(rows(page).first().locator('a.dv-id')).not.toHaveText(first!);

  await page.goto(LIST);
  await rows(page).first().locator('.dv-more').click();
  await expect(rows(page).first().locator('.dv-menu')).toBeVisible();
  await page.keyboard.press('Escape');

  const id = await rows(page).first().locator('input[name="id"]').getAttribute('value');
  // On a phone the checkboxes show after «تحديد».
  if (await page.locator('.dv-picker').isVisible()) await page.locator('.dv-picker').click();
  await rows(page).first().locator('input[name="id"]').check();
  await expect(page.locator('.dv-bulk')).toBeVisible();
  const [request] = await Promise.all([
    context.waitForEvent('request', (r) => r.method() === 'POST' && r.url().endsWith('/students/print')),
    page.locator('.dv-bulk button[aria-label]:not([data-unselect])').click(),
  ]);
  expect(request.postData()).toContain(`id=${id}`);
  await context.close();
});

test('a printed PDF opens from memory, so the viewer can save it (045 FR-010)', async ({ page, context }) => {
  await context.route('**/students/print*', (route) => route.fulfill({ contentType: 'application/pdf', body: '%PDF-1.4\n%%EOF' }));
  await open(page);
  await page.evaluate(() => {
    const real = window.open.bind(window);
    window.open = (...args) => {
      const tab = real(...args)!;
      const replace = URL.createObjectURL;
      URL.createObjectURL = (blob) => {
        const url = replace(blob);
        document.body.dataset.pdf = `${(blob as Blob).type} ${url}`;
        return url;
      };
      return tab;
    };
  });
  await page.locator('.dv-tool[form="dv-print-students"]').click();
  await page.locator('[data-title-ok]').click();
  await expect(page.locator('body')).toHaveAttribute('data-pdf', /^application\/pdf blob:/);
});

for (const width of [1280, 768, 390]) {
  test(`at ${width} px: no sideways scroll, one row height, no axe violation`, async ({ page, isMobile }) => {
    test.skip(isMobile && width !== 390, 'the phone project keeps its own width');
    if (!isMobile) await page.setViewportSize({ width, height: 900 });
    await open(page);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
    const heights = await rows(page).evaluateAll((all) => [...new Set(all.map((r) => Math.round(r.getBoundingClientRect().height)))]);
    // A wide table has one row height; a phone row is 72 px and grows for a second line of details (046 FR-005).
    if (width >= 1024) expect(heights).toHaveLength(1);
    else expect(Math.min(...heights)).toBeGreaterThanOrEqual(72);
    const results = await new AxeBuilder({ page }).include('main').analyze();
    expect(results.violations.map((v) => `${v.id}: ${v.help} (${v.nodes[0]?.target})`)).toEqual([]);
  });
}

test('letters typed as the results arrive are searched too', async ({ page }) => {
  await open(page);
  // `afterSwap` is the moment htmx has replaced the bar and does not listen to the new one yet.
  await page.evaluate(() => {
    const type = (text: string) => {
      const q = document.querySelector<HTMLInputElement>('#dv-q-students')!;
      q.value = text;
      q.dispatchEvent(new Event('input', { bubbles: true }));
    };
    document.addEventListener('htmx:afterSwap', () => type('zzzz'), { once: true });
    type('aaaa');
  });
  await expect(page).toHaveURL(/[?&]q=zzzz/);
});

test('closing the column picker discards the draft without a script error', async ({ page, isMobile }) => {
  test.skip(isMobile, 'the picker is a wide layout menu');
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await open(page);
  await page.locator('[popovertarget]').filter({ has: page.locator('use[href="#i-columns"]') }).first().click();
  const box = page.locator('.dv-cols:popover-open [name="col"]:not(:disabled)').first();
  const was = await box.isChecked();
  await box.click();
  await page.keyboard.press('Escape');
  await expect(page.locator('.dv-cols:popover-open')).toHaveCount(0);
  await page.locator('[popovertarget]').filter({ has: page.locator('use[href="#i-columns"]') }).first().click();
  await expect(box).toBeChecked({ checked: was });
  expect(errors).toEqual([]);
});

test('section tabs stay on one line, with the rest under «المزيد»', async ({ page }) => {
  // A ResizeObserver loop is a window error with no stack, not a page error.
  await page.addInitScript(() => window.addEventListener('error', (e) => ((window as any).loops ||= []).push(e.message)));
  await page.context().addCookies(director);
  await page.setViewportSize({ width: 390, height: 800 });
  await page.goto('/s/sidr/director/registers/outstanding');
  const nav = page.locator('nav.tabs');
  await expect(nav.locator('.tab-more')).toBeVisible();
  const box = (await nav.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(390);
  const tops = await nav.evaluate((n) => [...n.querySelectorAll(':scope > .tab, :scope > .tab-more')].map((t) => Math.round(t.getBoundingClientRect().top)));
  expect(new Set(tops).size).toBe(1);
  await expect(nav.locator(':scope > .tab[aria-current="page"]')).toBeVisible();
  await nav.locator('.tab-more summary').click();
  await expect(nav.locator('.tab-more .tab').first()).toBeVisible();
  expect(await page.evaluate(() => (window as any).loops)).toBeUndefined();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
});

test('a phone row wraps its details to a second line instead of cutting them (009 FR-040)', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 });
  await page.context().addCookies(director);
  // A range of weeks, so the list has rows whatever day the suite runs on (today can be a rest day).
  const around = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString().slice(0, 10);
  await page.goto(`/s/sidr/director/office/sessions?from=${around(-14)}&from_to=${around(14)}`);
  const details = page.locator('.dv-r .dv-second');
  await expect(details.first()).toBeVisible();
  expect(await details.evaluateAll((all) => all.filter((el) => el.scrollHeight > el.clientHeight + 1 || getComputedStyle(el).whiteSpace === 'nowrap').length)).toBe(0);
});
