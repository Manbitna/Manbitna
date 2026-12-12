// School installation (022). A missing desktop prompt can also mean policy,
// browser choice or timing. Keep the manual steps available in all those cases.
(() => {
  const standalone = matchMedia('(display-mode: standalone)');
  const desktop = document.documentElement.hasAttribute('data-install-desktop');
  const phone = /iPhone/.test(navigator.userAgent) ? 'iphone' :
    /Android.*Mobile/.test(navigator.userAgent) ? 'android' : null;
  const wide = matchMedia('(min-width: 600px)');
  const browser = /Edg\//.test(navigator.userAgent) ? 'edge' :
    /Chrome\//.test(navigator.userAgent) ? 'chrome' :
    /Safari\//.test(navigator.userAgent) ? 'safari' : null;
  let dismissed = false;
  let introduced = false;
  let installed = false;
  let pending;
  let active;
  const offer = () => document.querySelector(desktop ? '[data-school-install]' : '[data-native-install]');
  const home = el => (el.dataset.schoolInstall || el.dataset.nativeInstall) === 'home';
  const eligible = () => !standalone.matches && !installed;

  // Only a boolean on this school origin. Role changes and later visits use Account.
  function firstHome(store) {
    if (introduced) return;
    const key = !store ? 'mb-install-introduced' :
      store.disabled ? 'mb-native-preview' : 'mb-native-released';
    for (const storage of ['localStorage', 'sessionStorage']) {
      try {
        dismissed = window[storage].getItem(key) === '1';
        if (document.hidden) return;
        if (!dismissed) window[storage].setItem(key, '1');
        break;
      } catch { /* Storage is optional on shared machines. */ }
    }
    introduced = true;
  }

  function update() {
    if (!desktop) {
      document.querySelector('[data-school-install]')?.setAttribute('hidden', '');
    }
    const el = offer();
    if (!el) return;
    const store = phone && el.querySelector('[data-store="' + phone + '"]');
    const available = eligible() && (desktop ? wide.matches : !!store);
    if (available && home(el) && !dismissed) firstHome(store);
    const focused = el.contains(document.activeElement);
    el.hidden = !available || (home(el) && dismissed);
    if (el.hidden && focused) document.getElementById('main')?.focus();
    if (!desktop) {
      if (store) {
        store.hidden = false;
        el.querySelector('[data-native-ready]').hidden = !!store.disabled;
        el.querySelector('[data-native-preview]').hidden = !store.disabled;
      }
      return;
    }
    if (active !== el) {
      active = el;
      const matching = el.querySelector('[data-browser="' + browser + '"]');
      if (matching) matching.open = true;
    }
    el.querySelector('[data-install-prompt]').hidden = !pending;
    el.querySelector('[data-install-close]').hidden = false;
    if (home(el)) el.querySelector('[data-install-later]').hidden = false;
  }

  function dismiss() {
    dismissed = true;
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
    if (!desktop || !eligible() || !el || (home(el) && dismissed)) return;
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
  window.addEventListener('pageshow', event => {
    if (event.persisted && introduced) dismissed = true;
    update();
    const el = offer();
    if (desktop && el && !el.hidden && !home(el) && location.hash === '#school-install') {
      if (pending) el.querySelector('[data-install-prompt]').focus();
      else help(true);
    }
  });
  document.addEventListener('visibilitychange', update);
  wide.addEventListener('change', update);
  standalone.addEventListener('change', update);
  document.addEventListener('htmx:afterSwap', update);
  document.addEventListener('click', async event => {
    const button = event.target.closest('[data-school-install] button, [data-native-install] button');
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
        document.documentElement.removeAttribute('data-install-desktop');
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
  update();
})();
