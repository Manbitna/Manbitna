(() => {
  const wiredDialogs = new Set();
  const wireDialog = (dialog) => {
    if (!dialog || wiredDialogs.has(dialog)) return;
    wiredDialogs.add(dialog);
    dialog.querySelectorAll('[data-reason-cancel]').forEach((btn) => {
      btn.addEventListener('click', () => dialog.close());
    });
  };

  document.querySelectorAll('[data-inline-card]').forEach((section) => {
    const edit = section.querySelector('[data-inline-edit]');
    const actions = section.querySelector('[data-inline-actions]');
    if (!edit || !actions || section.dataset.inlineReady) return;
    section.dataset.inlineReady = 'true';
    const fields = [...section.querySelectorAll('[data-inline-field]')];
    const form = actions.tagName === 'FORM' ? actions : null;
    const isGuardianComms = form?.id === 'guardian-comms-form';
    const reasonDialog = isGuardianComms
      ? document.getElementById('guardian-phone-reason')
      : form?.dataset.phoneReasonDialog
        ? document.getElementById(form.dataset.phoneReasonDialog)
        : null;
    const reasonInput = isGuardianComms
      ? document.getElementById('guardian-phone-reason-input')
      : form?.dataset.phoneReasonInput
        ? document.getElementById(form.dataset.phoneReasonInput)
        : null;
    wireDialog(reasonDialog);

    const setEditing = (active) => {
      section.dataset.editing = String(active);
      edit.hidden = active;
      actions.hidden = !active;
      fields.forEach((field) => { field.hidden = !active; });
    };
    setEditing(section.dataset.editing === 'true');
    edit.addEventListener('click', (event) => {
      event.preventDefault();
      setEditing(true);
      section.querySelector('[data-inline-field] input, [data-inline-field] select')?.focus({ preventScroll: true });
    });
    section.querySelector('[data-inline-cancel]')?.addEventListener('click', () => {
      form?.reset();
      if (reasonInput) reasonInput.value = '';
      setEditing(false);
      edit.focus({ preventScroll: true });
    });
    if (form && reasonDialog && reasonInput) {
      form.addEventListener('submit', (event) => {
        const phone = isGuardianComms
          ? document.querySelector('input[name="phone"][form="guardian-comms-form"]')
          : document.querySelector(`[data-inline-phone][form="${form.id}"]`);
        const phoneWas = isGuardianComms
          ? document.querySelector('input[name="phone_was"][form="guardian-comms-form"]')
          : document.querySelector(`[data-inline-phone-was][form="${form.id}"]`);
        if (phone && phoneWas && phone.value.trim() !== phoneWas.value.trim() && reasonInput.value.trim().length < 3) {
          event.preventDefault();
          reasonDialog.removeAttribute('open');
          reasonDialog.showModal();
          reasonInput.focus();
        }
      });
    }
  });
})();
