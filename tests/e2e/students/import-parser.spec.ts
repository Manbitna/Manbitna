// The import island's parsers against the shared fixtures (feature 002 T072; research R10, R15).
//
// Every file of tools/seed/fixtures/roster-sample* is fed through static/js/import.js in the browser and
// must yield the canonical rows of roster-sample.canonical.json: the same header, the same suggested
// mapping and the same rows. The Kotlin parsers of the Android app are tested against the same files
// (android/.../imports/CanonicalRowsParityTest.kt). Fictional data only.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test, expect, type Cookie, type Page } from '@playwright/test';
import { needsDatabase, sessionCookies } from '../auth/support';

needsDatabase(test.skip);

const FIXTURES = join(__dirname, '../../../tools/seed/fixtures');
const canonical = JSON.parse(readFileSync(join(FIXTURES, 'roster-sample.canonical.json'), 'utf8'));
const FILES = ['roster-sample.csv', 'roster-sample-semicolon.csv', 'roster-sample-windows-1256.csv', 'roster-sample.xlsx'];

let cookies: Cookie[] = [];

test.beforeAll(async ({ browser, baseURL }) => {
  cookies = await sessionCookies(browser, baseURL!, 'director@sidr.example.test');
});

/** A page that has loaded the island (the import start page). */
async function island(page: Page) {
  await page.context().addCookies(cookies);
  await page.goto('/s/sidr/director/students/import');
  await page.waitForFunction(() => !!(window as unknown as { mbImport?: unknown }).mbImport);
}

type Parsed = { format: string; header: string[]; mapping: Record<string, string>; rows: unknown[] };

async function parse(page: Page, name: string, bytes: Buffer): Promise<Parsed> {
  return page.evaluate(
    async ([fileName, b64]) => {
      const api = (window as unknown as { mbImport: { readFile(f: File): Promise<{ format: string; header: string[]; rows: { n: number; c: string[] }[] }>; suggest(h: string[]): Record<string, string>; toRows(r: unknown, m: Record<string, string>): unknown[] } }).mbImport;
      const data = await api.readFile(new File([Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))], fileName));
      const mapping = api.suggest(data.header);
      return { format: data.format, header: data.header, mapping, rows: api.toRows(data.rows, mapping) };
    },
    [name, bytes.toString('base64')] as const,
  );
}

for (const file of FILES) {
  test(`${file} yields the canonical rows`, async ({ page }) => {
    await island(page);
    const got = await parse(page, file, readFileSync(join(FIXTURES, file)));
    expect(got.format).toBe(file.endsWith('.xlsx') ? 'xlsx' : 'csv');
    expect(got.header).toEqual(canonical.header);
    expect(got.mapping).toEqual(canonical.mapping);
    expect(got.rows).toEqual(canonical.rows);
  });
}

test('the canonical sample holds what the preview is meant to flag', () => {
  // 12 rows; the same student twice, a guardian shared by two rows, an invalid and an ambiguous date.
  expect(canonical.rows).toHaveLength(12);
  const dobs = canonical.rows.map((r: { student: { date_of_birth: string } }) => r.student.date_of_birth);
  expect(dobs).toContain('31/02/2014');
  expect(dobs).toContain('04/05/2015');
  const phones = canonical.rows.flatMap((r: { guardians: { phone?: string }[] }) => r.guardians.map((g) => g.phone));
  expect(phones.filter((p: string) => p === '+213555800001')).toHaveLength(2);
});

test('CSV details: a quoted delimiter and newline, a tab, a BOM, blank lines and row numbers', async ({ page }) => {
  await island(page);
  const csv = '﻿name\tdob\tsex\r\n"Ali, the \"\"first\"\"\nline"\t2014-01-02\tmale\r\n\r\nSami\t2015-03-04\tmale\r\n';
  const got = await parse(page, 'tab.csv', Buffer.from(csv, 'utf8'));
  expect(got.header).toEqual(['name', 'dob', 'sex']);
  expect(got.mapping).toEqual({ '0': 's.name_latin', '1': 's.date_of_birth', '2': 's.sex' });
  expect(got.rows).toEqual([
    { row_no: 2, student: { name_latin: 'Ali, the "first"\nline', date_of_birth: '2014-01-02', sex: 'male' }, guardians: [] },
    { row_no: 4, student: { name_latin: 'Sami', date_of_birth: '2015-03-04', sex: 'male' }, guardians: [] },
  ]);
});

test('headers in French and English are matched, each field once, and guardian slots by number', async ({ page }) => {
  await island(page);
  const csv = "Nom de l'élève,Date de naissance,Sexe,Matricule,Téléphone du père,Parent 2 name,Phone 2,Email\n";
  const got = await parse(page, 'fr.csv', Buffer.from(csv + 'x,y,z,1,2,3,4,5\n', 'utf8'));
  expect(got.mapping).toEqual({
    '0': 's.name_latin',
    '1': 's.date_of_birth',
    '2': 's.sex',
    '3': 's.school_number',
    '4': 'g1.phone',
    '5': 'g2.name_latin',
    '6': 'g2.phone',
    '7': 'g1.email',
  });
});

test('an unreadable file is refused and an empty one too', async ({ page }) => {
  await island(page);
  for (const bytes of [Buffer.alloc(0), Buffer.from('PK\u0003\u0004 not really a zip', 'latin1')]) {
    const failed = await page.evaluate(async (b64) => {
      const api = (window as unknown as { mbImport: { readFile(f: File): Promise<unknown> } }).mbImport;
      try {
        await api.readFile(new File([Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))], 'bad.xlsx'));
        return false;
      } catch {
        return true;
      }
    }, bytes.toString('base64'));
    expect(failed).toBe(true);
  }
});
