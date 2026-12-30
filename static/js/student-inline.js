(() => {
  function init() {
    const section = document.querySelector('[data-student-inline]');
    if (!section || section.dataset.inlineReady || !window.matchMedia('(min-width: 860px)').matches) return;
    const edit = section.querySelector('[data-inline-edit]');
    const actions = section.querySelector('[data-inline-actions]');
    const form = section.querySelector('#student-inline-form');
    const values = [...section.querySelectorAll('[data-inline-value]')];
    const fields = [...section.querySelectorAll('[data-inline-field]')];
    const reason = section.querySelector('#student-inline-reason');
    const reasonInput = section.querySelector('#student-inline-reason-value');
    const birth = section.querySelector('[name="date_of_birth"]');
    const sex = section.querySelector('[name="sex"]');
    const setEditing = (active) => {
      section.dataset.editing = String(active);
      edit.hidden = active;
      actions.hidden = !active;
      fields.forEach((field) => { field.hidden = !active; });
      values.forEach((value) => { value.hidden = active; });
    };
    section.dataset.inlineReady = 'true';
    setEditing(section.dataset.editing === 'true');
    edit.addEventListener('click', (event) => {
      event.preventDefault();
      setEditing(true);
      birth.focus({ preventScroll: true });
    });
    section.querySelector('[data-inline-cancel]').addEventListener('click', () => {
      form.reset();
      reasonInput.value = '';
      setEditing(false);
      edit.focus({ preventScroll: true });
    });
    form.addEventListener('submit', (event) => {
      const initialSex = [...sex.options].find((option) => option.defaultSelected)?.value;
      if ((birth.value !== birth.defaultValue || sex.value !== initialSex) && !reasonInput.value.trim()) {
        event.preventDefault();
        reason.showModal();
        reasonInput.focus();
      }
    });
    section.querySelector('[data-reason-cancel]').addEventListener('click', () => reason.close());
  }
  init();
  document.addEventListener('htmx:afterSettle', init);
  window.addEventListener('resize', init);
})();
