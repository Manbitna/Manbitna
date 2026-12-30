(() => {
  function init() {
  const section = document.querySelector('[data-guardian-inline]');
  if (!section) return;
  const edit = section.querySelector('[data-inline-edit]');
  const actions = section.querySelector('[data-inline-actions]');
  if (!edit || !actions || section.dataset.inlineReady || !window.matchMedia('(min-width: 860px)').matches) return;
  section.dataset.inlineReady = 'true';
  const fields = [...section.querySelectorAll('[data-inline-field]')];
  const values = [...section.querySelectorAll('[data-inline-value]')];
  const form = document.getElementById('guardian-inline-form');
  const setEditing = (active) => {
    section.dataset.editing = String(active);
    edit.hidden = active;
    actions.hidden = !active;
    fields.forEach((field) => { field.hidden = !active; });
    values.forEach((value) => { value.hidden = active; });
  };
  setEditing(section.dataset.editing === 'true');
  edit.addEventListener('click', (event) => {
    event.preventDefault();
    setEditing(true);
    section.querySelector('[name="name_ar"]').focus({ preventScroll: true });
  });
  section.querySelector('[data-inline-cancel]').addEventListener('click', () => {
    form.reset();
    setEditing(false);
    edit.focus({ preventScroll: true });
  });
  }
  init();
  window.addEventListener('resize', init);
})();
