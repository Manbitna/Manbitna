import { test, expect, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';

const offer = '[data-school-install]';
const promptButton = '[data-install-prompt]';
const help = '[data-install-help]';
const openHelp = help + ' > summary';

// Serve the real Askama partial on localhost. No test routes in the product.
async function open(page: Page, view = 'home', lang = 'ar') {
  const html = readFileSync('target/school-install/' + lang + '-' + view + '.html', 'utf8');
  await page.route('**/fixture/' + view, route => route.fulfill({
    contentType: 'text/html; charset=utf-8',
    body: `<!doctype html><html lang="${lang}" dir="${lang === 'ar' ? 'rtl' : 'ltr'}" data-palette="sidr" data-style="waha">
      <meta name="viewport" content="width=device-width, initial-scale=1">
      <link rel="stylesheet" href="/css/tokens.css"><link rel="stylesheet" href="/css/base.css">
      <link rel="stylesheet" href="/css/components.css"><script defer src="/js/install.js"></script>
      <main id="main" tabindex="-1">${html}<a href="/design">Home</a></main></html>`,
  }));
  await page.goto('/fixture/' + view);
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
  expect(await emit(page, 'accepted')).toBe(false);
});

test.describe('school desktop launcher', () => {
  test.beforeEach(async ({ page, isMobile }) => {
    test.skip(!!isMobile);
    await page.addInitScript(() => Object.defineProperty(navigator, 'platform', { value: 'Win32' }));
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
    await page.locator('main > a').click();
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

  test('dismissal survives a home refresh even without storage', async ({ page }) => {
    await page.addInitScript(() => Object.defineProperty(window, 'sessionStorage', { get() { throw Error('blocked'); } }));
    await open(page);
    await page.locator('[data-install-later]').click();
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
    await page.emulateMedia({ media: 'screen' });
    await expect(page.locator(offer)).toBeVisible();
    await page.evaluate(() => window.dispatchEvent(new Event('appinstalled')));
    await expect(page.locator(offer)).toBeHidden();
    await page.addInitScript(() => {
      const original = window.matchMedia.bind(window);
      window.matchMedia = query => query.includes('display-mode: standalone') ? original('all') : original(query);
    });
    await open(page, 'account');
    await expect(page.locator(offer)).toBeHidden();
  });
});
