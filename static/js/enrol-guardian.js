/* Inline guardian matches and optional invitations during student enrollment. */
(() => {
  'use strict';

  const form = document.querySelector('.student-form');
  const updateInvites = () => {
    form.querySelectorAll('[data-invite-email]').forEach((box) => {
      const email = form.elements.namedItem(box.dataset.inviteEmail);
      box.hidden = email.disabled || !email.value.trim();
      box.querySelector('input').disabled = box.hidden;
    });
  };
  updateInvites();

  form.addEventListener('input', (event) => {
    if (event.target.closest('[data-guardian-autocomplete]')) {
      const block = event.target.closest('[data-guardian]');
      block.querySelector('[data-select-guardian]').value = '';
      block.querySelector('[data-select-guardian-person]').value = '';
      block.querySelector('[data-guardian-matches]').replaceChildren();
      block.querySelector('input[name$="_email"]').disabled = false;
    }
    updateInvites();
  });
  form.addEventListener('click', (event) => {
    const guardian = event.target.closest('[data-guardian-name]');
    if (!guardian) return;
    const block = guardian.closest('[data-guardian]');
    const picker = guardian.closest('[data-guardian-autocomplete]');
    window.htmx?.trigger(picker, 'htmx:abort');
    block.querySelector('[data-select-guardian]').value = guardian.dataset.guardianId || '';
    block.querySelector('[data-select-guardian-person]').value = guardian.dataset.guardianPersonId || '';
    const phone = block.querySelector('input[name$="_phone"]');
    if (phone && guardian.dataset.guardianId) phone.value = '';
    const name = picker.querySelector('input');
    name.value = guardian.dataset.guardianName;
    const email = block.querySelector('input[name$="_email"]');
    email.value = '';
    email.disabled = true;
    updateInvites();
    block.querySelector('[data-guardian-matches]').replaceChildren();
    name.focus();
  });
})();
