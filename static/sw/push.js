const inboxLink = /^\/inbox\/open\/[A-Za-z0-9_-]{43}$/;
const uuidPattern = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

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
  const dispatchId = uuidPattern.test(payload.id) ? payload.id : undefined;
  event.waitUntil(self.registration.showNotification(payload.title, {
    body: payload.prompt,
    tag: payload.id,
    icon: "/icon-192.png",
    badge: "/icon-192.png",
    requireInteraction: payload.category === "urgent_presence_requests",
    data: { inboxPath: payload.path, dispatchId },
  }));
});

self.addEventListener("notificationclick", (event) => {
  const path = event.notification.data?.inboxPath;
  if (!inboxLink.test(path)) return;
  const dispatchId = event.notification.data?.dispatchId;
  const target = typeof dispatchId === "string" && uuidPattern.test(dispatchId)
    ? `${path}?d=${encodeURIComponent(dispatchId)}`
    : path;
  event.notification.close();
  event.waitUntil((async () => {
    const existing = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
    for (const client of existing) {
      if (new URL(client.url).origin === self.location.origin) {
        if ("navigate" in client) await client.navigate(target);
        return client.focus();
      }
    }
    return self.clients.openWindow(target);
  })());
});
