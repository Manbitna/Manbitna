// Behaviour notes (feature 040). Small enhancements only: every 040 form works without this file.
(() => {
  const digitsLike = (sample, n) => (/[٠-٩]/.test(sample) ? String(n).replace(/\d/g, (d) => '٠١٢٣٤٥٦٧٨٩'[d]) : String(n));

  // Compose and correct: «أخرى» makes the text required and moves focus to it (FR-006); the counter (FR-008).
  for (const form of document.querySelectorAll('[data-bn-compose]')) {
    const text = form.querySelector('textarea[name="body"]');
    const label = form.querySelector('[data-bn-text-label]');
    const counter = form.querySelector('[data-bn-counter]');
    const sync = (focus) => {
      if (!text) return;
      const kind = form.querySelector('input[name="kind"]:checked')?.value;
      const other = [...form.querySelectorAll('[data-bn-other]')].some((i) => i.checked && (!kind || i.value.startsWith(`${kind}.`)));
      text.required = other;
      if (label?.dataset.required) label.textContent = other ? label.dataset.required : label.dataset.optional;
      text.closest('.field')?.classList.toggle('bn-required', other);
      if (other && focus) text.focus();
    };
    form.addEventListener('change', (e) => sync(Boolean(e.target.matches?.('[data-bn-other]') && e.target.checked)));
    if (text && counter) {
      const first = counter.textContent;
      text.addEventListener('input', () => {
        counter.textContent = first.replace(/[0-9٠-٩]+/, digitsLike(first, text.value.trim().length));
      });
    }
    sync(false);
  }

  // Group page: «ملاحظة سلوك للمحدَّدين (N)» counts the ticked pupils (FR-004).
  for (const form of document.querySelectorAll('[data-bn-select]')) {
    const button = form.querySelector('[data-bn-select-submit]');
    const words = button?.querySelector('.btn-label');
    const update = () => {
      const n = form.querySelectorAll('input[name="students"]:checked').length;
      if (words && form.dataset.label) words.textContent = form.dataset.label.replace('{n}', digitsLike(words.textContent, n));
      if (button) button.disabled = n === 0;
    };
    form.addEventListener('change', update);
    update();
  }

})();
