// JS budget for feature 002 (T118; plan.md "Technology constraints"; quickstart V21):
// `static/js/import.js` is at most 6 KB compressed (gzip level 6) beside htmx, and is loaded on
// the import pages only, never on the directory, enrolment, record, guardian or duplicate pages.
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { gzipSync } from 'node:zlib';
import { test, expect, type Cookie, type Page } from '@playwright/test';
import { needsDatabase, sessionCookies } from '../auth/support';

const ROOT = resolve(__dirname, '../../..');
const IMPORT_JS = join(ROOT, 'static/js/import.js');
const MAX_IMPORT_JS_GZIP = 6 * 1024;
const MAX_PAGE_JS_GZIP = 30 * 1024;
const rows = (page: Page) => page.locator('#dv-students tbody tr:visible');

function walkHtml(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) out.push(...walkHtml(full));
    else if (name.endsWith('.html')) out.push(full);
  }
  return out;
}

test('static/js/import.js is at most 6 KB compressed and referenced only by the import templates', () => {
  const raw = readFileSync(IMPORT_JS);
  const gz = gzipSync(raw, { level: 6 }).length;
  expect(gz, `import.js gzip size ${gz} B exceeds ${MAX_IMPORT_JS_GZIP} B`).toBeLessThanOrEqual(MAX_IMPORT_JS_GZIP);

  // Confirm total page JS on the import page (htmx + app layout scripts + import.js) stays within 30 KB gzip.
  const pageScripts = ['static/js/htmx.min.js', 'static/js/ui.js', 'static/js/forms.js', 'static/js/import.js'];
  // As deployed: tools/deploy/build-static.sh minifies every script but the vendored *.min.js (032).
  const shipped = (rel: string) => rel.endsWith('.min.js')
    ? readFileSync(join(ROOT, rel))
    : execFileSync('npx', ['--yes', 'esbuild@0.28.2', join(ROOT, rel), '--minify', '--target=es2022', '--log-level=warning']);
  const totalGz = pageScripts.reduce((sum, rel) => sum + gzipSync(shipped(rel), { level: 6 }).length, 0);
  expect(totalGz, `import page total JS ${totalGz} B exceeds ${MAX_PAGE_JS_GZIP} B`).toBeLessThanOrEqual(MAX_PAGE_JS_GZIP);

  // Only the two import templates may reference `/js/import.js`.
  const templatesDir = join(ROOT, 'crates/app/templates');
  const refs = walkHtml(templatesDir)
    .filter((f) => readFileSync(f, 'utf8').includes('/js/import.js'))
    .map((f) => f.slice(templatesDir.length + 1).replace(/\\/g, '/'))
    .sort();
  expect(refs).toEqual(['students/import_batch.html', 'students/import_index.html']);
});

test.describe('runtime script loading', () => {
  needsDatabase(test.skip);

  const SIDR_DESK = 'desk@sidr.example.test';
  const BASE = '/s/sidr/administrator';
  let desk: Cookie[] = [];

  test.beforeAll(async ({ browser, baseURL }) => {
    desk = await sessionCookies(browser, baseURL!, SIDR_DESK);
  });

  test('import.js loads on the import page beside htmx and on no other 002 page', async ({ page }) => {
    await page.context().addCookies(desk);

    // 1. Import page loads both htmx.min.js and import.js.
    const importRequests: string[] = [];
    page.on('request', (req) => {
      if (req.url().includes('/js/')) importRequests.push(new URL(req.url()).pathname);
    });
    await page.goto(`${BASE}/students/import`);
    await expect(page.locator('script[src="/js/import.js"]')).toHaveCount(1);
    await expect(page.locator('script[src="/js/htmx.min.js"]')).toHaveCount(1);
    expect(importRequests).toContain('/js/import.js');
    expect(importRequests).toContain('/js/htmx.min.js');

    // 2. Directory, enrolment, student record, guardians and duplicates never load import.js.
    for (const path of [`${BASE}/students`, `${BASE}/students/new`, `${BASE}/guardians`, `${BASE}/students/duplicates`]) {
      importRequests.length = 0;
      await page.goto(path);
      await expect(page.locator('script[src*="import.js"]'), `${path} must not include import.js`).toHaveCount(0);
      expect(importRequests, `${path} must not fetch import.js`).not.toContain('/js/import.js');
    }

    // 3. A student record page never loads import.js either.
    importRequests.length = 0;
    await page.goto(`${BASE}/students`);
    const firstHref = await rows(page).first().locator('a').first().getAttribute('href');
    expect(firstHref).toBeTruthy();
    await page.goto(firstHref!);
    await expect(page.locator('script[src*="import.js"]')).toHaveCount(0);
    expect(importRequests).not.toContain('/js/import.js');
  });
});
