// JS & service worker size budget check (feature 004 US3 T089, US6 T140, Polish T152; plan.md Performance Goals).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { expect, test } from '@playwright/test';

const KB = 1024;

test('022 home and account stay within the full compressed page budget', () => {
  for (const extra of [[], ['forms.js'], ['forms.js', 'toast.js']]) {
    const scripts = ['htmx.min.js', 'browser-telemetry.js', 'ui.js', 'install.js', ...extra];
    const bytes = scripts.reduce((total, file) => total + gzipSize('static/js/' + file), 0);
    expect(bytes, scripts.join(' + ')).toBeLessThanOrEqual(30 * KB);
  }
});

test('046 data view island stays within 3 KB and its list page within the page budget', () => {
  const island = gzipSize('static/js/data-view.js');
  expect(island, 'static/js/data-view.js <= 3 KB gzip').toBeLessThanOrEqual(3 * KB);
  const base = ['htmx.min.js', 'browser-telemetry.js', 'ui.js', 'install.js']
    .reduce((total, file) => total + gzipSize('static/js/' + file), 0);
  expect(base + island, 'list page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
});

function gzipSize(relPath: string): number {
  // Measure the LF source served by the Linux build even in a Windows checkout.
  const bytes = readFileSync(join(process.cwd(), relPath), 'utf8').replace(/\r\n/g, '\n');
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
    .map((p) => {
      try { return gzipSize(p); } catch { return 0; }
    })
    .reduce((a, b) => a + b, 0);
  expect(baseScripts + registerIsland, 'register page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
  expect(baseScripts + contactIsland, 'call sheet page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
});

test('027 scanner page stays within the page budget; the decoder loads lazily and is measured apart', () => {
  const scan = gzipSize('static/js/scan.js');
  const baseScripts = ['static/js/ui.js', 'static/js/forms.js', 'static/js/browser-telemetry.js']
    .map((p) => {
      try { return gzipSize(p); } catch { return 0; }
    })
    .reduce((a, b) => a + b, 0);
  expect(scan, 'static/js/scan.js <= 6 KB gzip').toBeLessThanOrEqual(6 * KB);
  expect(baseScripts + scan, 'scanner page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
  let decoder = 0;
  try { decoder = gzipSize('static/js/vendor/qr-decode.js'); } catch { /* vendored with T003 */ }
  expect(decoder, 'lazy decoder <= 60 KB gzip').toBeLessThanOrEqual(60 * KB);
});
