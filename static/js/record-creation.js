/* Inline name matches and invitation options in the student and staff creation forms. */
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

  const enableCreation = () => {
    document.querySelectorAll('[data-invite-email]').forEach(updateInvite);
    document.querySelectorAll('[data-person-autocomplete]').forEach((picker) => {
      const selected = picker.querySelector('[data-person-selected]');
      selected.disabled = false;
      picker.querySelector('[data-person-selected-note]').hidden = !selected.value;
      const fallback = picker.querySelector('[data-person-fallback]');
      if (fallback) {
        fallback.hidden = true;
        fallback.querySelector('select').disabled = true;
      }
      const matches = picker.querySelector('[data-person-matches]');
      if (matches) matches.hidden = false;
      updateStaffInvitation(picker.closest('form'));
    });
  };
  enableCreation();
  document.addEventListener('htmx:afterSwap', enableCreation);
  document.addEventListener('input', (e) => {
    const form = e.target.closest('form');
    if (!form) return;
    if (e.target.closest('[data-guardian-autocomplete]')) {
      const block = e.target.closest('[data-guardian]');
      block.querySelector('[data-select-guardian]').value = '';
      block.querySelector('[data-select-guardian-person]').value = '';
      block.querySelector('[data-guardian-matches]').replaceChildren();
      block.querySelector('input[name$="_email"]').disabled = false;
    }
    const picker = e.target.id === 'name_ar' && e.target.closest('[data-person-autocomplete]');
    if (picker) {
      picker.querySelector('[data-person-selected]').value = '';
      picker.querySelector('[data-person-selected-note]').hidden = true;
      picker.querySelector('[data-person-matches]')?.setAttribute('hidden', '');
    }
    form.querySelectorAll('[data-invite-email]').forEach(updateInvite);
    updateStaffInvitation(form);
  });
  document.addEventListener('click', (e) => {
    const guardian = e.target.closest('[data-guardian-name]');
    if (guardian) {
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
      if (email) {
        email.value = '';
        email.disabled = true;
      }
      block.querySelectorAll('[data-invite-email]').forEach(updateInvite);
      block.querySelector('[data-guardian-matches]').replaceChildren();
      name.focus();
      return;
    }
    const option = e.target.closest('[data-person-id]');
    const picker = option?.closest('[data-person-autocomplete]');
    if (!picker) return;
    window.htmx?.trigger(picker, 'htmx:abort');
    const name = picker.querySelector('#name_ar');
    name.value = option.textContent.trim();
    picker.querySelector('[data-person-selected]').value = option.dataset.personId;
    picker.querySelector('[data-person-selected-note]').hidden = false;
    const form = picker.closest('form');
    const existingInvite = form.querySelector('[data-existing-staff-invite] input');
    if (existingInvite) existingInvite.checked = false;
    updateStaffInvitation(form);
    picker.querySelector('[data-person-matches]').hidden = true;
    name.focus();
  });

})();
