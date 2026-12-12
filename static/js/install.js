// School desktop installation (022). A missing prompt can also mean policy,
// browser choice or timing. Keep the manual steps available in all those cases.
(() => {
  const standalone = matchMedia('(display-mode: standalone)');
  const mobile = /Android|iPhone|iPad|iPod/.test(navigator.userAgent) ||
    (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
  const supported = !mobile && /^(Win|Mac)/.test(navigator.platform);
  const key = 'mb-install-dismissed';
  const browser = /Edg\//.test(navigator.userAgent) ? 'edge' :
    /Chrome\//.test(navigator.userAgent) ? 'chrome' :
    /Safari\//.test(navigator.userAgent) ? 'safari' : null;
  let dismissed = false;
  let installed = false;
  let pending;
  let active;
  const offer = () => document.querySelector('[data-school-install]');
  const home = el => el.dataset.schoolInstall === 'home';
  const eligible = () => supported && !standalone.matches && !installed;

  function update() {
    const el = offer();
    if (!el) return;
    if (active !== el) {
      active = el;
      const matching = el.querySelector('[data-browser="' + browser + '"]');
      if (matching) matching.open = true;
    }
    const focused = el.contains(document.activeElement);
    el.hidden = !eligible() || (home(el) && dismissed);
    el.querySelector('[data-install-prompt]').hidden = !pending;
    el.querySelector('[data-install-close]').hidden = false;
    if (home(el)) el.querySelector('[data-install-later]').hidden = false;
    if (el.hidden && focused) document.getElementById('main')?.focus();
  }

  function dismiss() {
    dismissed = true;
    try { sessionStorage.setItem(key, '1'); } catch { /* Per-page fallback. */ }
    update();
  }

  function help(open) {
    const panel = offer()?.querySelector('[data-install-help]');
    if (!panel) return;
    panel.open = open;
    panel.querySelector('summary').focus();
  }

  window.addEventListener('beforeinstallprompt', event => {
    const el = offer();
    if (!eligible() || !el || (home(el) && dismissed)) return;
    event.preventDefault();
    pending = event;
    update();
  });
  window.addEventListener('appinstalled', () => {
    installed = true;
    pending = null;
    update();
  });
  window.addEventListener('pagehide', () => { pending = null; });
  function restore() {
    try { dismissed = sessionStorage.getItem(key) === '1'; } catch { /* Storage is optional. */ }
    update();
  }
  window.addEventListener('pageshow', restore);
  standalone.addEventListener('change', update);
  document.addEventListener('htmx:afterSwap', update);
  document.addEventListener('click', async event => {
    const button = event.target.closest('[data-school-install] button');
    if (!button) return;
    if (button.hasAttribute('data-install-later')) return dismiss();
    if (button.hasAttribute('data-install-close')) return help(false);
    if (!button.hasAttribute('data-install-prompt') || !pending) return;
    const prompt = pending;
    pending = null;
    button.disabled = true;
    try {
      const result = await prompt.prompt();
      const choice = result || await prompt.userChoice;
      if (choice?.outcome === 'accepted') {
        installed = true;
      } else if (choice?.outcome === 'dismissed') {
        dismiss();
        if (!offer()?.hidden) help(false);
      } else help(true);
    } catch {
      help(true);
    } finally {
      button.disabled = false;
      update();
      if (document.activeElement === document.body && offer()?.hidden) {
        document.getElementById('main')?.focus();
      }
    }
  });
  restore();
})();
