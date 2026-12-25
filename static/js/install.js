// School installation (023). Offered only when one click installs, or on Safari (one sentence).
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
    const installable = desktop && eligible() && wide.matches && (!!pending || browser === 'safari');
    const rail = document.querySelector('[data-install-rail]');
    if (rail) rail.hidden = !installable;
    const el = offer();
    if (!el) return;
    const store = phone && el.querySelector('[data-store="' + phone + '"]');
    const available = desktop ? installable : eligible() && !!store;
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
    el.querySelector('[data-install-prompt]').hidden = !pending;
    el.querySelector('[data-install-intro]').hidden = !pending;
    el.querySelector('[data-install-safari]').hidden = !!pending;
  }

  function dismiss() {
    dismissed = true;
    update();
  }

  window.addEventListener('beforeinstallprompt', event => {
    // With nowhere to offer it, leave the browser's own affordance alone.
    if (!desktop || !eligible() || !(offer() || document.querySelector('[data-install-rail]'))) return;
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
    if (location.hash === '#school-install') offer()?.scrollIntoView();
  });
  document.addEventListener('visibilitychange', update);
  wide.addEventListener('change', update);
  standalone.addEventListener('change', update);
  document.addEventListener('htmx:afterSwap', update);
  document.addEventListener('click', async event => {
    const control = event.target.closest('[data-install-rail], [data-school-install] button, [data-native-install] button');
    if (!control) return;
    if (control.hasAttribute('data-install-later')) return dismiss();
    if (!pending || !control.matches('[data-install-rail], [data-install-prompt]')) return;
    event.preventDefault();
    const prompt = pending;
    pending = null;
    try {
      const result = await prompt.prompt();
      const choice = result || await prompt.userChoice;
      if (choice?.outcome === 'accepted') {
        installed = true;
        document.documentElement.removeAttribute('data-install-desktop');
      } else dismiss();
    } catch {
      /* The browser refused: nothing to claim, the page keeps working. */
    } finally {
      update();
      if (document.activeElement === document.body) document.getElementById('main')?.focus();
    }
  });
  update();
})();
