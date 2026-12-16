// Printable document #32 in print media (009 T078, T079, FR-029, SC-008, quickstart D14).
//
// Behaviour and measurements only: the page is emulated as print on a device that is in dark mode,
// so the checks prove that light tokens are forced, the page sizes are A4 and A5, text is at least
// 9 pt, lines at least 0.5 pt, digits follow the school, and nothing interactive is printed.
import { test, expect, type Page } from '@playwright/test';
import { combos, open, noHorizontalOverflow } from './components-matrix';
import { light, rgb } from './catalog';

const PT = 96 / 72; // CSS px per point
const SIDR = '/design/components/document?palette=sidr';
const NOUR = '/design/components/document?palette=nour';

async function printed(page: Page, url: string) {
  const response = await page.goto(url);
  expect(response?.status()).toBe(200);
  await page.evaluate(() => document.fonts.ready);
  // The device is dark; print must still come out light.
  await page.emulateMedia({ media: 'print', colorScheme: 'dark' });
  // print.css is linked with media="print", so the browser fetches it at low priority; a real print
  // waits for it, but page.pdf() may not. Wait until its rules are in, then for any print faces.
  await page.waitForFunction(() =>
    Array.from(document.styleSheets).some((s) => {
      try {
        return !!s.href && s.href.endsWith('/css/print.css') && s.cssRules.length > 0;
      } catch {
        return false;
      }
    }),
  );
  await page.evaluate(() => document.fonts.ready);
}

for (const c of combos) {
  test(`document screen preview ${c.style} ${c.theme} ${c.palette}`, async ({ page }) => {
    await open(page, 'document', c);
    await noHorizontalOverflow(page);
    await expect(page).toHaveScreenshot(`document-${c.style}-${c.theme}-${c.palette}.png`, { fullPage: true });
  });
}

test('a Sidr receipt prints in light tokens in the school identity and the style\'s face', async ({ page }) => {
  await printed(page, SIDR + '&theme=dark');
  const doc = page.locator('#receipt-sidr .doc');
  const look = await page.evaluate(() => {
    const css = (el: Element, p: string) => getComputedStyle(el).getPropertyValue(p).trim();
    const d = document.querySelector('#receipt-sidr .doc')!;
    return {
      scheme: css(document.documentElement, 'color-scheme'),
      bg: css(document.documentElement, '--mb-bg').toUpperCase(),
      fg: css(document.documentElement, '--mb-fg').toUpperCase(),
      main: css(document.documentElement, '--mb-main').toUpperCase(),
      docColour: getComputedStyle(d).color,
      docBg: getComputedStyle(d).backgroundColor,
      book: getComputedStyle(d.querySelector('.mark-book')!).fill,
      font: getComputedStyle(d).fontFamily,
    };
  });
  // White paper and ink text in print, and the palette's light main, whatever the device's mode.
  expect(look.scheme).toBe('light');
  expect(look.bg).toBe('#FFFFFF');
  expect(look.fg).toBe('#121417');
  expect(look.main).toBe(light('sidr').main.toUpperCase()); // sidr light main, not its dark value
  expect(look.docColour).toBe('rgb(18, 20, 23)');
  expect(look.docBg).toBe('rgb(255, 255, 255)');
  expect(look.book).toBe(rgb(light('sidr').main));
  expect(look.font).toContain('IBM Plex Sans Arabic');
  await expect(doc.locator('.doc-school-name')).toHaveText('مدرسة السدر');
  await expect(doc.locator('.doc-school svg.mark')).toHaveCount(1);
});

test('a Nour receipt prints in the Nour palette, still light', async ({ page }) => {
  await printed(page, NOUR + '&theme=dark');
  const look = await page.evaluate(() => {
    const d = document.querySelector('#receipt-nour .doc')!;
    return {
      main: getComputedStyle(document.documentElement).getPropertyValue('--mb-main').trim().toUpperCase(),
      bg: getComputedStyle(d).backgroundColor,
      font: getComputedStyle(d).fontFamily,
    };
  });
  expect(look.main).toBe(light('nour').main.toUpperCase());
  expect(look.bg).toBe('rgb(255, 255, 255)');
  expect(look.font).toContain('IBM Plex Sans Arabic');
});

