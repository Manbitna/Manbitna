// Colour is never the only carrier of a status (009 T067, FR-013, quickstart D10).
//
// A CSS greyscale filter is put on the page, as a colour-blind reader or a black-and-white screen
// would see it. Each status must keep its shape icon and its word, the shapes must differ from each
// other (compared by their rendered pixels, not only by their symbol names), and a marked segment
// of the attendance control must look different from an unmarked one without any colour.
import { test, expect, type Locator, type Page } from '@playwright/test';

// The greyscale filter is injected as a style tag, which the page's CSP blocks; this spec only
// inspects rendering, so it bypasses the CSP.
test.use({ bypassCSP: true });
import { combos, open } from './components-matrix';

async function greyscale(page: Page, group: string, c: (typeof combos)[number]) {
  await open(page, group, c);
  await page.addStyleTag({ content: 'html { filter: grayscale(1) !important; }' });
  expect(await page.evaluate(() => getComputedStyle(document.documentElement).filter)).toBe('grayscale(1)');
}

/** Pixel fingerprints of the given elements, so two shapes can be proven different. */
async function pictures(locators: Locator[]): Promise<string[]> {
  const out: string[] = [];
  for (const l of locators) out.push((await l.screenshot()).toString('base64'));
  return out;
}

const allDistinct = (xs: string[]) => new Set(xs).size === xs.length;

for (const c of combos) {
  const name = `${c.typeface} ${c.theme} ${c.palette}`;

  test(`status chips keep a shape and a word in greyscale: ${name}`, async ({ page }) => {
    await greyscale(page, 'content', c);
    const chips = page.locator('[data-demo="chips"] .chip');
    await expect(chips).toHaveCount(7);

    const info = await chips.evaluateAll((els) =>
      els.map((el) => ({
        kind: el.getAttribute('data-kind') ?? '',
        word: (el.querySelector('span')?.textContent ?? '').trim(),
        icon: el.querySelector('svg use')?.getAttribute('href') ?? '',
      })),
    );
    for (const chip of info) expect(chip.word.length, `${chip.kind} has a word`).toBeGreaterThan(0);

    // The five attendance statuses each have an icon, and the icons are five different shapes.
    const statuses = info.filter((i) => ['present', 'absent', 'late', 'excused', 'unmarked'].includes(i.kind));
    expect(statuses).toHaveLength(5);
    for (const s of statuses) expect(s.icon, `${s.kind} has a shape`).toMatch(/^#i-/);
    expect(new Set(statuses.map((s) => s.icon)).size).toBe(5);
    // Their words differ too, so a reader without the shape still tells them apart.
    expect(new Set(statuses.map((s) => s.word)).size).toBe(5);

    // Rendered, the shape icons are all different pictures.
    const icons = chips.locator('svg.chip-icon');
    await expect(icons).toHaveCount(5);
    const shapes = await pictures(await icons.all());
    expect(allDistinct(shapes), 'the five chip shapes look different').toBe(true);

    // Workflow words (neutral) carry only a word.
    for (const n of info.filter((i) => i.kind === 'neutral')) expect(n.icon).toBe('');
  });

  test(`attendance control keeps shape and word per status in greyscale: ${name}`, async ({ page }) => {
    await greyscale(page, 'attendance', c);
    const rows = page.locator('.att');

    // Every segment of every row shows a shape and a word.
    for (const row of await rows.all()) {
      const segs = row.locator('.att-seg');
      await expect(segs).toHaveCount(4);
      const kinds = await segs.evaluateAll((els) =>
        els.map((el) => ({
          icon: el.querySelector('svg use')?.getAttribute('href') ?? '',
          word: (el.querySelector('.att-word')?.textContent ?? '').trim(),
        })),
      );
      for (const k of kinds) {
        expect(k.icon).toMatch(/^#i-/);
        expect(k.word.length).toBeGreaterThan(0);
      }
      expect(new Set(kinds.map((k) => k.icon)).size, 'four different shapes per row').toBe(4);
      expect(new Set(kinds.map((k) => k.word)).size, 'four different words per row').toBe(4);
    }

    // The leading indicator shows the current mark by shape: unmarked, present, absent, late, excused.
    const shown = await rows.evaluateAll((els) =>
      els.slice(0, 5).map((el) => {
        const visible = Array.from(el.querySelectorAll<SVGElement>('.att-ind svg')).filter(
          (s) => getComputedStyle(s).display !== 'none',
        );
        return visible.map((s) => s.getAttribute('class')?.split(' ').find((k) => k.startsWith('att-ind-')) ?? '');
      }),
    );
    expect(shown).toEqual([
      ['att-ind-unmarked'],
      ['att-ind-present'],
      ['att-ind-absent'],
      ['att-ind-late'],
      ['att-ind-excused'],
    ]);
    const indicators = await pictures(
      await Promise.all([0, 1, 2, 3, 4].map(async (i) => rows.nth(i).locator('.att-ind'))),
    );
    expect(allDistinct(indicators), 'the five indicator shapes look different').toBe(true);

    // A marked segment looks different from the same segment unmarked (row 0 is unmarked, row 1
    // is marked present): the difference is not only a hue.
    const marked = rows.nth(1).locator('.att-seg[data-status="present"]');
    const plain = rows.nth(0).locator('.att-seg[data-status="present"]');
    await expect(marked.locator('input')).toBeChecked();
    await expect(plain.locator('input')).not.toBeChecked();
    const [a, b] = await pictures([marked, plain]);
    expect(a).not.toBe(b);
  });
}
