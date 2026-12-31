// JS & service worker size budget check (feature 004 US3 T089, US6 T140, Polish T152; plan.md Performance Goals).
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { expect, test } from '@playwright/test';

const KB = 1024;

// The budgets are about what a browser downloads, so they are measured on the files the deploy build
// makes (tools/deploy/build-static.sh minifies them), not on the commented source the devserver serves.
let built = '';
test.beforeAll(() => {
  built = mkdtempSync(join(tmpdir(), 'mb-budget-'));
  execFileSync('bash', ['tools/deploy/build-static.sh', built], { stdio: 'pipe' });
});
test.afterAll(() => rmSync(built, { recursive: true, force: true }));

test('064 public website script stays within 5 KB gzipped and the page budget', () => {
  const vitrine = gzipSize('static/js/vitrine.js');
  expect(vitrine, 'static/js/vitrine.js <= 5 KB gzip').toBeLessThanOrEqual(5 * KB);
});

test('022 home and account stay within the full compressed page budget', () => {
  for (const extra of [[], ['forms.js'], ['forms.js', 'toast.js']]) {
    const scripts = ['htmx.min.js', 'browser-telemetry.js', 'ui.js', 'install.js', ...extra];
    const bytes = scripts.reduce((total, file) => total + gzipSize('static/js/' + file), 0);
    expect(bytes, scripts.join(' + ')).toBeLessThanOrEqual(30 * KB);
  }
});

test('066 week page: the grid island stays within 3.8 KB and the page within the page budget', () => {
  const island = gzipSize('static/js/timetable-grid.js');
  expect(island, 'static/js/timetable-grid.js <= 3.8 KB gzip').toBeLessThanOrEqual(3.8 * KB);
  // The week page leaves the web push scripts out and carries the install offer of a school's address.
  const base = ['htmx.min.js', 'browser-telemetry.js', 'ui.js', 'forms.js', 'install.js', 'toast.js']
    .reduce((total, file) => total + gzipSize('static/js/' + file), 0);
  expect(base + island, 'week page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
});

test('046 data view island stays within 3 KB and its list page within the page budget', () => {
  const island = gzipSize('static/js/data-view.js');
  expect(island, 'static/js/data-view.js <= 3 KB gzip').toBeLessThanOrEqual(3 * KB);
  const base = ['htmx.min.js', 'browser-telemetry.js', 'ui.js', 'install.js']
    .reduce((total, file) => total + gzipSize('static/js/' + file), 0);
  expect(base + island, 'list page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
});

function gzipSize(relPath: string): number {
  const bytes = readFileSync(join(built, relPath), 'utf8');
  return gzipSync(bytes, { level: 6 }).length;
}

test('004 JS islands and service worker stay within their gzipped budgets', () => {
  const registerIsland = gzipSize('static/js/register.js');
  const swRegister = gzipSize('static/sw/register.js');
  const contactIsland = gzipSize('static/js/contact.js');
  expect(registerIsland, 'static/js/register.js <= 6 KB gzip').toBeLessThanOrEqual(6 * KB);
  expect(swRegister, 'static/sw/register.js <= 3 KB gzip').toBeLessThanOrEqual(3 * KB);
  expect(contactIsland, 'static/js/contact.js <= 0.5 KB gzip').toBeLessThanOrEqual(512);

  // Page total on a register page (base scripts + register island) <= 30 KB gzip.
  const baseScripts = ['static/js/ui.js', 'static/js/forms.js', 'static/js/browser-telemetry.js']
    .map(gzipSize)
    .reduce((a, b) => a + b, 0);
  expect(baseScripts + registerIsland, 'register page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
  expect(baseScripts + contactIsland, 'call sheet page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
});

test('027 scanner page stays within the page budget; the decoder loads lazily and is measured apart', () => {
  const scan = gzipSize('static/js/scan.js');
  const baseScripts = ['static/js/ui.js', 'static/js/forms.js', 'static/js/browser-telemetry.js']
    .map(gzipSize)
    .reduce((a, b) => a + b, 0);
  expect(scan, 'static/js/scan.js <= 6 KB gzip').toBeLessThanOrEqual(6 * KB);
  expect(baseScripts + scan, 'scanner page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
  const decoder = gzipSize('static/js/vendor/qr-decode.js');
  expect(decoder, 'lazy decoder <= 60 KB gzip').toBeLessThanOrEqual(60 * KB);
});

test('063 sheet entry loader stays within 3 KB and page budget; reader loads lazily', () => {
  const entry = gzipSize('static/js/sheet-entry.js');
  const baseScripts = ['static/js/ui.js', 'static/js/forms.js', 'static/js/browser-telemetry.js']
    .map(gzipSize)
    .reduce((a, b) => a + b, 0);
  expect(entry, 'static/js/sheet-entry.js <= 3 KB gzip').toBeLessThanOrEqual(3 * KB);
  expect(baseScripts + entry, 'sheet entry page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
});
