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
    icon: "/icon-192.png",
    badge: "/icon-192.png",
    requireInteraction: payload.category === "urgent_presence_requests",
    data: { inboxPath: payload.path },
  }));
});

self.addEventListener("notificationclick", (event) => {
  const path = event.notification.data?.inboxPath;
  if (!inboxLink.test(path)) return;
  event.notification.close();
  event.waitUntil((async () => {
    const existing = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
    for (const client of existing) {
      if (new URL(client.url).origin === self.location.origin) {
        if ("navigate" in client) await client.navigate(path);
        return client.focus();
      }
    }
    return self.clients.openWindow(path);
  })());
});
