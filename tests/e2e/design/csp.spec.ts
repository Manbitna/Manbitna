// The Content-Security-Policy of feature 001 T028 holds on every /design page: the response carries
// a per-request nonce, and the browser reports no violation while the page loads, including the
// speculation-rules <script> that uses the nonce (012: the @font-face rules moved to tokens.css,
// so there is no inline <style> any more).
import { test, expect } from '@playwright/test';

const pages = [
  '/design',
  '/design/style',
  '/design/colours',
  '/design/type',
  '/design/space',
  '/design/icons',
  '/design/school',
  ...['actions', 'attendance', 'brand', 'branding', 'choices', 'content', 'date', 'feedback', 'inputs', 'messages', 'navigation'].map(
    (g) => `/design/components/${g}`,
  ),
];

for (const path of pages) {
  test(`${path} loads with no CSP violation`, async ({ page }) => {
    await page.addInitScript(() => {
      (window as unknown as { __csp: string[] }).__csp = [];
      document.addEventListener('securitypolicyviolation', (e) => {
        (window as unknown as { __csp: string[] }).__csp.push(`${e.violatedDirective} ${e.blockedURI} ${e.sourceFile ?? ''}`);
      });
    });
    const consoleCsp: string[] = [];
    page.on('console', (m) => {
      if (m.text().includes('Content Security Policy')) consoleCsp.push(m.text());
    });

    const response = await page.goto(path);
    expect(response?.status()).toBe(200);
    const csp = response?.headers()['content-security-policy'] ?? '';
    const nonce = /'nonce-([^']+)'/.exec(csp)?.[1];
    expect(nonce, 'a nonce in the CSP').toBeTruthy();
    expect(csp).toContain("default-src 'self'");
    expect(csp).toContain("frame-ancestors 'none'");
    expect(response?.headers()['referrer-policy']).toBe('same-origin');
    expect(response?.headers()['x-request-id']).toBeTruthy();
    // The inline block carries that nonce. Browsers blank the attribute in the DOM, so read the
    // markup as served.
    const html = (await response?.text()) ?? '';
    expect(html).not.toContain('<style');
    expect(html).toContain(`<script type="speculationrules" nonce="${nonce}">`);

    await page.waitForLoadState('networkidle');
    const violations = await page.evaluate(() => (window as unknown as { __csp: string[] }).__csp);
    expect(violations, 'securitypolicyviolation events').toEqual([]);
    expect(consoleCsp, 'console CSP errors').toEqual([]);
  });
}
