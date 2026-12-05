// School settings in the order of use (015 FR-011, T008).
//
// The school's details (identity and contacts) come first, with a Save that says what it saves; the appearance
// (logo and colours) follows, each part saved on its own; the preview of a palette shows an example of the
// button, which is not a control and takes no keyboard focus. Nothing here is saved by the layout checks: the
// one test that saves takes the Nour settings lock and puts the school back as it found it.
import { expect, test, type Page } from '@playwright/test';
import { sessionCookies } from '../auth/support';
import { portOf, withLock } from '../locks';

const NEEDS_DB = !process.env.DATABASE_URL_OWNER;
const SIDR_DIRECTOR = 'director@sidr.example.test';
const NOUR_DIRECTOR = 'director@nour.example.test';
const SIDR = '/s/sidr/director/admin/settings';
const NOUR = '/s/nour/director/admin/settings';

test.skip(NEEDS_DB, 'needs DATABASE_URL_OWNER (a throwaway PostgreSQL server)');
test.setTimeout(90_000);

const y = (page: Page, selector: string) => page.locator(selector).first().evaluate((el) => el.getBoundingClientRect().top + window.scrollY);

test('the details come before the appearance and each Save names what it saves', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, SIDR_DIRECTOR));
  await page.goto(SIDR);

  // Identity and contacts first, then the rest of the details, then the logo and the colours.
  const order = ['#name_ar', '#contact_phone', '#timezone', '#settings-form button[type=submit]', '#logo-section', '#branding'];
  const tops = [];
  for (const selector of order) tops.push(await y(page, selector));
  expect(tops, `the order of ${order.join(' < ')}`).toEqual([...tops].sort((a, b) => a - b));
  // A phone number is changed before any palette is met.
  expect(await y(page, '#contact_phone')).toBeLessThan(await y(page, '.brand-grid'));

  // Each Save has its own name; none is a bare "Save" that could be any of them.
  await expect(page.locator('#settings-form').getByRole('button', { name: 'حفظ بيانات المدرسة' })).toHaveCount(1);
  await expect(page.locator('[data-branding-picker]').getByRole('button', { name: 'حفظ المظهر' })).toHaveCount(1);
  await expect(page.locator('form[enctype="multipart/form-data"]').getByRole('button', { name: 'رفع' })).toHaveCount(1);
  await expect(page.getByRole('button', { name: 'حفظ', exact: true })).toHaveCount(0);
  // The details form holds the details and none of the appearance; the picker holds only the colours.
  await expect(page.locator('#settings-form input[name="palette"]')).toHaveCount(0);
  await expect(page.locator('[data-branding-picker] input[name="contact_phone"]')).toHaveCount(0);
});

test('the preview button is an example: not a button, not a keyboard stop', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, SIDR_DIRECTOR));
  await page.goto(SIDR);
  const sample = page.locator('[data-preview] .btn');
  await expect(sample).toHaveCount(1);
  expect(await sample.evaluate((el) => el.tagName)).toBe('SPAN');
  expect(await sample.evaluate((el) => el.tabIndex)).toBe(-1);
  await expect(page.locator('[data-preview] :is(a, button, input, select, textarea, summary, [tabindex])')).toHaveCount(0);
  // It still looks like the button of the palette it previews.
  const rest = page.locator('.pal-input:checked');
  await expect(rest).toHaveCount(1);
  expect(await sample.evaluate((el) => getComputedStyle(el).pointerEvents)).toBe('none');

  // From the colours, Tab goes to the Save of the colours, not into the preview.
  await rest.focus();
  await page.keyboard.press('Tab');
  await expect(page.locator('[data-branding-picker]').getByRole('button', { name: 'حفظ المظهر' })).toBeFocused();
});

test('a phone number is changed with its own Save, and the colours are left as they were', async ({ browser, baseURL, page }) => {
  const port = portOf(baseURL);
  await page.context().addCookies(await sessionCookies(browser, baseURL!, NOUR_DIRECTOR));
  await withLock(port, 'nour-settings', async () => {
    await page.goto(NOUR);
    const palette = await page.locator('.pal-input:checked').inputValue();
    const before = await page.locator('#contact_phone').inputValue();
    try {
      await page.locator('#contact_phone').fill('0555 12 34 56');
      await page.locator('#settings-form').getByRole('button', { name: 'حفظ بيانات المدرسة' }).click();
      await expect(page.locator('.banner')).toContainText('تم حفظ الإعدادات');
      await expect(page.locator('#contact_phone')).toHaveValue('0555 12 34 56');
      await expect(page.locator('.pal-input:checked')).toHaveValue(palette);
      await expect(page.locator('html')).toHaveAttribute('data-palette', palette);
    } finally {
      await page.goto(NOUR);
      await page.locator('#contact_phone').fill(before);
      await page.locator('#settings-form').getByRole('button', { name: 'حفظ بيانات المدرسة' }).click();
      await expect(page.locator('.banner')).toContainText('تم حفظ الإعدادات');
    }
  });
});

test('the settings page reads from the top on a phone and at 200% text with no sideways scroll of its forms', async ({ browser, baseURL, page }) => {
  await page.context().addCookies(await sessionCookies(browser, baseURL!, SIDR_DIRECTOR));
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(SIDR);
  await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
  for (const form of await page.locator('main form').all()) {
    expect(await form.evaluate((el) => el.scrollWidth - el.clientWidth), 'a form does not scroll sideways').toBeLessThanOrEqual(1);
  }
  // The first thing on the page is the school's own name and contacts.
  await expect(page.locator('#name_ar')).toBeVisible();
  expect(await y(page, '#name_ar')).toBeLessThan(await y(page, '#branding'));
});
