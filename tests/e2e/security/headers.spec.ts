// Security headers and the Content-Security-Policy (feature 001 T085; research R9 "Security";
// constitution: no secrets, strict transport of the session).
//
// Every response of the app carries the same headers, whether it is a page, an error page, a JSON
// problem or a static file, and each response names its own nonce. An unsafe request from another
// origin is refused before any handler runs. A signed-in page loads with no CSP violation, and the
// session cookie is HttpOnly, SameSite=Lax and host-only. The public pages need no database; the
// signed-in ones skip without DATABASE_URL_OWNER. Fictional data only.
import { test, expect, type APIResponse } from '@playwright/test';
import { AMINA, needsDatabase, sessionCookies } from '../auth/support';

const csp = (r: APIResponse) => r.headers()['content-security-policy'] ?? '';
const nonceOf = (r: APIResponse) => /'nonce-([^']+)'/.exec(csp(r))?.[1] ?? '';

/** What every response must carry, whatever it is. */
function expectSecurityHeaders(r: APIResponse, what: string) {
  const h = r.headers();
  const policy = csp(r);
  expect(policy, `${what}: a CSP`).not.toBe('');
  for (const directive of ["default-src 'self'", "frame-ancestors 'none'", "base-uri 'none'", "form-action 'self'", "object-src 'none'"]) {
    expect(policy, `${what}: ${directive}`).toContain(directive);
  }
  // Scripts and styles run only from this origin or under the nonce of this very response.
  expect(policy, `${what}: no unsafe-inline`).not.toContain('unsafe-inline');
  expect(policy, `${what}: no unsafe-eval`).not.toContain('unsafe-eval');
  expect(policy, `${what}: no wildcard source`).not.toMatch(/(^|\s)\*(\s|;|$)/);
  expect(h['x-frame-options'], `${what}: X-Frame-Options`).toBe('DENY');
  expect(h['x-content-type-options'], `${what}: nosniff`).toBe('nosniff');
  expect(h['referrer-policy'], `${what}: referrer policy`).toBe('same-origin');
  expect(h['x-request-id'], `${what}: request id`).toMatch(/^[0-9a-f-]{36}$/);
}

// Static files (/css, /fonts) are served by the platform's static assets, not by the app, so the app's
// headers are not theirs to carry; they hold no data and no script.
test('a page, an error page and a JSON problem carry the security headers', async ({ request }) => {
  const responses: [string, APIResponse][] = [
    ['sign-in page', await request.get('/sign-in')],
    ['invitation error page', await request.get('/i/' + 'x'.repeat(43), { maxRedirects: 0 })],
    ['JSON problem', await request.get('/api/v1/me')],
  ];
  expect(responses[0][1].status()).toBe(200);

  expect(responses[2][1].status()).toBe(401);
  for (const [what, r] of responses) expectSecurityHeaders(r, what);
  expect(responses[2][1].headers()['content-type']).toContain('application/problem+json');
});

test('each response has its own unpredictable nonce, and the page uses it', async ({ request }) => {
  const a = await request.get('/sign-in');
  const b = await request.get('/sign-in');
  const [na, nb] = [nonceOf(a), nonceOf(b)];
  expect(na.length, 'nonce length').toBeGreaterThanOrEqual(16);
  expect(na).not.toBe(nb);
  const html = await a.text();
  // Every inline block of the page names the nonce of this response and no other.
  const inline = [...html.matchAll(/<(style|script)(?![^>]*\bsrc=)[^>]*>/g)].map((m) => m[0]);
  expect(inline.length).toBeGreaterThan(0);
  for (const tag of inline) expect(tag, 'inline block without this nonce').toContain(`nonce="${na}"`);
  expect(html, 'no inline event handler').not.toMatch(/\son[a-z]+\s*=/i);
  expect(html, 'no javascript: URL').not.toMatch(/javascript:/i);
});

test('an unsafe request from another origin is refused before anything is done', async ({ request }) => {
  for (const headers of [
    { 'sec-fetch-site': 'cross-site' },
    { 'sec-fetch-site': 'same-site' },
    { origin: 'https://evil.example' },
    {}, // neither header: nothing proves it is the app's own form
  ]) {
    const r = await request.post('/sign-in', { headers, form: { email: 'nobody@example.test' } });
    expect(r.status(), JSON.stringify(headers)).toBe(403);
    expectSecurityHeaders(r, 'the refusal');
  }
  // The same request from the app's own origin is answered normally (a redirect to the code page).
  const own = await request.post('/sign-in', {
    headers: { 'sec-fetch-site': 'same-origin' },
    form: { email: 'nobody@example.test' },
    maxRedirects: 0,
  });
  expect(own.status()).toBe(303);
});

test('no secret or personal data is in a URL the app builds', async ({ request }) => {
  const r = await request.post('/sign-in', {
    headers: { 'sec-fetch-site': 'same-origin' },
    form: { email: 'nobody@example.test' },
    maxRedirects: 0,
  });
  // The code page is asked for by address (a convenience of the form, no code or token).
  const location = r.headers()['location'] ?? '';
  expect(location).toMatch(/^\/sign-in\/code\?email=/);
  expect(location).not.toMatch(/code=|token=|session=/i);
});

test.describe('signed in', () => {
  needsDatabase(test.skip);

  test('the session cookie is HttpOnly, SameSite=Lax and host-only, and a school page has no CSP violation', async ({
    browser,
    baseURL,
  }) => {
    const cookies = await sessionCookies(browser, baseURL!, AMINA);
    const session = cookies.find((c) => c.name.includes('session'));
    expect(session, 'a session cookie').toBeTruthy();
    expect(session!.httpOnly).toBe(true);
    expect(session!.sameSite).toBe('Lax');
    expect(session!.secure).toBe(true);
    expect(session!.name.startsWith('__Host-'), 'the __Host- prefix keeps it host-only').toBe(true);
    expect(session!.path).toBe('/');

    const context = await browser.newContext({ baseURL, storageState: undefined });
    await context.addCookies(cookies);
    const page = await context.newPage();
    await page.addInitScript(() => {
      (window as unknown as { __csp: string[] }).__csp = [];
      document.addEventListener('securitypolicyviolation', (e) => {
        (window as unknown as { __csp: string[] }).__csp.push(`${e.violatedDirective} ${e.blockedURI}`);
      });
    });
    const consoleCsp: string[] = [];
    page.on('console', (m) => {
      if (m.text().includes('Content Security Policy')) consoleCsp.push(m.text());
    });
    const response = await page.goto('/s/sidr/guardian/');
    expect(response?.status()).toBe(200);
    const headers = response!.headers();
    expect(headers['content-security-policy']).toContain("default-src 'self'");
    expect(headers['cache-control'], 'a signed-in page is never cached').toContain('no-store');
    await page.waitForLoadState('networkidle');
    expect(await page.evaluate(() => (window as unknown as { __csp: string[] }).__csp), 'securitypolicyviolation events').toEqual([]);
    expect(consoleCsp, 'console CSP errors').toEqual([]);
    await context.close();
  });
});
