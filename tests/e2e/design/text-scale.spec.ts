// Content survives 200% (009 T066 web half, FR-031, SC-005, quickstart D8).
//
// Browser zoom at 200% is the same layout as a viewport half as wide, so the test halves the CSS
// viewport of each project (1280 -> 640 on desktop, 412 -> 206 on the phone). On the three pages
// that carry the register, notices and the inputs it checks that
//   1. the page does not scroll sideways (content reflows);
//   2. no text is clipped by its own box or by an ancestor that hides overflow;
//   3. every interactive element can be brought into view and then actually receives a pointer
//      (nothing covers it) with its box inside the viewport width.
import { test, expect, type Page } from '@playwright/test';
import { combos, url } from './components-matrix';

const PAGES = ['attendance', 'messages', 'inputs'];

async function zoomed(page: Page, group: string, c: (typeof combos)[number]) {
  const size = page.viewportSize()!;
  await page.setViewportSize({ width: Math.round(size.width / 2), height: Math.round(size.height / 2) });
  const response = await page.goto(url(group, c));
  expect(response?.status()).toBe(200);
  await page.evaluate(() => document.fonts.ready);
}

for (const group of PAGES) {
  const c = combos[0];

  test(`200% zoom, ${group}: no sideways scroll`, async ({ page }) => {
    await zoomed(page, group, c);
    const { overflow, offenders } = await page.evaluate(() => {
      const root = document.documentElement;
      const width = root.clientWidth;
      // The innermost elements that stick out of the viewport, to name the culprit when it fails.
      const out = Array.from(document.body.querySelectorAll<HTMLElement>('*'))
        .filter((el) => {
          const r = el.getBoundingClientRect();
          return r.width > 0 && (r.right > width + 0.5 || r.left < -0.5);
        })
        .filter((el, _, all) => !all.some((o) => o !== el && el.contains(o)))
        .slice(0, 5)
        .map((el) => {
          const r = el.getBoundingClientRect();
          const cls = typeof el.className === 'string' ? el.className.split(' ').filter(Boolean).join('.') : '';
          return `<${el.tagName.toLowerCase()}${cls ? '.' + cls : ''}> ${Math.round(r.left)}..${Math.round(r.right)}`;
        });
      return { overflow: root.scrollWidth - width, offenders: out };
    });
    expect(overflow, `sideways scroll; widest elements: ${offenders.join(', ')}`).toBeLessThanOrEqual(0);
  });

  test(`200% zoom, ${group}: no clipped text`, async ({ page }) => {
    await zoomed(page, group, c);
    const clipped = await page.evaluate(() => {
      const out: string[] = [];
      const label = (el: Element) =>
        `${el.tagName.toLowerCase()}${el.getAttribute('class') ? '.' + el.getAttribute('class')!.trim().split(/\s+/)[0] : ''} "${(el.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 30)}"`;
      const hides = (v: string) => v === 'hidden' || v === 'clip';
      for (const el of Array.from(document.querySelectorAll<HTMLElement>('body *'))) {
        const hasText = Array.from(el.childNodes).some((n) => n.nodeType === 3 && (n.textContent ?? '').trim());
        if (!hasText || !el.checkVisibility({ checkVisibilityCSS: true })) continue;
        if (el.closest('.visually-hidden')) continue;
        const r = el.getBoundingClientRect();
        if (r.width === 0 || r.height === 0) continue;
        // The element's own box hides part of its text (fixed height, ellipsis, line clamp).
        const s = getComputedStyle(el);
        if ((hides(s.overflowX) || hides(s.overflowY)) && (el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1)) {
          out.push(`own box: ${label(el)}`);
          continue;
        }
        // An ancestor that hides overflow cuts the text off.
        for (let a = el.parentElement; a && a !== document.documentElement; a = a.parentElement) {
          const as = getComputedStyle(a);
          if (!hides(as.overflowX) && !hides(as.overflowY)) continue;
          const ar = a.getBoundingClientRect();
          if (r.right > ar.right + 1 || r.left < ar.left - 1 || r.bottom > ar.bottom + 1 || r.top < ar.top - 1) {
            out.push(`cut by ${a.tagName.toLowerCase()}.${(a.getAttribute('class') ?? '').split(' ')[0]}: ${label(el)}`);
            break;
          }
        }
      }
      return out;
    });
    expect(clipped, 'clipped text').toEqual([]);
  });

  test(`200% zoom, ${group}: every action is reachable`, async ({ page }) => {
    await zoomed(page, group, c);
    const unreachable = await page.evaluate(() => {
      const out: string[] = [];
      const selector =
        'a[href], button, input:not([type=hidden]), select, textarea, summary, [role=button], [role=tab]';
      for (const el of Array.from(document.querySelectorAll<HTMLElement>(selector))) {
        if (!el.checkVisibility({ checkVisibilityCSS: true })) continue;
        if ((el as HTMLButtonElement).disabled || el.closest('fieldset:disabled, [aria-disabled=true]')) continue;
        // The skip link is parked off screen until it takes focus.
        if (el.classList.contains('skip-link')) continue;
        el.scrollIntoView({ block: 'center', inline: 'nearest' });
        let r = el.getBoundingClientRect();
        // Visually hidden native inputs are reached through their label.
        const label = el.closest('label');
        if (r.width < 4 && label) r = label.getBoundingClientRect();
        const name = `${el.tagName.toLowerCase()}.${(el.getAttribute('class') ?? '').split(' ')[0]} "${(el.textContent ?? '').trim().slice(0, 24)}"`;
        if (r.left < -1 || r.right > window.innerWidth + 1) {
          out.push(`outside the viewport width: ${name} [${Math.round(r.left)}..${Math.round(r.right)}]`);
          continue;
        }
        const x = Math.min(Math.max(r.left + r.width / 2, 0), window.innerWidth - 1);
        const y = Math.min(Math.max(r.top + r.height / 2, 0), window.innerHeight - 1);
        const hit = document.elementFromPoint(x, y);
        const ok = hit && (el.contains(hit) || hit.contains(el) || (label && label.contains(hit)));
        if (!ok) out.push(`covered by ${hit?.tagName.toLowerCase()}.${hit?.getAttribute('class') ?? ''}: ${name}`);
      }
      return out;
    });
    expect(unreachable, 'unreachable actions').toEqual([]);
  });
}
