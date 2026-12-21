/* Inline name matches and invitation options in the staff creation form. */
(() => {
  'use strict';

  const updateInvite = (box) => {
    const email = box.closest('form').elements.namedItem(box.dataset.inviteEmail);
    const checkbox = box.querySelector('input[type="checkbox"]');
    box.hidden = email.disabled || !email.value.trim();
    checkbox.disabled = box.hidden;
  };

  const updateStaffInvitation = (form) => {
    const selected = form.querySelector('[data-person-selected]');
    const email = form.querySelector('[data-new-staff-email]');
    if (!selected || !email) return;
    const existing = Boolean(selected.value);
    email.hidden = existing;
    email.querySelector('input').disabled = existing;
    const invitation = form.querySelector('[data-staff-invitation]');
    if (!invitation) return;
    const forExisting = invitation.querySelector('[data-existing-staff-invite]');
    forExisting.hidden = !existing;
    const existingBox = forExisting.querySelector('input');
    existingBox.disabled = !existing;
    const forNew = invitation.querySelector('[data-invite-email]');
    updateInvite(forNew);
    const currentBox = existing ? existingBox : forNew.querySelector('input');
    const role = invitation.querySelector('[data-invite-role]');
    if (role) {
      role.hidden = currentBox.disabled || !currentBox.checked;
      const select = role.querySelector('select');
      select.disabled = role.hidden;
      select.required = !role.hidden;
    }
  };

  const picker = document.querySelector('[data-person-autocomplete]');
  const form = picker.closest('form');
  const selected = picker.querySelector('[data-person-selected]');
  const note = picker.querySelector('[data-person-selected-note]');
  const name = picker.querySelector('#name_ar');

  const enableCreation = () => {
    selected.disabled = false;
    note.hidden = !selected.value;
    const fallback = picker.querySelector('[data-person-fallback]');
    fallback.hidden = true;
    fallback.querySelector('select').disabled = true;
    picker.querySelector('[data-person-matches]')?.removeAttribute('hidden');
    updateStaffInvitation(form);
  };
  enableCreation();
  document.addEventListener('htmx:afterSwap', enableCreation);
  form.addEventListener('input', (event) => {
    if (event.target === name) {
      selected.value = '';
      note.hidden = true;
      picker.querySelector('[data-person-matches]')?.setAttribute('hidden', '');
    }
    updateStaffInvitation(form);
  });
  picker.addEventListener('click', (event) => {
    const option = event.target.closest('[data-person-id]');
    if (!option) return;
    window.htmx?.trigger(picker, 'htmx:abort');
    name.value = option.textContent.trim();
    selected.value = option.dataset.personId;
    note.hidden = false;
    const existingInvite = form.querySelector('[data-existing-staff-invite] input');
    if (existingInvite) existingInvite.checked = false;
    updateStaffInvitation(form);
    picker.querySelector('[data-person-matches]').hidden = true;
    name.focus();
  });
})();
