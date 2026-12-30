// School settings and per-school rendering (feature 001 T052; quickstart V6, V7; spec US2).
//
// Runs against the devserver with a fresh seeded database (MANBITNA_FRESH_DATABASE, switched on by
// playwright.config.ts when DATABASE_URL_OWNER is set). The directors sign in by email code, read
// from /dev/outbox like a person would. Fictional data only. Without DATABASE_URL_OWNER the suite
// skips, unless MANBITNA_REQUIRE_DB=1 (CI), which makes a missing database a failure.
//
// The two projects (desktop and phone) run in parallel against one database, and other suites use
// the Sidr school, so: Sidr is only read here, and every test that reads or changes Nour takes a
// lock first and puts Nour back as it found it.
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { withLock } from '../locks';
import { sessionCookies } from '../auth/support';
import { test, expect, type APIRequestContext, type Browser, type Cookie, type Page } from '@playwright/test';

const haveDb = !!process.env.DATABASE_URL_OWNER;
if (!haveDb && process.env.MANBITNA_REQUIRE_DB === '1') {
  throw new Error('DATABASE_URL_OWNER is not set, and MANBITNA_REQUIRE_DB=1 makes a missing database a failure');
}
test.skip(!haveDb, 'needs DATABASE_URL_OWNER (a throwaway PostgreSQL server)');

test.setTimeout(90_000);

const SIDR_DIRECTOR = 'director@sidr.example.test';
const NOUR_DIRECTOR = 'director@nour.example.test';
const SIDR = '/s/sidr/director/admin/settings';
const NOUR = '/s/nour/director/admin/settings';
const NOUR_INVITATION = '/i/Zml4dHVyZS1ub3VyLWh1ZGEtaW52aXRlLTAwMDAwMDE'; // the seeded one for Huda (fictional)

// A real 1x1 PNG, enough for the browser to decode.
const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
  'base64',
);
const LONG_NAME = 'مدرسة النور الأهلية للتعليم القرآني واللغات الأجنبية والعلوم'; // 60 characters

// ---------------------------------------------------------------------------------------------
// Locks and sign-in

type Mail = { to: string; subject: string; text: string };

async function mailTo(request: APIRequestContext, to: string, match: RegExp): Promise<RegExpMatchArray> {
  for (let i = 0; i < 50; i++) {
    const mails: Mail[] = await (await request.get('/dev/outbox')).json();
    for (const m of mails.reverse()) {
      const hit = m.to === to ? match.exec(m.text) : null;
      if (hit) return hit;
    }
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`no email to ${to} matching ${match}`);
}

let sidrCookies: Cookie[] = [];
let nourCookies: Cookie[] = [];

// Sessions come from the one shared cache of tests/e2e/auth/support.ts: a sign-in code is limited
// per address (3 in 15 minutes), so every spec of the run reuses the same signed-in director.
test.beforeAll(async ({ browser, baseURL }) => {
  sidrCookies = await sessionCookies(browser, baseURL!, SIDR_DIRECTOR);
  nourCookies = await sessionCookies(browser, baseURL!, NOUR_DIRECTOR);
});

test.beforeEach(async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light', reducedMotion: 'reduce' });
});

/** Runs `body` as a director of one school, alone with Nour. */
async function asDirector(page: Page, baseURL: string | undefined, school: 'sidr' | 'nour') {
  await page.context().addCookies(school === 'sidr' ? sidrCookies : nourCookies);
  return new URL(baseURL!).port;
}

const look = (page: Page) =>
  page.evaluate(() => {
    const html = document.documentElement;
    const button = document.querySelector('.btn[data-variant="primary"]');
    return {
      palette: html.getAttribute('data-palette'),
      style: html.getAttribute('data-style'),
      lang: html.lang,
      dir: html.dir,
      // Not every page has a primary button (the role homes have none).
      button: button ? getComputedStyle(button).backgroundColor : '',
      font: getComputedStyle(document.body).fontFamily,
    };
  });

