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
  if (!form || !window.crypto?.subtle) return;
  const storageKey = prefix + form.dataset.inboxDraft;
  const status = form.querySelector('[data-inbox-draft-status]');
  const publish = document.querySelector('[data-inbox-publish] button');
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
  let generation = 0;
  let conflict = false;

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
    }
  }

  form.addEventListener('input', () => {
    generation++;
    if (publish) publish.disabled = true;
    clearTimeout(timer);
    const data = values();
    if (active || pending) data.set('command', crypto.randomUUID());
    command.value = data.get('command');
    pending = { params: data.toString() };
    status.textContent = conflict ? form.dataset.conflict : form.dataset.pending;
    store(pending);
    timer = setTimeout(save, 650);
  });
  form.addEventListener('submit', event => {
    if (active) {
      event.preventDefault();
      status.textContent = form.dataset.pending;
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
    if (publish) publish.disabled = true;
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
