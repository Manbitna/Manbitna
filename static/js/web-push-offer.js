(() => {
  const form = document.querySelector("form[data-push-offer]");
  const push = window.ManbitnaWebPush;
  if (!form || !push) return;
  const standalone = matchMedia("(display-mode: standalone)").matches || navigator.standalone === true;
  const installRequired = push.iosTab();
  if (!installRequired && !push.canPush()) return;

  const key = `manbitna:web-push-offer:v1:${form.dataset.pushOffer}:${standalone ? "installed" : "browser"}`;
  const enable = form.querySelector("[data-push-enable]");
  const later = form.querySelector("[data-push-later]");
  const help = form.querySelector("[data-push-help]");
  const recovery = form.querySelector("[data-push-recovery]");
  const settings = form.querySelector("[data-push-settings]");
  const failure = form.querySelector("[data-push-failure]");
  let handledHere = false;
  let checking = false;
  let waitingForForm = false;
  let publicKey;

  function handled() {
    try {
      return handledHere || localStorage.getItem(key) === "seen";
    } catch {
      return handledHere;
    }
  }

  function remember() {
    handledHere = true;
    try {
      localStorage.setItem(key, "seen");
    } catch {
      // The current page still respects the choice when browser storage is unavailable.
    }
  }

  async function offer() {
    if (checking || !form.hidden || handled() || document.visibilityState !== "visible") return;
    waitingForForm = Boolean(document.activeElement?.closest("form, [contenteditable]"));
    if (waitingForForm) return;
    checking = true;
    try {
      const response = await fetch(form.action + "/status", { headers: { Accept: "application/json" } });
      if (!response.ok) return;
      const state = await response.json();
      if (!state.publicKey || !state.command || state.membership !== form.dataset.pushOffer) return;
      const blocked = !installRequired && window.Notification.permission === "denied";
      if (!installRequired && state.registered) {
        if (!blocked && window.Notification.permission === "granted" && await push.hasSubscription()) return;
        await push.clearLost(form);
      }
      waitingForForm = Boolean(document.activeElement?.closest("form, [contenteditable]"));
      if (handled() || document.visibilityState !== "visible" || waitingForForm) return;
      publicKey = state.publicKey;
      form.querySelector("[data-push-command]").value = state.command;
      enable.hidden = installRequired || blocked;
      help.hidden = !installRequired;
      recovery.hidden = !blocked;
      if (settings) settings.hidden = !blocked;
      form.hidden = false;
    } catch {
      // A network or browser error leaves setup eligible to retry on a subsequent visit.
    } finally {
      checking = false;
    }
  }

  later.addEventListener("click", () => {
    remember();
    form.hidden = true;
  });
  help.addEventListener("click", remember);
  settings?.addEventListener("click", remember);
  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (!publicKey || enable.hidden || handled()) return;
    enable.disabled = true;
    try {
      if (await push.submit(form, publicKey)) {
        remember();
        return;
      }
    } catch {
      remember();
      failure.hidden = false;
      enable.hidden = true;
      if (settings) settings.hidden = false;
      return;
    }
    remember();
    form.hidden = true;
  });
  document.addEventListener("visibilitychange", offer);
  document.addEventListener("focusout", () => {
    if (waitingForForm) setTimeout(offer, 0);
  });
  window.addEventListener("pageshow", offer);
  window.addEventListener("storage", event => {
    if (event.key === key && handled()) form.hidden = true;
  });
  offer();
})();
