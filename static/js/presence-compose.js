// 038 compose: the preview of what guardians read follows the chosen reason and the typed text.
(() => {
  const form = document.querySelector('form[data-testid="presence-compose"]');
  if (!form) return;
  const show = () => form.querySelectorAll('[data-preview-of]').forEach((out) => {
    const field = form.elements[out.dataset.previewOf];
    const picked = form.querySelector(`input[type="radio"][name="${out.dataset.previewOf}"]:checked`);
    const text = field instanceof RadioNodeList ? (picked ? picked.parentElement.textContent : '') : field.value;
    out.textContent = text.trim() || out.dataset.empty || '';
    out.hidden = !out.textContent;
  });
  form.addEventListener('input', show);
  // Back and reload restore the fields without an input event.
  window.addEventListener('pageshow', show);
  show();

  const slots = form.querySelector('[data-testid="presence-slots"]');
  if (!slots) return;
  const add = slots.querySelector('[data-slot-add]');
  const rows = () => [...slots.querySelectorAll('[data-slot]')];
  const sync = () => {
    // A guardian who proposes the time gets no slots: a disabled fieldset is not sent.
    slots.hidden = form.elements.slot_policy.value === 'guardian_proposes';
    slots.disabled = slots.hidden;
    add.hidden = rows().every((row) => !row.hidden);
  };
  add.addEventListener('click', () => {
    const row = rows().find((r) => r.hidden);
    row.hidden = false;
    row.querySelector('input').focus();
    sync();
  });
  slots.addEventListener('click', (event) => {
    const row = event.target.closest('[data-slot] .icon-btn')?.closest('[data-slot]');
    if (!row) return;
    row.querySelectorAll('input').forEach((input) => { input.value = input.defaultValue; });
    row.hidden = true;
    add.before(row);
    sync();
    add.querySelector('button').focus();
  });
  form.addEventListener('change', sync);
  window.addEventListener('pageshow', () => {
    rows().forEach((row) => { if (row.querySelector('[type="date"]').value || row.querySelector('[type="time"]').value) row.hidden = false; });
    sync();
  });
  sync();
})();
