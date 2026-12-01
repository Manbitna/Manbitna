// JS & service worker size budget check (feature 004 US3 T089, US6 T140, Polish T152; plan.md Performance Goals).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { expect, test } from '@playwright/test';

const KB = 1024;

function gzipSize(relPath: string): number {
  const bytes = readFileSync(join(process.cwd(), relPath));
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
  const baseScripts = ['static/js/ui.js', 'static/js/forms.js']
    .map((p) => {
      try { return gzipSize(p); } catch { return 0; }
    })
    .reduce((a, b) => a + b, 0);
  expect(baseScripts + registerIsland, 'register page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
  expect(baseScripts + contactIsland, 'absent list page total JS <= 30 KB gzip').toBeLessThanOrEqual(30 * KB);
});
