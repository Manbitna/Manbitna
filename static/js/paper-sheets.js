// The sheets pages (068): the search shortcut's #print opens the dialog, and a hand scanner,
// which is a keyboard, checks a sheet in without a field being selected first (FR-012, FR-016).
(() => {
  const dialog = document.getElementById('print-dialog');
  if (location.hash === '#print' && dialog && !dialog.open) dialog.showModal();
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
