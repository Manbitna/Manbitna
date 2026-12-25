import { test, expect, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';

const offer = '[data-school-install]';
const promptButton = '[data-install-prompt]';
const safariHint = '[data-install-safari]';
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

  test('nothing is offered until the browser can install', async ({ page }) => {
    await open(page);
    await expect(page.locator(offer)).toBeHidden();
    await expect(page.locator(rail)).toBeHidden();
    expect(await emit(page, 'accepted')).toBe(true);
    await expect(page.locator(offer)).toBeVisible();
    await expect(page.locator(offer)).toHaveCSS('direction', 'rtl');
    await expect(page.locator(offer + ' bdi')).toContainText('A & B');
    await expect(page.locator(safariHint)).toBeHidden();
    await expect(page.locator('body')).not.toHaveAttribute('data-prompted', 'yes');
    await page.locator(promptButton).click();
    await expect(page.locator('body')).toHaveAttribute('data-prompted', 'yes');
    await expect(page.locator(offer)).toBeHidden();
    await expect(page.locator(rail)).toBeHidden();
  });

  test('the sidebar installs in one click, also after the home card was dismissed', async ({ page }) => {
    await open(page);
    await emit(page, 'accepted');
    await page.locator(offer + ' [data-install-later]').click();
    await expect(page.locator(offer)).toBeHidden();
    await page.locator(rail).focus();
    await page.keyboard.press('Enter');
    await expect(page.locator('body')).toHaveAttribute('data-prompted', 'yes');
    await expect(page).toHaveURL(/\/fixture\/home$/);
  });

  for (const outcome of ['dismissed', 'blocked']) {
    test('a ' + outcome + ' confirmation claims nothing and keeps the page working', async ({ page }) => {
      await open(page);
      await emit(page, outcome);
      await page.locator(promptButton).click();
      await expect(page.locator(offer)).toBeHidden();
      await expect(page.locator('#main')).toBeFocused();
      await page.locator('a[href="/design"]').click();
      await expect(page).toHaveURL(/\/design$/);
    });
  }

  test('only the first eligible home introduces setup, account keeps offering it', async ({ page }) => {
    await open(page);
    await emit(page, 'accepted');
    await expect(page.locator(offer)).toBeVisible();
    await page.reload();
    await emit(page, 'accepted');
    await expect(page.locator(offer)).toBeHidden();
    await expect(page.locator(rail)).toBeVisible();
    await open(page, 'account', 'fr');
    await emit(page, 'accepted');
    await expect(page.locator(offer)).toBeVisible();
  });

  test('Safari gets one sentence and the sidebar leads to it', async ({ page }) => {
    await page.addInitScript(() => Object.defineProperty(navigator, 'userAgent', { value: 'Macintosh Version/18 Safari/605' }));
    await open(page);
    await expect(page.locator(safariHint)).toContainText('Dock');
    await expect(page.locator(promptButton)).toBeHidden();
    await fixture(page, 'account', 'ar', '', '/account');
    await page.locator(rail).click();
    await expect(page).toHaveURL(/\/account#school-install$/);
    await expect(page.locator(safariHint)).toBeVisible();
  });

  test('standalone, installed and printing hide promotion', async ({ page }) => {
    await open(page);
    await emit(page, 'accepted');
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
    await emit(page, 'accepted');
    await expect(page.locator(offer)).toBeHidden();
  });
});
