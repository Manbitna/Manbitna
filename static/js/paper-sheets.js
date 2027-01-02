// The sheets pages (068): the search shortcut's #print opens the dialog, and a hand scanner,
// which is a keyboard, checks a sheet in without a field being selected first (FR-012, FR-016).
(() => {
  const dialog = document.getElementById('print-dialog');
  if (location.hash === '#print' && dialog && !dialog.open) dialog.showModal();
  // A scanned slip or request code lands on the sheets page with its dialog filled.
  document.querySelector('#slip-dialog[data-open]')?.showModal();

  // Pickers: the box is ticked, unticked or half as its lines are.
  const lines = (pick) => [...pick.querySelectorAll('.pick-list input')];
  const show = (pick) => {
    const all = lines(pick);
    const chosen = all.filter((box) => box.checked).length;
    const box = pick.querySelector('[data-pick-all]');
    box.checked = chosen === all.length;
    box.indeterminate = chosen > 0 && chosen < all.length;
    const number = (n) => String(n).replace(/\d/g, (d) => pick.dataset.digits[d]);
    pick.querySelector('[data-pick-count]').textContent =
      pick.dataset.pattern.replace('%c', number(chosen)).replace('%t', number(all.length));
  };
  document.querySelectorAll('[data-pick]').forEach(show);
  // Captured, so the lines are ticked before the page count is asked for.
  document.addEventListener('change', (event) => {
    const pick = event.target.closest('[data-pick]');
    if (!pick) return;
    if (event.target.matches('[data-pick-all]')) {
      lines(pick).forEach((box) => { box.checked = event.target.checked; });
    }
    show(pick);
  }, true);
  const plain = (text) => text.toLowerCase().replace(/[أإآ]/g, 'ا').replace(/ة/g, 'ه').replace(/ى/g, 'ي').replace(/[\u064B-\u0652]/g, '');
  document.addEventListener('input', (event) => {
    if (!event.target.matches('[data-pick-search]')) return;
    const wanted = plain(event.target.value);
    lines(event.target.closest('[data-pick], [data-search-list]')).forEach((box) => {
      box.parentElement.hidden = !plain(box.parentElement.textContent).includes(wanted);
    });
  });
  // Enter in the search must not print.
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Enter' && event.target.matches('[data-pick-search]')) event.preventDefault();
  });

  const form = document.querySelector('form[data-scan-form]');
  if (!form) return;
  let typed = '';
  document.addEventListener('keydown', (event) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.target.closest('input, textarea, select, button, a, dialog')) return;
    if (event.key === 'Enter' && typed) {
      form.elements.sheet.value = typed;
      typed = '';
      event.preventDefault();
      form.requestSubmit();
    } else if (event.key.length === 1) {
      typed += event.key;
    }
  });
})();