const preview = async (page: Page) => ({
  digits: await page.getByTestId('preview-digits').innerText(),
  months: await page.getByTestId('preview-months').innerText(),
  weekend: await page.getByTestId('preview-weekend').innerText(),
  date: await page.getByTestId('preview-date').innerText(),
  offset: (await page.getByTestId('preview-offset').innerText()).trim(),
});

/** The settings form posted as the browser does (same origin), without driving every control. */
async function post(page: Page, body: string): Promise<number> {
  return page.evaluate(async (b) => {
    const r = await fetch(location.pathname, {
      method: 'POST',
      headers: { 'content-type': 'application/x-www-form-urlencoded' },
      body: b,
      redirect: 'manual',
    });
    return r.type === 'opaqueredirect' ? 303 : r.status;
  }, body);
}

// ---------------------------------------------------------------------------------------------
// V6

test('V6: Sidr and Nour show their own palette, style, digits, months, weekend and clock', async ({ page, baseURL }) => {
  const port = await asDirector(page, baseURL, 'nour');
  await withLock(port, 'nour-settings', async () => {
    await page.goto(NOUR);
    const nour = { look: await look(page), preview: await preview(page) };
    await page.context().clearCookies();
    await asDirector(page, baseURL, 'sidr');
    await page.goto(SIDR);
    const sidr = { look: await look(page), preview: await preview(page) };

    // Palette: each page wears only its own; every school wears Waha and its type (012 R13, R14).
    expect(sidr.look).toMatchObject({ palette: 'sidr', style: 'waha', lang: 'ar', dir: 'rtl', button: 'rgb(15, 90, 80)' });
    expect(nour.look).toMatchObject({ palette: 'nour', style: 'waha', lang: 'ar', dir: 'rtl', button: 'rgb(47, 62, 158)' });
    for (const look of [sidr.look, nour.look]) {
      expect(look.font).toContain('IBM Plex Sans Arabic');
      expect(look.font).not.toContain('Readex Pro');
    }

    // Digits, month names and weekend: Sidr Western digits, Maghreb months, Friday-Saturday;
    // Nour Arabic-Indic digits, Mashreq months, Saturday-Sunday.
    expect(sidr.preview.digits).toBe('0123456789');
    expect(nour.preview.digits).toBe('٠١٢٣٤٥٦٧٨٩');
    expect(sidr.preview.months).toBe('جانفي · أوت · ديسمبر');
    expect(nour.preview.months).toBe('كانون الثاني · آب · كانون الأول');
    expect(sidr.preview.weekend).toBe('الجمعة، السبت');
    expect(nour.preview.weekend).toBe('السبت، الأحد');
    // Dates: Sidr shows the Gregorian and the Hijri date in Western digits, Nour the Gregorian one in its own digits.
    expect(sidr.preview.date).toMatch(/^\d{1,2} \S+ \d{4} · \d{1,2} .+ \d{4} هـ$/);
    expect(nour.preview.date).toMatch(/^[٠-٩]{1,2} .+ [٠-٩]{4}$/);
    expect(nour.preview.date).not.toMatch(/[0-9]/);
    // The clock is in each school's own zone: Africa/Algiers is UTC+1 all year, Europe/Paris UTC+1 or UTC+2.
    expect(sidr.preview.offset).toBe('+01:00');
    expect(nour.preview.offset).toMatch(/^\+٠[١٢]:٠٠$/);
  });
});

test('the settings page is right to left, does not scroll sideways and offers only the catalog', async ({ page, baseURL }) => {
  await asDirector(page, baseURL, 'sidr');
  await page.goto(SIDR);
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('إعدادات المدرسة');
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
  expect(overflow, 'no horizontal scroll').toBe(false);
  // Only the offered palettes are tiles, and the school's own is the one checked.
  await expect(page.locator('input[name="palette"]')).toHaveCount(8);
  await expect(page.locator('input[name="palette"]:checked')).toHaveValue('sidr');
  // 012 FR-011: no typeface choice any more; each tile previews its palette's band, button and chip.
  await expect(page.locator('input[name="typeface"]')).toHaveCount(0);
  await expect(page.locator('.pal-tile[data-pal] .pal-band')).toHaveCount(8);
  // A manager's other roles cannot open it: a teacher's direct link is a 403 (V3 for settings).
  const refused = await page.goto('/s/sidr/teacher/admin/settings');
  expect(refused?.status()).toBe(403);
});

