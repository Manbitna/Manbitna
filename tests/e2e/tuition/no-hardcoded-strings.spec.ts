// Feature 006 (T037; constitution I): the finance and statement templates hold no user-facing text,
// and every message they name exists in the three languages.
import { readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { expect, test } from '@playwright/test';

const ROOT = resolve(__dirname, '../../..');
const TEMPLATES = join(ROOT, 'crates/app/templates');
const files = [
  ...readdirSync(join(TEMPLATES, 'finance')).map((f) => `finance/${f}`),
  'family/statement.html',
  'components/receipt.html',
];

test('no user-facing string is hard-coded in the tuition templates', () => {
  expect(files.length).toBeGreaterThan(8);
  const locales = ['ar', 'fr', 'en'].map((lang) => [lang, readFileSync(join(ROOT, 'locales', `${lang}.ftl`), 'utf8')]);
  const violations: string[] = [];
  for (const file of files) {
    const source = readFileSync(join(TEMPLATES, file), 'utf8').replace(/\{#[\s\S]*?#\}/g, '').replace(/<!--[\s\S]*?-->/g, '');
    const html = source.replace(/\{\{[\s\S]*?\}\}/g, ' ').replace(/\{%[\s\S]*?%\}/g, ' ');
    if (/[؀-ۿ]/.test(source)) violations.push(`${file}: literal Arabic`);
    for (const m of html.matchAll(/>([^<]+)</g)) {
      if (/[a-zA-Z]/.test(m[1].trim())) violations.push(`${file}: text ${JSON.stringify(m[1].trim())}`);
    }
    for (const m of html.matchAll(/\b(aria-label|placeholder|title|alt)="([^"]*)"/g)) {
      if (/[a-zA-Z]/.test(m[2])) violations.push(`${file}: ${m[1]}=${JSON.stringify(m[2])}`);
    }
    for (const m of source.matchAll(/\btr\.t(?:_args)?\(\s*"([a-z][a-z0-9-]*)"/g)) {
      for (const [lang, text] of locales) {
        if (!new RegExp(`^${m[1]}\\s*=`, 'm').test(text)) violations.push(`${file}: ${m[1]} missing in ${lang}`);
      }
    }
  }
  expect(violations, violations.join('\n')).toEqual([]);
});
