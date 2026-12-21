(() => {
  const legacyScope = "/s/";
  const scope = location.pathname.startsWith(legacyScope) ? legacyScope : "/";

  const iosTab = () =>
    (/iPhone|iPad|iPod/.test(navigator.platform) ||
      (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1)) &&
    !matchMedia("(display-mode: standalone)").matches && !navigator.standalone;

  const canPush = () =>
    window.isSecureContext && "serviceWorker" in navigator &&
    "PushManager" in window && "Notification" in window;

  async function subscription() {
    const sw = navigator.serviceWorker;
    // Keep an existing legacy subscription when a school moves to its short routes.
    for (const candidate of scope === "/" ? ["/", legacyScope] : [scope]) {
      const registration = await sw.getRegistration(candidate);
      if (registration?.scope !== location.origin + candidate) continue;
      const current = await registration.pushManager.getSubscription();
      if (current) return current;
    }
    return null;
  }

  async function submit(form, key) {
    // This function is called from a submit gesture, before any asynchronous probing.
    if (!canPush() || iosTab()) return false;
    const permission = Notification.permission === "default"
      ? await Notification.requestPermission()
      : Notification.permission;
    if (permission !== "granted") return false;
    let current = await subscription();
    if (!current) {
      const binary = atob(key.replace(/-/g, "+").replace(/_/g, "/"));
      const worker = await navigator.serviceWorker.register("/sw.js", { scope });
      const registration = worker.active ? worker : await navigator.serviceWorker.ready;
      current = await registration.pushManager.getSubscription()
        || await registration.pushManager.subscribe({
          userVisibleOnly: true,
          applicationServerKey: Uint8Array.from(binary, byte => byte.charCodeAt(0)),
        });
    }
    const { endpoint, keys } = current.toJSON();
    for (const [name, value] of Object.entries({ endpoint, p256dh: keys.p256dh, auth: keys.auth })) {
      const input = document.createElement("input");
      input.type = "hidden";
      input.name = name;
      input.value = value;
      form.append(input);
    }
    form.submit();
    return true;
  }

  async function clearLost(form) {
    const response = await fetch(form.action + "/status", {
      method: "POST",
      body: new URLSearchParams({ membership: form.querySelector('[name="membership"]').value }),
    });
    if (!response.ok) throw new Error("web registration state could not be updated");
  }

  window.ManbitnaWebPush = { canPush, iosTab, hasSubscription: async () => Boolean(await subscription()), clearLost, submit };

  const install = document.querySelector("[data-inbox-install]");
  if (install) {
    const button = install.querySelector("button");
    window.addEventListener("beforeinstallprompt", event => {
      event.preventDefault();
      button.hidden = false;
      button.addEventListener("click", async () => {
        button.hidden = true;
        await event.prompt();
      }, { once: true });
    });
  }

  const form = document.querySelector("form[data-inbox-push]");
  if (!form) return;
  const button = form.querySelector("button");
  const unavailable = form.querySelector('[role="status"]');
  const installHelp = form.querySelector("[data-push-install-help]");
  const blockedHelp = form.querySelector("[data-push-blocked-help]");
  async function update() {
    const installRequired = iosTab();
    const available = !installRequired && canPush();
    const blocked = available && Notification.permission === "denied";
    button.disabled = !available || blocked;
    if (installHelp) installHelp.hidden = !installRequired;
    if (blockedHelp) blockedHelp.hidden = !blocked;
    unavailable.hidden = available || installRequired;
    button.hidden = false;
    if (available && form.hasAttribute("data-push-enrolled")) {
      try {
        button.hidden = !blocked && Notification.permission === "granted" && Boolean(await subscription());
        if (!button.hidden) {
          await clearLost(form);
          form.removeAttribute("data-push-enrolled");
          const stop = document.querySelectorAll("[data-push-stop]");
          for (const row of stop) row.hidden = true;
        }
      } catch {
        // Leave the explicit recovery action visible if the browser cannot check its subscription.
      }
    }
  }
  update();
  window.addEventListener("pageshow", update);
  document.addEventListener("visibilitychange", update);
  form.addEventListener("submit", async event => {
    event.preventDefault();
    button.disabled = true;
    unavailable.hidden = true;
    try {
      if (await submit(form, form.dataset.inboxPush)) return;
    } catch {
      unavailable.hidden = false;
      button.disabled = false;
      return;
    }
    update();
  });
})();