test('choosing a palette previews at once, saves for the whole school, and refuses anything outside the catalog', async ({ page, baseURL }) => {
  const port = await asDirector(page, baseURL, 'nour');
  await withLock(port, 'nour-settings', async () => {
    try {
      await page.goto(NOUR);
      await page.locator('label.pal:has(input[value="layl"])').click();
      // The preview shows the pick before anything is saved.
      const main = await page.locator('input[name="palette"][value="layl"]').getAttribute('data-light');
      const previewMain = await page.locator('[data-preview]').evaluate((el) => el.style.getPropertyValue('--mb-main'));
      expect(previewMain).toBe(main!.split(',')[0]);
      await expect(page.locator('html')).toHaveAttribute('data-palette', 'nour');

      await page.locator('button[form="settings-form"]').click();
      await expect(page.locator('.banner')).toContainText('تم حفظ الإعدادات');
      const saved = await look(page);
      expect(saved).toMatchObject({ palette: 'layl', style: 'waha' });
      // Every page of the school wears it.
      await page.goto('/s/nour/director/');
      expect(await look(page)).toMatchObject({ palette: 'layl', style: 'waha' });
      await page.goto('/s/nour/director/admin/people');
      expect(await look(page)).toMatchObject({ palette: 'layl', style: 'waha' });
      // The other school is unaffected.
      await page.context().clearCookies();
      await asDirector(page, baseURL, 'sidr');
      await page.goto('/s/sidr/director/');
      expect(await look(page)).toMatchObject({ palette: 'sidr', style: 'waha' });

      // A colour that is not in the catalog is refused, in Arabic, and nothing changes.
      await page.context().clearCookies();
      await asDirector(page, baseURL, 'nour');
      await page.goto(NOUR);
      expect(await post(page, 'palette=%23FF00FF')).toBe(422);
      await page.goto(NOUR);
      await expect(page.locator('html')).toHaveAttribute('data-palette', 'layl');
    } finally {
      await page.context().clearCookies();
      await asDirector(page, baseURL, 'nour');
      await page.goto(NOUR);
      await post(page, 'palette=nour');
    }
  });
});

test('calendar settings change digits, months and the weekend on the page and the date picker', async ({ page, baseURL }) => {
  const port = await asDirector(page, baseURL, 'nour');
  await withLock(port, 'nour-settings', async () => {
    try {
      await page.goto(NOUR);
      await page.locator('label.radio:has(input[name="digit_system"][value="latn"])').click();
      await page.locator('label.radio:has(input[name="month_names"][value="maghreb"])').click();
      await page.locator('label.radio:has(input[name="calendar_display"][value="both"])').click();
      for (const d of ['6', '7']) await page.locator(`.check:has(input[name="weekend_days"][value="${d}"])`).click();
      for (const d of ['5']) await page.locator(`.check:has(input[name="weekend_days"][value="${d}"])`).click();
      await page.locator('button[form="settings-form"]').click();
      await expect(page.locator('.banner')).toContainText('تم حفظ الإعدادات');
      const p = await preview(page);
      expect(p.digits).toBe('0123456789');
      expect(p.months).toBe('جانفي · أوت · ديسمبر');
      expect(p.weekend).toBe('الجمعة');
      expect(p.date).toMatch(/هـ$/);
      // The date picker of the grants page reads the same settings.
      await page.goto('/s/nour/director/admin/grants');
      const picker = page.locator('[data-date-picker]').first();
      await expect(picker).toHaveAttribute('data-weekend', '5');
      await expect(picker).toHaveAttribute('data-digits-style', 'latn');
      await expect(picker).toHaveAttribute('data-calendar', 'both');
      await expect(picker).toHaveAttribute('data-locale', 'ar-DZ');

      // A refusal keeps what was typed and shows the message by its field.
      await page.goto(NOUR);
      await page.fill('#phone_region', 'xx1');
      await page.selectOption('#timezone', 'Europe/Paris');
      await page.locator('button[form="settings-form"]').click();
      await expect(page.locator('#phone_region-error')).toContainText('أدخل رمز البلد');
      await expect(page.locator('#phone_region')).toHaveValue('xx1'); // what was typed is kept
      await expect(page.locator('#phone_region')).toHaveAttribute('aria-invalid', 'true');
    } finally {
      await page.context().clearCookies();
      await asDirector(page, baseURL, 'nour');
      await page.goto(NOUR);
      await post(
        page,
        'section=main&name_ar=%D9%85%D8%AF%D8%B1%D8%B3%D8%A9+%D8%A7%D9%84%D9%86%D9%88%D8%B1&timezone=Europe%2FParis&currency=EUR&phone_region=FR' +
          '&weekend_days=6&weekend_days=7&digit_system=arab&month_names=mashreq&calendar_display=gregorian&default_language=ar' +
          '&enabled_languages=ar&enabled_languages=fr&attendance_mode=per_session',
      );
    }
  });
});