test('the school identity sits at the top start and the title and number at the top end', async ({ page }) => {
  await printed(page, SIDR);
  for (const id of ['#receipt-sidr', '#receipt-nour']) {
    const boxes = await page.evaluate((root) => {
      const d = document.querySelector(`${root} .doc`)!;
      const r = (s: string) => d.querySelector(s)!.getBoundingClientRect();
      const doc = d.getBoundingClientRect();
      return {
        dir: getComputedStyle(d).direction,
        school: r('.doc-school'),
        id: r('.doc-id'),
        details: r('.doc-details'),
        top: doc.top,
      };
    }, id);
    expect(boxes.dir).toBe('rtl');
    // Start is the right edge in Arabic.
    expect(boxes.school.right).toBeGreaterThan(boxes.id.right);
    expect(boxes.school.left).toBeGreaterThan(boxes.id.left);
    // Both are in the header, above the details.
    expect(boxes.school.bottom).toBeLessThanOrEqual(boxes.details.top + 1);
    expect(boxes.id.bottom).toBeLessThanOrEqual(boxes.details.top + 1);
  }
});

test('digits follow the school: Western for Sidr, Arabic-Indic for Nour', async ({ page }) => {
  await printed(page, SIDR);
  const sidr = await page.locator('#receipt-sidr .doc').innerText();
  const nour = await page.locator('#receipt-nour .doc').innerText();
  expect(sidr).toMatch(/[0-9]/);
  expect(sidr).not.toMatch(/[٠-٩]/);
  expect(nour).toMatch(/[٠-٩]/);
  expect(nour).not.toMatch(/[0-9]/);
  await expect(page.locator('#receipt-sidr .doc-number')).toContainText('R-2026-000142');
  await expect(page.locator('#receipt-nour .doc-number')).toContainText('٢٠٢٦');
});

test('numbers and references are LTR isolates tabular in width', async ({ page }) => {
  await printed(page, SIDR);
  const out = await page.evaluate(() => {
    const info = (root: string) => {
      const d = document.querySelector(`${root} .doc`)!;
      const isos = Array.from(d.querySelectorAll('bdi.ltr')).map((b) => {
        const s = getComputedStyle(b);
        return { dir: s.direction, bidi: s.unicodeBidi, text: b.textContent ?? '' };
      });
      return { isos, numeric: getComputedStyle(d).fontVariantNumeric };
    };
    return { sidr: info('#receipt-sidr'), nour: info('#receipt-nour') };
  });
  for (const doc of [out.sidr, out.nour]) {
    expect(doc.numeric).toContain('tabular-nums');
    // the number, two row amounts, two totals, the phone and the email.
    expect(doc.isos.length).toBeGreaterThanOrEqual(7);
    for (const i of doc.isos) {
      expect(i.dir).toBe('ltr');
      expect(i.bidi).toBe('isolate');
    }
  }
  // The LRM rule of crates/arabic: Arabic-Indic digit groups followed by a separator carry U+200E.
  const nourTexts = out.nour.isos.map((i) => i.text);
  expect(nourTexts.some((t) => /[٠-٩]‎[\s-]/.test(t))).toBe(true);
  // Western digits are unaffected.
  expect(out.sidr.isos.every((i) => !i.text.includes('‎'))).toBe(true);
});

test('Arabic-Indic digit groups of a phone number read in order, left to right', async ({ page }) => {
  await printed(page, SIDR);
  const xs = await page.evaluate(() => {
    const bdi = Array.from(document.querySelectorAll('#receipt-nour .doc-contact bdi.ltr')).find((b) =>
      /٢١٣/.test(b.textContent ?? ''),
    )!;
    const node = bdi.firstChild as Text;
    const x = (needle: string) => {
      const i = node.data.indexOf(needle);
      const range = document.createRange();
      range.setStart(node, i);
      range.setEnd(node, i + needle.length);
      return range.getBoundingClientRect().left;
    };
    return ['٢١٣', '٥٥٥', '٠٤', '٠٥', '٠٦'].map(x);
  });
  for (let i = 1; i < xs.length; i++) expect(xs[i]).toBeGreaterThan(xs[i - 1]);
});

test('the reprint mark appears on a reprint and only there', async ({ page }) => {
  await printed(page, SIDR);
  await expect(page.locator('#receipt-nour .doc-reprint')).toHaveText('نسخة');
  await expect(page.locator('#receipt-sidr .doc-reprint')).toHaveCount(0);
  // The mark is a word in a frame (survives a black-and-white printer), not a colour.
  const border = await page.locator('#receipt-nour .doc-reprint').evaluate((el) => {
    const s = getComputedStyle(el);
    return { style: s.borderBlockEndStyle, width: parseFloat(s.borderBlockEndWidth) };
  });
  expect(border.style).toBe('solid');
  expect(border.width).toBeGreaterThanOrEqual(0.5 * PT);
});

