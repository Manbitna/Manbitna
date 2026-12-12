import { test, expect, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';

const offer = '[data-school-install]';
const promptButton = '[data-install-prompt]';
const help = '[data-install-help]';
const openHelp = help + ' > summary';
const rail = '[data-install-rail]';
const native = '[data-native-install]';

// Serve the real Askama partial on localhost. No test routes in the product.
async function fixture(page: Page, view: string, lang: string, suffix: string, url: string) {
  const html = readFileSync('target/school-install/' + lang + '-' + view + suffix + '.html', 'utf8');
  await page.route('**' + url, route => route.fulfill({
    contentType: 'text/html; charset=utf-8',
    body: `<!doctype html><html lang="${lang}" dir="${lang === 'ar' ? 'rtl' : 'ltr'}" data-palette="sidr" data-style="waha">
      <meta name="viewport" content="width=device-width, initial-scale=1">
      <link rel="stylesheet" href="/css/tokens.css"><link rel="stylesheet" href="/css/base.css">
      <link rel="stylesheet" href="/css/components.css"><script defer src="/js/ui.js"></script>
      <script defer src="/js/install.js"></script>
      <main id="main" tabindex="-1">${html}<a href="/design">Home</a></main></html>`,
  }));
}

async function open(page: Page, view = 'home', lang = 'ar', suffix = '') {
  const path = '/fixture/' + view;
  await fixture(page, view, lang, suffix, path);
  await page.goto(path);
}

async function emit(page: Page, outcome: string) {
  return page.evaluate(outcome => {
    const event = Object.assign(new Event('beforeinstallprompt', { cancelable: true }), {
      prompt: async () => {
        document.body.dataset.prompted = 'yes';
        if (outcome === 'blocked') throw Error('blocked');
        return { outcome };
      },
      userChoice: Promise.resolve({ outcome }),
    });
    return !window.dispatchEvent(event);
  }, outcome);
}

test('phone never promotes a desktop installation', async ({ page, isMobile }) => {
  test.skip(!isMobile);
  await open(page);
  await expect(page.locator(offer)).toBeHidden();
  await expect(page.locator(rail)).toBeHidden();
  expect(await emit(page, 'accepted')).toBe(false);
});

for (const platform of ['android', 'iphone']) {
  test(platform + ' shows its own preview, then its published listing and Account retry', async ({ page, isMobile }) => {
    test.skip(!isMobile);
    await page.addInitScript(device => {
      const ua = device === 'iphone' ? 'iPhone Mobile Safari' : 'Android Mobile Chrome';
      Object.defineProperty(navigator, 'userAgent', { value: ua });
    }, platform);
    const target = platform === 'android' ? 'https://play.google.com/store/apps/details?id=com.manbitna.app'
      : 'https://apps.apple.com/app/id123456789';
    const current = page.locator('[data-store="' + platform + '"]');
    const other = platform === 'android' ? '-iphone' : '-android';
    const fetched = new Set<string>();
    page.on('request', request => {
      const { pathname } = new URL(request.url());
      if (pathname.startsWith('/store/')) fetched.add(pathname);
    });
    const checkBadge = async (lang: string) => {
      const src = '/store/' + platform + '-' + lang + '.svg';
      const image = current.locator('img');
      await expect(image).toHaveAttribute('src', src);
      await expect(current).toHaveAccessibleName(platform === 'android' ? /Google Play/ : /App Store/);
      await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBeGreaterThan(0);
      await expect(image).toHaveCSS('object-fit', 'contain');
      expect(await image.evaluate(img => img.getBoundingClientRect().height)).toBeGreaterThanOrEqual(40);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    };
    await page.setViewportSize({ width: 320, height: 640 });
    await open(page);
    await expect(current).toBeVisible();
    await expect(current).toBeDisabled();
    await checkBadge('ar');
    await expect(current).toHaveAccessibleName(/قريبًا/);
    await expect(page.locator('[data-native-preview]')).toContainText('قريبًا');
    expect([...fetched]).toEqual(['/store/' + platform + '-ar.svg']);
    await expect(page.locator(native + ' a')).toHaveCount(0);
    await expect(page.locator('[data-native-preview]')).toBeVisible();
    await page.locator(native + ' [data-install-later]').click();
    await page.reload();
    await expect(page.locator(native)).toBeHidden();
    await open(page, 'account', 'fr', other);
    await checkBadge('fr');
    await expect(current).toBeVisible();
    await expect(current).toBeDisabled();
    await expect(page.locator('[data-store]:visible')).toHaveCount(1);
    await open(page, 'home', 'ar', '-' + platform);
    await checkBadge('ar');
    await expect(current).toBeVisible();
    await expect(current).toHaveAttribute('href', target);
    await expect(page.locator('[data-native-ready]')).toBeVisible();
    await page.reload();
    await expect(page.locator(native)).toBeHidden();
    await open(page, 'account', 'en', '-both');
    await checkBadge('en');
    expect([...fetched].every(path => path.startsWith('/store/' + platform + '-'))).toBe(true);
    await expect(page.locator('[data-store]:visible')).toHaveCount(1);
    await expect(current).toHaveAttribute('href', target);
    await expect(current).toHaveAttribute('rel', 'noopener noreferrer');
    await expect(page.locator(offer)).toBeHidden();
    await page.emulateMedia({ media: 'print' });
    await expect(page.locator(native)).toBeHidden();
  });
}

test.describe('school desktop launcher', () => {
  test.beforeEach(async ({ page, isMobile }) => {
    test.skip(!!isMobile);
    await page.addInitScript(() => Object.defineProperty(navigator, 'platform', { value: 'Win32' }));
  });

  test('only the first eligible home introduces setup and the rail opens account help', async ({ page }) => {
    await page.setViewportSize({ width: 500, height: 750 });
    await open(page, 'home', 'ar', '-both');
    await expect(page.locator(rail)).toBeHidden();
    await expect(page.locator(native)).toBeHidden();
    await page.setViewportSize({ width: 1120, height: 720 });
    await expect(page.locator(offer)).toBeVisible();
    await page.reload();
    await expect(page.locator(offer)).toBeHidden();
    await expect(page.locator(rail)).toBeVisible();
    await fixture(page, 'account', 'ar', '', '/account');
    await page.locator(rail).focus();
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(/\/account#school-install$/);
    await expect(page.locator(openHelp)).toBeFocused();
    await expect(page.locator(help)).toHaveAttribute('open', '');
    await expect(page.locator('body')).not.toHaveAttribute('data-prompted', 'yes');
    // Same port, separate origin, as with the two school subdomains.
    const second = new URL('/fixture/home', page.url());
    second.hostname = second.hostname === 'localhost' ? '127.0.0.1' : 'localhost';
    await page.goto(second.href);
    await expect(page.locator(offer)).toBeVisible();
  });

  test('manual steps, keyboard focus and continued web use without an event', async ({ page }) => {
    await open(page);
    await expect(page.locator(offer)).toHaveCSS('direction', 'rtl');
    await expect(page.locator(offer + ' bdi')).toContainText('A & B');
    await expect(page.locator(promptButton)).toBeHidden();
    await page.locator(openHelp).focus();
    await page.keyboard.press('Enter');
    const browser = await page.evaluate(() => navigator.userAgent.includes('Edg/') ? 'edge' : 'chrome');
    await expect(page.locator('[data-browser=' + browser + '] p')).toBeVisible();
    await page.locator('[data-browser=safari] summary').click();
    await expect(page.locator('[data-browser=safari] p')).toBeVisible();
    await page.locator('[data-install-close]').click();
    await expect(page.locator(openHelp)).toBeFocused();
    await page.locator('a[href="/design"]').click();
    await expect(page).toHaveURL(/\/design$/);
  });

  test('late prompt is single use and cancellation allows account retry', async ({ page }) => {
    await open(page);
    expect(await emit(page, 'dismissed')).toBe(true);
    await expect(page.locator('body')).not.toHaveAttribute('data-prompted', 'yes');
    await page.locator(promptButton).click();
    await expect(page.locator(offer)).toBeHidden();
    await expect(page.locator('#main')).toBeFocused();
    await page.reload();
    await expect(page.locator(offer)).toBeHidden();
    await open(page, 'account', 'fr');
    await expect(page.locator(offer)).toBeVisible();
    await emit(page, 'dismissed');
    await page.locator(promptButton).click();
    await expect(page.locator(promptButton)).toBeHidden();
    await expect(page.locator(openHelp)).toBeFocused();
    await emit(page, 'accepted');
    await page.locator(promptButton).click();
    await expect(page.locator(offer)).toBeHidden();
  });

  test('blocked installation leaves instructions and a working page', async ({ page }) => {
    await open(page, 'home', 'en');
    await emit(page, 'blocked');
    await page.locator(promptButton).click();
    await expect(page.locator(help)).toHaveAttribute('open', '');
    await expect(page.locator(offer)).toContainText('keep working');
    await expect(page.locator(promptButton)).toBeHidden();
  });

  test('a blocked local preference falls back to this tab without losing the account action', async ({ page }) => {
    await page.addInitScript(() => Object.defineProperty(window, 'localStorage', { get() { throw Error('blocked'); } }));
    await open(page, 'home', 'en');
    await expect(page.locator(offer)).toBeVisible();
    await page.locator(offer + ' [data-install-later]').click();
    await page.reload();
    await expect(page.locator(offer)).toBeHidden();
    await expect(page.locator(rail)).toBeVisible();
    await fixture(page, 'account', 'en', '', '/account');
    await page.locator(rail).click();
    await expect(page.locator(openHelp)).toBeFocused();
    await emit(page, 'accepted');
    await page.locator(promptButton).click();
    await expect(page.locator(offer)).toBeHidden();
  });

  test('dismissal survives an in-page refresh even without storage', async ({ page }) => {
    await page.addInitScript(() => {
      for (const key of ['localStorage', 'sessionStorage']) {
        Object.defineProperty(window, key, { get() { throw Error('blocked'); } });
      }
    });
    await open(page);
    await page.locator(offer + ' [data-install-later]').click();
    await expect(page.locator(rail)).toBeVisible();
    await page.locator(offer).evaluate(el => {
      const replacement = el.cloneNode(true) as HTMLElement;
      replacement.hidden = false;
      el.replaceWith(replacement);
      document.dispatchEvent(new Event('htmx:afterSwap'));
    });
    await expect(page.locator(offer)).toBeHidden();
  });

  test('standalone, installed and printing hide promotion', async ({ page }) => {
    await open(page);
    await page.emulateMedia({ media: 'print' });
    await expect(page.locator(offer)).toBeHidden();
    await expect(page.locator(rail)).toBeHidden();
    await page.emulateMedia({ media: 'screen' });
    await expect(page.locator(offer)).toBeVisible();
    await page.evaluate(() => window.dispatchEvent(new Event('appinstalled')));
    await expect(page.locator(offer)).toBeHidden();
    await expect(page.locator(rail)).toBeHidden();
    await page.addInitScript(() => {
      const original = window.matchMedia.bind(window);
      window.matchMedia = query => query.includes('display-mode: standalone') ? original('all') : original(query);
    });
    await open(page, 'account');
    await expect(page.locator(offer)).toBeHidden();
  });
});