// ---------------------------------------------------------------------------------------------
// V7

async function boxes(page: Page, selector: string) {
  return page.locator(selector).evaluate((el) => {
    const r = el.getBoundingClientRect();
    return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height };
  });
}

function overlaps(a: { left: number; right: number; top: number; bottom: number }, b: typeof a) {
  return a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
}

test('V7: a 60-character school name beside a logo stays legible in the header and on the invitation', async ({ page, baseURL }, info) => {
  const port = await asDirector(page, baseURL, 'nour');
  await withLock(port, 'nour-settings', async () => {
    try {
      expect([...LONG_NAME]).toHaveLength(60);
      await page.goto(NOUR);
      await page.fill('#name_ar', LONG_NAME);
      await page.locator('button[form="settings-form"]').click();
      await expect(page.locator('.banner')).toContainText('تم حفظ الإعدادات');

      // Upload a logo.
      await page.setInputFiles('#logo', { name: 'logo.png', mimeType: 'image/png', buffer: PNG });
      await page.locator('form[enctype="multipart/form-data"]').getByRole('button', { name: 'رفع' }).click();
      await expect(page.locator('#logo-section .banner')).toContainText('تم حفظ الشعار');
      await expect(page.getByTestId('logo-preview')).toBeVisible();

      // On a phone only a home carries the school header (051 FR-028).
      for (const url of info.project.name === 'phone' ? ['/s/nour/director/'] : [NOUR, '/s/nour/director/']) {
        await page.goto(url);
        const header = page.locator('.school-header');
        const logo = header.locator('img.mark-logo');
        await expect(logo).toBeVisible();
        expect(await logo.evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth > 0), 'the logo loads').toBe(true);
        const name = header.locator('.school-name');
        await expect(name).toHaveText(LONG_NAME);
        const [l, n] = [await boxes(page, '.school-header img.mark-logo'), await boxes(page, '.school-header .school-name')];
        expect(overlaps(l, n), `the name does not run under the logo on ${url}`).toBe(false);
        // The whole name is there: nothing is cut or clipped.
        const clipped = await name.evaluate((el) => el.scrollWidth > el.clientWidth || el.scrollHeight > el.clientHeight);
        expect(clipped, 'the name is not clipped').toBe(false);
        expect(n.height, 'it wraps to at most four lines').toBeLessThan(160);
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
        expect(overflow, 'no horizontal scroll').toBe(false);
      }

      // The invitation landing (no account needed) shows the same logo and name without overlap.
      const anonymous = await page.context().browser()!.newContext({ baseURL, viewport: page.viewportSize() ?? undefined });
      const tab = await anonymous.newPage();
      await tab.goto(NOUR_INVITATION);
      await expect(tab.locator('html')).toHaveAttribute('data-palette', 'nour');
      const logo = tab.locator('.auth-mark img.mark-logo');
      await expect(logo).toBeVisible();
      await expect(tab.locator('.auth-school')).toContainText(LONG_NAME);
      const overflow = await tab.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
      expect(overflow, 'no horizontal scroll on the invitation').toBe(false);
      const [lb, nb] = [await boxes(tab, '.auth-mark img.mark-logo'), await boxes(tab, '.auth-school')];
      expect(overlaps(lb, nb)).toBe(false);
      await anonymous.close();
    } finally {
      await page.context().clearCookies();
      await asDirector(page, baseURL, 'nour');
      await page.goto(NOUR);
      if (await page.locator('form[action$="/logo/remove"]').count()) {
        await page.locator('form[action$="/logo/remove"]').getByRole('button').click();
      }
      await post(page, 'section=main&name_ar=%D9%85%D8%AF%D8%B1%D8%B3%D8%A9+%D8%A7%D9%84%D9%86%D9%88%D8%B1' +
        '&timezone=Europe%2FParis&currency=EUR&phone_region=FR&weekend_days=6&weekend_days=7&digit_system=arab' +
        '&month_names=mashreq&calendar_display=gregorian&default_language=ar&enabled_languages=ar&enabled_languages=fr&attendance_mode=per_session');
    }
  });
});

