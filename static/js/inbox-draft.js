/* A pending edit contains ciphertext only and can be reopened in its authenticated session. */
(() => {
  const prefix = 'manbitna.inbox-draft.';
  const storedDrafts = () => Object.keys(localStorage).filter(key => key.startsWith(prefix));
  const signOut = document.querySelector('form[action="/account/sign-out"]');
  if (signOut) {
    signOut.addEventListener('submit', () => {
      try {
        storedDrafts().forEach(key => localStorage.removeItem(key));
      } catch {
        // Signing out makes the old session key unavailable even when storage is disabled.
      }
    });
    return;
  }

  const form = document.querySelector('[data-inbox-draft]');
  if (!form) return;
  const mode = form.querySelector('#inbox-mode');
  const audience = form.querySelector('#inbox-audience');
  const staffScope = form.querySelector('#inbox-staff-scope');
  const groupFields = form.querySelector('[data-inbox-groups]');
  const staffFields = form.querySelector('[data-inbox-staff]');
  const pupilFields = form.querySelector('[data-inbox-pupils]');
  const scopeField = form.querySelector('[data-inbox-staff-scope]');
  const modes = Array.from(mode.options);
  for (const option of modes.filter(option => option.value !== 'selected_staff')) {
    audience.add(new Option(option.text, option.value));
  }
  for (const value of ['all_staff', 'selected_staff']) {
    const option = modes.find(item => item.value === value);
    if (option) staffScope.add(new Option(option.text, option.value));
  }
  function showAudience() {
    const isStaff = mode.value === 'all_staff' || mode.value === 'selected_staff';
    audience.value = isStaff ? 'all_staff' : mode.value;
    if (isStaff) staffScope.value = mode.value;
    scopeField.hidden = !isStaff;
    groupFields.hidden = mode.value !== 'groups';
    if (staffFields) staffFields.hidden = mode.value !== 'selected_staff';
    if (pupilFields) pupilFields.hidden = mode.value !== 'pupils';
  }
  audience.addEventListener('input', () => {
    mode.value = audience.value === 'all_staff' ? staffScope.value : audience.value;
    showAudience();
  });
  staffScope.addEventListener('input', () => {
    mode.value = staffScope.value;
    showAudience();
  });
  showAudience();
  form.querySelector('[data-inbox-mode-fallback]').hidden = true;
  form.querySelector('[data-inbox-audience-picker]').hidden = false;
  const normalize = value => value.normalize('NFKD').toLowerCase()
    .replace(/[\u0610-\u061a\u064b-\u065f\u0670\u06d6-\u06ed\u0640\u0621\u061c\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff\u0300-\u036f]/g, '')
    .replace(/[أإآٱ]/g, 'ا').replace(/ة/g, 'ه').replace(/[ىیئ]/g, 'ي')
    .replace(/ؤ/g, 'و').replace(/ک/g, 'ك')
    .replace(/[٠-٩۰-۹]/g, digit => String(digit.charCodeAt(0) - (digit <= '٩' ? 0x660 : 0x6f0)))
    .replace(/\s+/g, ' ').trim();
  const pickers = Array.from(form.querySelectorAll('[data-inbox-picker]'), picker => {
    const search = picker.querySelector('input[type="search"]');
    const selected = picker.querySelector('[data-picker-selected]');
    const options = picker.querySelector('[data-picker-options]');
    const empty = picker.querySelector('[data-picker-empty]');
    const rows = Array.from(options.querySelectorAll('label'));
    let open = false;
    function render() {
      const query = normalize(search.value.trim());
      let matches = 0;
      for (const row of rows) {
        const checked = row.querySelector('input').checked;
        const target = checked ? selected : options;
        if (row.parentElement !== target) target.append(row);
        const match = !checked && normalize(row.textContent).includes(query);
        row.hidden = !checked && !match;
        if (match) matches++;
      }
      options.hidden = !open || matches === 0;
      empty.hidden = !open || matches !== 0;
    }
    search.addEventListener('focus', () => { open = true; render(); });
    search.addEventListener('input', event => { event.stopPropagation(); open = true; render(); });
    search.addEventListener('keydown', event => {
      if (event.key === 'Enter') {
        event.preventDefault();
        const first = rows.find(row => row.parentElement === options && !row.hidden);
        if (open && first) first.querySelector('input').click();
      } else if (event.key === 'Escape') {
        open = false;
        render();
      }
    });
    picker.addEventListener('change', event => {
      if (event.target.type !== 'checkbox') return;
      search.value = '';
      open = true;
      render();
      search.focus();
    });
    picker.addEventListener('focusout', () => setTimeout(() => {
      if (!picker.contains(document.activeElement)) { open = false; render(); }
    }, 0));
    picker.querySelector('[data-picker-search]').hidden = false;
    render();
    return render;
  });
  // A prefilled unsaved composer (044) has no key: nothing is kept until its first save makes the draft.
  if (!window.crypto?.subtle || !form.dataset.key) return;
  let storageKey = prefix + form.dataset.inboxDraft;
  const status = form.querySelector('[data-inbox-draft-status]');
  const revision = form.elements.namedItem('revision');
  const command = form.elements.namedItem('command');
  const encode = bytes => btoa(String.fromCharCode(...new Uint8Array(bytes)));
  const decode = text => Uint8Array.from(atob(text.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
  const recoveryKey = crypto.subtle.importKey('raw', decode(form.dataset.key), 'AES-GCM', false, ['encrypt', 'decrypt']);
  form.removeAttribute('data-key');

  const values = () => new URLSearchParams(new FormData(form));
  let timer;
  let active;
  let pending;
  let submitterWaiting;
  let generation = 0;
  let conflict = false;
  // 005 FR-038: the empty composer has no draft until there is something to keep.
  const nothingToKeep = () => revision.value === '0' && !active
    && !form.elements.namedItem('title').value.trim() && !form.elements.namedItem('body').value.trim();

  async function remember(edit) {
    const iv = crypto.getRandomValues(new Uint8Array(12));
    const cipher = await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, await recoveryKey, new TextEncoder().encode(edit.params));
    if (pending === edit) {
      localStorage.setItem(storageKey, JSON.stringify({
        iv: encode(iv), cipher: encode(cipher), expires: Date.now() + 24 * 60 * 60 * 1000
      }));
    }
  }

  function store(edit) {
    remember(edit).catch(() => {
      // The form still offers a deliberate save when storage is disabled.
    });
  }

  async function save() {
    if (!pending || active || conflict || !navigator.onLine) return;
    const edit = pending;
    active = edit;
    let succeeded = false;
    try {
      const result = await fetch(form.action, {
        method: 'POST', headers: { 'X-Inbox-Autosave': '1' },
        body: new URLSearchParams(edit.params)
      });
      if (result.status === 409) {
        conflict = true;
        status.textContent = form.dataset.conflict;
        return;
      }
      if (!result.ok) return;
      const saved = await result.json();
      succeeded = true;
      if (saved.action) {
        localStorage.removeItem(storageKey);
        storageKey = prefix + saved.id;
        form.action = saved.action;
        history.replaceState(history.state, '', saved.action);
      }
      revision.value = saved.revision;
      command.value = saved.command;
      if (edit === pending) {
        pending = undefined;
        localStorage.removeItem(storageKey);
        status.textContent = form.dataset.saved;
      } else {
        const updated = new URLSearchParams(pending.params);
        updated.set('revision', saved.revision);
        updated.set('command', saved.command);
        pending = { params: updated.toString() };
        store(pending);
        timer = setTimeout(save, 650);
      }
    } catch {
      status.textContent = form.dataset.pending;
    } finally {
      active = undefined;
      if (submitterWaiting) {
        if (!succeeded || conflict) {
          submitterWaiting = undefined;
        } else if (pending) {
          clearTimeout(timer);
          save();
        } else {
          const submitter = submitterWaiting;
          submitterWaiting = undefined;
          form.requestSubmit(submitter);
        }
      }
    }
  }

  form.addEventListener('input', () => {
    generation++;
    clearTimeout(timer);
    if (nothingToKeep()) {
      pending = undefined;
      localStorage.removeItem(storageKey);
      status.textContent = '';
      return;
    }
    const data = values();
    if (active || pending) data.set('command', crypto.randomUUID());
    command.value = data.get('command');
    pending = { params: data.toString() };
    status.textContent = conflict ? form.dataset.conflict : form.dataset.pending;
    store(pending);
    timer = setTimeout(save, 650);
  });
  form.addEventListener('submit', event => {
    if (active || pending) {
      event.preventDefault();
      status.textContent = form.dataset.pending;
      submitterWaiting = event.submitter;
      clearTimeout(timer);
      if (!active && navigator.onLine && !conflict) save();
      return;
    }
    clearTimeout(timer);
  });
  window.addEventListener('online', save);

  async function restore() {
    for (const key of storedDrafts()) {
      const row = JSON.parse(localStorage.getItem(key) || 'null');
      if (!row || row.expires <= Date.now()) localStorage.removeItem(key);
    }
    const remembered = JSON.parse(localStorage.getItem(storageKey) || 'null');
    if (!remembered) return;
    const plaintext = await crypto.subtle.decrypt(
      { name: 'AES-GCM', iv: decode(remembered.iv) }, await recoveryKey, decode(remembered.cipher)
    );
    if (generation !== 0) return;
    const data = new URLSearchParams(new TextDecoder().decode(plaintext));
    const sameRevision = data.get('revision') === revision.value;
    const localEdit = new URLSearchParams(data);
    localEdit.delete('revision');
    localEdit.delete('command');
    const serverEdit = values();
    serverEdit.delete('revision');
    serverEdit.delete('command');
    if (localEdit.toString() === serverEdit.toString()) {
      localStorage.removeItem(storageKey);
      status.textContent = form.dataset.saved;
      return;
    }
    for (const field of form.elements) {
      if (!field.name || field.type === 'hidden' || field.type === 'submit') continue;
      if (field.type === 'checkbox') field.checked = localEdit.getAll(field.name).includes(field.value);
      else if (localEdit.has(field.name)) field.value = localEdit.get(field.name);
    }
    showAudience();
    pickers.forEach(render => render());
    if (sameRevision) {
      command.value = data.get('command');
      pending = { params: data.toString() };
      status.textContent = form.dataset.pending;
      save();
    } else {
      status.textContent = form.dataset.conflict;
    }
  }

  restore().catch(() => {
    // Older signed-out sessions cannot decrypt the pending edit.
  });
})();
