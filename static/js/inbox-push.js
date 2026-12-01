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
      const worker = await navigator.serviceWorker.register("/sw.js", { scope: "/s/" });
      // With a fresh install, wait for the activated registration before subscribing.
      const registration = worker.active ? worker : await navigator.serviceWorker.ready;
      const key = form.dataset.inboxPush;
      const binary = atob(key.replace(/-/g, "+").replace(/_/g, "/"));
      const subscription = await registration.pushManager.getSubscription()
        || await registration.pushManager.subscribe({
          userVisibleOnly: true,
          applicationServerKey: Uint8Array.from(binary, (byte) => byte.charCodeAt(0)),
        });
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
