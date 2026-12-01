// No hard-coded user-facing strings in 002 templates & Fluent key completeness (T119; constitution I).
//
// Scans every Askama template under `crates/app/templates/students/`:
// - no literal visible text node outside Askama expressions/comments;
// - no literal user-facing HTML attribute (`aria-label`, `placeholder`, `title`, `alt`);
// - no literal Arabic string inside template code;
// - every `tr.t("…")` / `tr.t_args("…")` key referenced in those templates exists in ar, fr and en.
import { readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { test, expect } from '@playwright/test';

const ROOT = resolve(__dirname, '../../..');
const TEMPLATES_DIR = join(ROOT, 'crates/app/templates/students');
const LOCALES_DIR = join(ROOT, 'locales');

function localeKeys(lang: string): Set<string> {
  const src = readFileSync(join(LOCALES_DIR, `${lang}.ftl`), 'utf8');
  const keys = new Set<string>();
  for (const line of src.split(/\r?\n/)) {
    const m = /^([a-z][a-z0-9-]*)\s*=/.exec(line);
    if (m) keys.add(m[1]);
  }
  return keys;
}

test('no user-facing string is hard-coded in crates/app/templates/students/', () => {
  const files = readdirSync(TEMPLATES_DIR)
    .filter((f) => f.endsWith('.html'))
    .sort();
  expect(files.length).toBeGreaterThan(20);

  const violations: string[] = [];
  for (const file of files) {
    const text = readFileSync(join(TEMPLATES_DIR, file), 'utf8');
    // Strip Askama comments {# ... #} and HTML comments <!-- ... -->.
    const noComments = text.replace(/\{#[\s\S]*?#\}/g, '').replace(/<!--[\s\S]*?-->/g, '');

    // No literal Arabic string inside Askama expressions or markup.
    for (const m of noComments.matchAll(/"([^"]*[\u0600-\u06FF][^"]*)"/g)) {
      violations.push(`${file}: literal Arabic string ${m[0]}`);
    }

    // Strip Askama expressions {{ ... }} and tags {% ... %} to inspect raw HTML text and attributes.
    const htmlOnly = noComments.replace(/\{\{[\s\S]*?\}\}/g, ' ').replace(/\{%[\s\S]*?%\}/g, ' ');
    for (const m of htmlOnly.matchAll(/>([^<]+)</g)) {
      const visible = m[1].trim();
      if (/[\u0600-\u06FFa-zA-Z]/.test(visible)) {
        violations.push(`${file}: literal HTML text ${JSON.stringify(visible)}`);
      }
    }
    for (const m of htmlOnly.matchAll(/\b(aria-label|placeholder|title|alt)="([^"]*)"/g)) {
      const val = m[2].trim();
      if (/[\u0600-\u06FFa-zA-Z]/.test(val)) {
        violations.push(`${file}: literal ${m[1]}=${JSON.stringify(val)}`);
      }
    }
  }
  expect(violations, violations.join('\n')).toEqual([]);
});

test('every Fluent key referenced in students templates and every students-/guardians-/import- key exists in ar, fr and en', () => {
  const ar = localeKeys('ar');
  const fr = localeKeys('fr');
  const en = localeKeys('en');

  // Every students-*, guardians-* and import-* key in any locale exists in all three.
  const prefixes = ['students-', 'guardians-', 'import-'];
  for (const prefix of prefixes) {
    const arGroup = [...ar].filter((k) => k.startsWith(prefix));
    expect(arGroup.length, `expected ${prefix}* keys in ar.ftl`).toBeGreaterThan(0);
    for (const key of arGroup) {
      expect(fr.has(key), `fr.ftl missing ${key}`).toBe(true);
      expect(en.has(key), `en.ftl missing ${key}`).toBe(true);
    }
    for (const [lang, set] of [['fr', fr], ['en', en]] as const) {
      for (const key of set) {
        if (key.startsWith(prefix)) {
          expect(ar.has(key), `${lang}.ftl has ${key} missing from ar.ftl`).toBe(true);
        }
      }
    }
  }

  // Every tr.t("...") / tr.t_args("...") call in students templates resolves in all three locales.
  const files = readdirSync(TEMPLATES_DIR).filter((f) => f.endsWith('.html'));
  const missing: string[] = [];
  for (const file of files) {
    const text = readFileSync(join(TEMPLATES_DIR, file), 'utf8').replace(/\{#[\s\S]*?#\}/g, '');
    for (const m of text.matchAll(/\btr\.t(?:_args)?\(\s*"([a-z][a-z0-9-]*)"/g)) {
      const key = m[1];
      if (!ar.has(key) || !fr.has(key) || !en.has(key)) {
        missing.push(`${file}: missing Fluent key "${key}"`);
      }
    }
  }
  expect(missing, missing.join('\n')).toEqual([]);
});
