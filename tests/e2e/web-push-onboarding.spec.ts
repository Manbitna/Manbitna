import { expect, test, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { DIRECTOR, mailTo, needsDatabase, withSignInLock } from './auth/support';

const offer = '[data-push-offer]';

test('email sign-in lands on a school page that proactively offers browser push', async ({ page }, info) => {
  needsDatabase(info.skip);
  const email = info.project.name === 'phone' ? 'director@nour.example.test' : DIRECTOR;
  const school = info.project.name === 'phone' ? 'nour' : 'sidr';
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'platform', { value: 'Linux', configurable: true });
    Object.defineProperty(window, 'Notification', { value: {
      permission: 'granted',
      async requestPermission() { throw new Error('Permission must wait for the user'); },
    } });
  });
  await page.route('**/inbox/preferences/push/status', async route => {
    const membership = await page.locator(offer).getAttribute('data-push-offer');
    await route.fulfill({ json: { membership, publicKey: 'fixture-key', registered: false,
      command: '00000000-0000-4000-8000-000000000001' } });
  });
  const outbound: string[] = [];
  page.on('request', request => {
    if (request.method() === 'POST' && request.url().includes('/preferences/push')) outbound.push(request.url());
  });
  // The code read is the last one mailed to the address, so sign-ins of parallel specs take turns.
  await withSignInLock(new URL(info.project.use.baseURL!).port, async () => {
    await page.goto('/sign-in');
    await page.fill('#email', email);
    await page.getByRole('button', { name: 'إرسال الرمز' }).click();
    await expect(page).toHaveURL(/\/sign-in\/code\?email=/);
    const [, code] = await mailTo(page.request, email, /\b(\d{6})\b/);
    await page.fill('#code', code);
    try {
      await page.waitForURL(url => !url.pathname.startsWith('/sign-in'), { timeout: 10_000 });
    } catch {
      // Wait for autosubmit if delayed; otherwise submit explicitly.
      if (new URL(page.url()).pathname.startsWith('/sign-in')) {
        await page.locator('form[action="/sign-in/code"] button[type="submit"]').click();
      }
      await page.waitForURL(url => !url.pathname.startsWith('/sign-in'));
    }
  });
  if (new URL(page.url()).pathname === '/choose') {
    await page.goto(`/s/${school}/director/`);
  }
  await expect(page.locator(offer)).toBeVisible();
  expect(outbound).toEqual([]);
});

async function fixture(page: Page) {
  const markup = readFileSync('crates/app/templates/notifications/_web_push_offer.html', 'utf8')
    .replaceAll('{{ shell.push_membership }}', 'fictional-director')
    .replaceAll('{{ shell.push_preferences_href }}', '/fictional/preferences')
    .replaceAll('{{ shell.push_action }}', '/fictional/preferences/push')
    .replaceAll(/{{ shell\.push_offer\.[a-z_]+ }}/g, 'إشعارات المدرسة');
  await page.route('**/fixture/web-push', route => route.fulfill({
    contentType: 'text/html; charset=utf-8',
    body: `<!doctype html><html lang="ar" dir="rtl"><meta name="viewport" content="width=device-width">
      ${markup}<main>الرئيسية</main><script src="/js/inbox-push.js"></script><script src="/js/web-push-offer.js"></script></html>`,
  }));
  await page.route('**/fictional/preferences/push/status', route => route.fulfill({
    json: { membership: 'fictional-director', publicKey: 'fixture-key', registered: false, command: '00000000-0000-4000-8000-000000000001' },
  }));
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'platform', { value: 'Linux', configurable: true });
    Object.defineProperty(window, 'Notification', {
      value: {
        permission: 'default',
        async requestPermission() {
          document.body.dataset.permissionInvoked = 'yes';
          return 'denied';
        },
      },
    });
  });
}

test('first eligible visit waits for Enable before asking the browser', async ({ page }) => {
  await fixture(page);
  await page.goto('/fixture/web-push');
  await expect(page.locator(offer)).toBeVisible();
  expect(await page.locator('body').getAttribute('data-permission-invoked')).toBeNull();
  await page.locator('[data-push-enable]').click();
  await expect(page.locator('body')).toHaveAttribute('data-permission-invoked', 'yes');
  await expect(page.locator(offer)).toBeHidden();
  await page.reload();
  await expect(page.locator(offer)).toBeHidden();
});

test('an already open hidden page offers setup on return and remembers Later', async ({ page }) => {
  await fixture(page);
  await page.addInitScript(() => {
    let visibility = 'hidden';
    Object.defineProperty(document, 'visibilityState', { get: () => visibility });
    window.addEventListener('fixture-resume', () => {
      visibility = 'visible';
      document.dispatchEvent(new Event('visibilitychange'));
    });
  });
  await page.goto('/fixture/web-push');
  await expect(page.locator(offer)).toBeHidden();
  await page.evaluate(() => window.dispatchEvent(new Event('fixture-resume')));
  await expect(page.locator(offer)).toBeVisible();
  await page.locator('[data-push-later]').click();
  await page.reload();
  await page.evaluate(() => window.dispatchEvent(new Event('fixture-resume')));
  await expect(page.locator(offer)).toBeHidden();
  expect(await page.locator('body').getAttribute('data-permission-invoked')).toBeNull();
});