test('a logo that is too big, not an image or an unsafe SVG is refused with a message and changes nothing', async ({ page, baseURL }) => {
  const port = await asDirector(page, baseURL, 'nour');
  await withLock(port, 'nour-settings', async () => {
    await page.goto(NOUR);
    const form = page.locator('form[enctype="multipart/form-data"]');
    const message = page.locator('.filepick .fmsg[data-kind="error"]');

    // Checked in the browser before anything is sent: a file over 512 KB, and a type that is not accepted.
    await page.setInputFiles('#logo', { name: 'big.png', mimeType: 'image/png', buffer: Buffer.alloc(600 * 1024, 1) });
    await expect(message).toContainText('512');
    await page.setInputFiles('#logo', { name: 'photo.gif', mimeType: 'image/gif', buffer: Buffer.from('GIF89a') });
    await expect(message).toContainText('PNG');

    // The server checks again: an SVG with a script gets past the browser's check, not the server's.
    const svg = '<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><path d="M0 0"/></svg>';
    await page.setInputFiles('#logo', { name: 'evil.svg', mimeType: 'image/svg+xml', buffer: Buffer.from(svg) });
    await form.getByRole('button', { name: 'رفع' }).click();
    await expect(page.locator('.filepick .fmsg[data-kind="error"]')).toContainText('SVG');
    await expect(page.getByTestId('logo-none')).toBeVisible();
    await expect(page.locator('.school-header img.mark-logo')).toHaveCount(0);

    // A plain SVG is accepted, and removed again.
    const plain = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="32" r="28" fill="#2F3E9E"/></svg>';
    await page.setInputFiles('#logo', { name: 'plain.svg', mimeType: 'image/svg+xml', buffer: Buffer.from(plain) });
    await form.getByRole('button', { name: 'رفع' }).click();
    await expect(page.locator('#logo-section .banner')).toContainText('تم حفظ الشعار');
    await page.reload(); // only the logo's section was swapped (015 FR-042)
    const src = await page.locator('.school-header img.mark-logo').getAttribute('src');
    const served = await page.request.get(src!);
    expect(served.status()).toBe(200);
    expect(served.headers()['content-type']).toBe('image/svg+xml');
    expect(served.headers()['content-security-policy']).toContain("default-src 'none'");
    expect(served.headers()['content-security-policy']).toContain('sandbox');
    await page.locator('form[action$="/logo/remove"]').getByRole('button', { name: 'إزالة الشعار' }).click();
    await expect(page.locator('#logo-section .banner')).toContainText('تمت إزالة الشعار');
    await page.reload();
    await expect(page.locator('.school-header img.mark-logo')).toHaveCount(0);
    expect((await page.request.get(src!)).status()).toBe(404);
  });
});