test('no text is under 9 pt and no line is under 0.5 pt', async ({ page }) => {
  await printed(page, SIDR);
  const found = await page.evaluate(() => {
    const small: string[] = [];
    const thin: string[] = [];
    for (const d of Array.from(document.querySelectorAll('.doc'))) {
      for (const el of [d, ...Array.from(d.querySelectorAll('*'))]) {
        const s = getComputedStyle(el);
        const label = `${el.tagName.toLowerCase()}.${el.getAttribute('class') ?? ''}`;
        const hasText = Array.from(el.childNodes).some((n) => n.nodeType === 3 && (n.textContent ?? '').trim());
        if (hasText && parseFloat(s.fontSize) < 12 - 0.01) small.push(`${label} ${s.fontSize}`);
        for (const side of ['Top', 'Bottom', 'Left', 'Right'] as const) {
          const w = parseFloat(s.getPropertyValue(`border-${side.toLowerCase()}-width`));
          const st = s.getPropertyValue(`border-${side.toLowerCase()}-style`);
          if (st !== 'none' && st !== 'hidden' && w > 0 && w < 0.5 * (96 / 72) - 0.01) thin.push(`${label} ${side} ${w}`);
        }
      }
    }
    return { small, thin };
  });
  expect(found.small, 'text under 9 pt (12 px)').toEqual([]);
  expect(found.thin, 'borders under 0.5 pt').toEqual([]);
});

test('nothing interactive prints: no controls, no navigation, no links', async ({ page }) => {
  await printed(page, SIDR);
  const visible = await page.evaluate(() =>
    Array.from(
      document.querySelectorAll<HTMLElement>(
        'button, input, select, textarea, a[href], nav, [role=button], [role=tab], [tabindex]:not([tabindex="-1"])',
      ),
    )
      .filter((el) => el.checkVisibility({ checkVisibilityCSS: true }))
      .map((el) => `${el.tagName.toLowerCase()}.${el.getAttribute('class') ?? ''}`),
  );
  expect(visible).toEqual([]);
  // The reference chrome and the explanatory text are not printed either: only the documents.
  const printedText = await page.evaluate(() => document.body.innerText);
  expect(printedText).not.toContain('الفهرس');
  expect(printedText).not.toContain('اللوحة اللونية');
});

test('the pages are A4 then A5 with 15 mm margins', async ({ page }) => {
  await printed(page, SIDR);
  const rules = await page.evaluate(() => {
    const out: { name: string; size: string; margin: string }[] = [];
    for (const sheet of Array.from(document.styleSheets)) {
      let list: CSSRuleList;
      try {
        list = sheet.cssRules;
      } catch {
        continue;
      }
      for (const r of Array.from(list)) {
        if (r instanceof CSSPageRule) {
          out.push({
            name: r.selectorText,
            size: r.style.getPropertyValue('size').trim().toLowerCase(),
            margin: r.style.getPropertyValue('margin').trim(),
          });
        }
      }
    }
    return out;
  });
  const byName = Object.fromEntries(rules.map((r) => [r.name || 'default', r]));
  expect(byName['default'].size).toBe('a4');
  expect(byName['a4'].size).toBe('a4');
  expect(byName['a5'].size).toBe('a5');
  expect(byName['receipts'].size).toBe('a4');
  for (const name of ['default', 'a4', 'a5']) expect(byName[name].margin).toBe('15mm');
  expect(byName['receipts'].margin).toBe('10mm');

  // The browser agrees: the PDF has an A4 page and then an A5 page. MediaBox is in points.
  const pdf = (await page.pdf({ preferCSSPageSize: true, printBackground: true })).toString('latin1');
  const boxes = [...pdf.matchAll(/\/MediaBox\s*\[\s*0\s+0\s+([\d.]+)\s+([\d.]+)\s*\]/g)].map((m) => [
    Math.round(parseFloat(m[1])),
    Math.round(parseFloat(m[2])),
  ]);
  expect(boxes).toEqual([
    [595, 842],
    [420, 595],
  ]);
});
