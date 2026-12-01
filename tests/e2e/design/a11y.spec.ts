// Accessibility of every /design page (009 T064, FR-030, SC-004, quickstart D7).
//
// 1. axe-core over each page in the matrix and in both projects (desktop, phone): zero violations.
// 2. Target size: axe's own rule checks 24 px, the baseline of this system is 44 x 44 px
//    (contracts/components.md), so every interactive element is measured here.
import AxeBuilder from '@axe-core/playwright';
import { test, expect, type Page } from '@playwright/test';
import { combos, type Combo } from './components-matrix';
import { ALL_PAGES, withSwitches } from './pages';

const MIN_TARGET = 44;

async function open(page: Page, path: string, c: Combo) {
  const response = await page.goto(withSwitches(path, c));
  expect(response?.status()).toBe(200);
  await page.evaluate(() => document.fonts.ready);
}

type Offender = { element: string; width: number; height: number };

/**
 * Every visible, enabled interactive element and its target box. For a checkbox, radio, switch or
 * file input the target is the larger of the control and its label (the label is the tappable
 * area). Links inside running text are exempt (WCAG 2.5.8 inline exception).
 */
async function smallTargets(page: Page): Promise<Offender[]> {
  return page.evaluate((min) => {
    const selector = [
      'a[href]',
      'button',
      'input:not([type=hidden])',
      'select',
      'textarea',
      'summary',
      '[role=button]',
      '[role=tab]',
      '[role=link]',
      '[role=switch]',
      '[role=menuitem]',
      '[role=option]',
      '[tabindex]:not([tabindex="-1"]):not([role=region])',
    ].join(',');
    const describe = (el: Element) => {
      const cls = (el.getAttribute('class') ?? '').trim().split(/\s+/).filter(Boolean).slice(0, 2).join('.');
      const text = (el.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 24);
      return `<${el.tagName.toLowerCase()}${cls ? '.' + cls : ''}> ${text}`;
    };
    const out: { element: string; width: number; height: number }[] = [];
    for (const el of Array.from(document.querySelectorAll<HTMLElement>(selector))) {
      if (!el.checkVisibility({ checkVisibilityCSS: true })) continue;
      if ((el as HTMLButtonElement).disabled || el.closest('fieldset:disabled, [aria-disabled=true]')) continue;
      let rect = el.getBoundingClientRect();
      if (el instanceof HTMLInputElement && ['checkbox', 'radio', 'file'].includes(el.type)) {
        // Every label of the input is a tap target for it (a file picker has a text label and a
        // button label); the one whose smaller side is largest counts.
        for (const label of Array.from(el.labels ?? [])) {
          const lr = label.getBoundingClientRect();
          if (Math.min(lr.width, lr.height) > Math.min(rect.width, rect.height)) rect = lr;
        }
      }
      if (el.tagName === 'A' && getComputedStyle(el).display === 'inline') {
        const block = el.closest('p, li, dd, td, div, span:not(.t-small)') ?? el.parentElement;
        const around = (block?.textContent ?? '').replace(/\s+/g, ' ').trim().length;
        if (around > (el.textContent ?? '').trim().length + 4) continue;
      }
      if (rect.width + 0.01 < min || rect.height + 0.01 < min) {
        out.push({ element: describe(el), width: Math.round(rect.width * 10) / 10, height: Math.round(rect.height * 10) / 10 });
      }
    }
    return out;
  }, MIN_TARGET);
}

for (const path of ALL_PAGES) {
  for (const c of combos) {
    const name = `${path} ${c.typeface} ${c.theme} ${c.palette}`;

    test(`axe: ${name}`, async ({ page }) => {
      await open(page, path, c);
      const results = await new AxeBuilder({ page })
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
        .analyze();
      const summary = results.violations.map(
        (v) => `${v.id} (${v.impact}): ${v.help}\n   ` + v.nodes.slice(0, 6).map((n) => n.target.join(' ')).join('\n   '),
      );
      expect(summary, summary.join('\n')).toEqual([]);
    });

    test(`targets of at least 44 x 44 px: ${name}`, async ({ page }) => {
      await open(page, path, c);
      const small = await smallTargets(page);
      expect(small.map((o) => `${o.element} ${o.width} x ${o.height}`), 'targets under 44 x 44 px').toEqual([]);
    });
  }
}

// Overlays are closed on load, so axe and the size check never see them. Open each dialog, sheet
// and calendar of the pages that have them and run both checks again.
const OVERLAYS: { group: string; trigger: string }[] = [
  { group: 'feedback', trigger: '[command="show-modal"]' },
  { group: 'navigation', trigger: '[command="show-modal"]' },
  { group: 'date', trigger: '.date-open' },
];

for (const { group, trigger } of OVERLAYS) {
  for (const c of combos) {
    test(`opened overlays, axe and targets: ${group} ${c.typeface} ${c.theme} ${c.palette}`, async ({ page }) => {
      await open(page, `/design/components/${group}`, c);
      const count = await page.locator(trigger).count();
      expect(count, `${group} has overlay triggers`).toBeGreaterThan(0);
      for (let i = 0; i < count; i++) {
        const button = page.locator(trigger).nth(i);
        if (!(await button.isVisible()) || !(await button.isEnabled())) continue;
        await button.click();
        await page.waitForTimeout(250); // the overlay's own transition
        const results = await new AxeBuilder({ page })
          .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
          .analyze();
        const summary = results.violations.map(
          (v) => `${v.id}: ${v.help}\n   ` + v.nodes.slice(0, 4).map((n) => n.target.join(' ')).join('\n   '),
        );
        expect(summary, `trigger ${i}: ${summary.join('\n')}`).toEqual([]);
        const small = await smallTargets(page);
        expect(small.map((o) => `${o.element} ${o.width} x ${o.height}`), `trigger ${i}: targets under 44 px`).toEqual([]);
        await page.keyboard.press('Escape');
        await page.waitForTimeout(150);
      }
    });
  }
}
