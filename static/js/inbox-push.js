(() => {
  const install = document.querySelector("[data-inbox-install]");
  if (install) {
    const button = install.querySelector("button");
    window.addEventListener("beforeinstallprompt", (event) => {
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
  if (!("serviceWorker" in navigator && "PushManager" in window && "Notification" in window)) {
    unavailable.hidden = false;
    return;
  }
  button.disabled = false;
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    button.disabled = true;
    unavailable.hidden = true;
    try {
      if (await Notification.requestPermission() !== "granted") throw new Error();
      const sw = navigator.serviceWorker;
      const scope = location.pathname.startsWith("/s/") ? "/s/" : "/";
      // Reuse subscriptions created before the school moved to short URLs.
      const legacy = scope === "/" ? await sw.getRegistration("/s/") : undefined;
      const existing = legacy?.scope === `${location.origin}/s/`
        ? await legacy.pushManager.getSubscription()
        : null;
      const key = form.dataset.inboxPush;
      const binary = atob(key.replace(/-/g, "+").replace(/_/g, "/"));
      let subscription = existing;
      if (!subscription) {
        const worker = await sw.register("/sw.js", { scope });
        const registration = worker.active ? worker : await sw.ready;
        subscription = await registration.pushManager.getSubscription()
          || await registration.pushManager.subscribe({
            userVisibleOnly: true,
            applicationServerKey: Uint8Array.from(binary, (byte) => byte.charCodeAt(0)),
          });
      }
      const { endpoint, keys } = subscription.toJSON();
      for (const [name, value] of Object.entries({ endpoint, p256dh: keys.p256dh, auth: keys.auth })) {
        const input = document.createElement("input");
        input.type = "hidden";
        input.name = name;
        input.value = value;
        form.append(input);
      }
      form.submit();
    } catch {
      unavailable.hidden = false;
      button.disabled = false;
    }
  });
})();
