const inboxLink = /^\/inbox\/open\/[A-Za-z0-9_-]{43}$/;

self.addEventListener("push", (event) => {
  let payload;
  try {
    payload = event.data?.json();
  } catch {
    return;
  }
  if (!payload || !inboxLink.test(payload.path)
      || typeof payload.title !== "string" || typeof payload.prompt !== "string"
      || typeof payload.id !== "string") return;
  event.waitUntil(self.registration.showNotification(payload.title, {
    body: payload.prompt,
    tag: payload.id,
    data: { inboxPath: payload.path },
  }));
});

self.addEventListener("notificationclick", (event) => {
  const path = event.notification.data?.inboxPath;
  if (!inboxLink.test(path)) return;
  event.notification.close();
  event.waitUntil(self.clients.openWindow(path));
});
