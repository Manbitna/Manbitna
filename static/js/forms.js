/* Manbitna forms island (feature 009 T031-T048). No dependencies, no build step.
   Every behaviour is an enhancement: the markup works without it.
   - Digits: Arabic-Indic (U+0660-0669) and Persian (U+06F0-06F9) digits typed into number,
     amount and code fields are stored as ASCII.
   - One-time code (#6): paste fills the field, the current box is highlighted, the form submits
     when six digits are in.
   - Text area (#5): a character counter from 80% of the limit.
   - Checkbox (#10): data-indeterminate also sets the DOM property.
   - Search (#7): the clear button shows when the field is not empty.
   - Buttons (#1): aria-disabled and aria-busy buttons ignore activation (they stay focusable). */
(() => {
  'use strict';

  const ASCII = (s) =>
    s.replace(/[٠-٩۰-۹]/g, (c) => String(c.charCodeAt(0) & 15));
  const onlyDigits = (s) => ASCII(s).replace(/\D/g, '');

  const fmt = (n, style) => {
    try {
      return new Intl.NumberFormat(style === 'arab' ? 'ar-u-nu-arab' : 'en-u-nu-latn').format(n);
    } catch (_) {
      return String(n);
    }
  };

  const setValue = (input, value) => {
    if (input.value === value) return;
    const at = input.selectionStart;
    const delta = value.length - input.value.length;
    input.value = value;
    if (at !== null) input.setSelectionRange(Math.max(0, at + delta), Math.max(0, at + delta));
  };

  // Digits in number and amount fields.
  document.addEventListener('input', (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement) || !t.matches('[data-digits]')) return;
    setValue(t, ASCII(t.value).replace(/[^0-9.,\s-]/g, ''));
  });

  // One-time code.
  const pos = (input) => {
    const boxes = input.closest('.code-boxes');
    if (boxes) boxes.dataset.pos = String(Math.min(input.value.length, 5));
  };

  const codes = () => document.querySelectorAll('input[data-code]');

  document.addEventListener('input', (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement) || !t.matches('[data-code]')) return;
    t.value = onlyDigits(t.value).slice(0, 6);
    pos(t);
    if (t.value.length === 6 && t.dataset.autosubmit && t.form && t.form.requestSubmit) {
      t.form.requestSubmit();
    }
  });

  document.addEventListener('paste', (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement) || !t.matches('[data-code]')) return;
    e.preventDefault();
    const text = (e.clipboardData && e.clipboardData.getData('text')) || '';
    t.value = onlyDigits(text).slice(0, 6);
    pos(t);
    t.dispatchEvent(new Event('input', { bubbles: true }));
  });

  document.addEventListener('keyup', (e) => {
    const t = e.target;
    if (t instanceof HTMLInputElement && t.matches('[data-code]')) pos(t);
  });

  document.addEventListener('focusin', (e) => {
    const t = e.target;
    if (t instanceof HTMLInputElement && t.matches('[data-code]')) pos(t);
  });

  // Text area counter.
  const count = (area) => {
    const out = document.querySelector('[data-count="' + area.name + '"]');
    const max = Number(area.dataset.max);
    if (!out || !max) return;
    const n = area.value.length;
    out.hidden = n < max * 0.8;
    // An LTR isolate, so "94 / 100" does not flip inside right-to-left text.
    out.textContent = '⁦' + fmt(n, area.dataset.digitsStyle) + ' / ' + fmt(max, area.dataset.digitsStyle) + '⁩';
  };

  document.addEventListener('input', (e) => {
    const t = e.target;
    if (t instanceof HTMLTextAreaElement && t.dataset.max) count(t);
  });

  // Search clear button.
  const syncClear = (input) => {
    const btn = input.parentElement && input.parentElement.querySelector('.search-clear');
    if (btn) btn.hidden = input.value === '';
  };

  document.addEventListener('input', (e) => {
    const t = e.target;
    if (t instanceof HTMLInputElement && t.classList.contains('search-input')) syncClear(t);
  });

  document.addEventListener('click', (e) => {
    const t = e.target instanceof Element ? e.target : null;
    if (!t) return;
    const clear = t.closest('.search-clear');
    if (clear) {
      const input = document.getElementById(clear.dataset.clear);
      if (input) {
        input.value = '';
        syncClear(input);
        input.dispatchEvent(new Event('input', { bubbles: true }));
        input.focus();
      }
      return;
    }
    // aria-disabled and aria-busy buttons stay focusable but do nothing.
    const btn = t.closest('.btn');
    if (btn && (btn.getAttribute('aria-disabled') === 'true' || btn.getAttribute('aria-busy') === 'true')) {
      e.preventDefault();
      e.stopImmediatePropagation();
    }
  }, true);

  const init = () => {
    document.querySelectorAll('input[data-indeterminate]').forEach((i) => {
      i.indeterminate = true;
    });
    document.querySelectorAll('textarea[data-max]').forEach(count);
    document.querySelectorAll('.search-input').forEach(syncClear);
    codes().forEach(pos);
  };

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
