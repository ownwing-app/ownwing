// The adaptive UI's service worker (packages/contracts/ui/README.md § 2.2): it shows the live activity's alerts and runs
// their controls. Served at /__ow/sw.js with the scope /__ow/, so it controls no page: no caching, no fetch handling.
// A control: the extension's path, as the person (their cookie, the X-OwnWing-UI header), then the open pages fetch the
// live document again. A tap on the notification: an open page of the app comes forward on the activity's screen,
// else a new one opens there.

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

const local = (p) => typeof p === "string" && p.startsWith("/") && !p.startsWith("//") && !p.startsWith("/\\");

async function pages() {
  return self.clients.matchAll({ type: "window", includeUncontrolled: true });
}

async function control(data, id) {
  const a = (data.actions || []).find((x) => x && x.id === id);
  if (a && local(a.path)) {
    const method = ["POST", "PUT", "PATCH", "DELETE"].includes(a.method) ? a.method : "POST";
    try {
      await fetch(a.path, {
        method,
        credentials: "same-origin",
        headers: { ...(data.headers || {}), "X-OwnWing-UI": "1", "X-OwnWing-Platform": "web", "Content-Type": "application/json" },
        body: a.body === undefined || a.body === null ? undefined : JSON.stringify(a.body),
      });
    } catch {
      // unreachable: the pages fetch the live document anyway, which shows what is true
    }
  }
  for (const c of await pages()) c.postMessage({ type: "live-refresh" });
}

async function open(data) {
  const path = local(data.open) ? data.open : "/";
  const list = await pages();
  const page = list.find((c) => new URL(c.url).origin === self.location.origin);
  if (page) {
    page.postMessage({ type: "live-open", open: path });
    return page.focus();
  }
  return self.clients.openWindow("/?entry=" + encodeURIComponent(path));
}

self.addEventListener("notificationclick", (e) => {
  const n = e.notification;
  const data = n.data || {};
  n.close();
  e.waitUntil(e.action ? control(data, e.action) : open(data));
});
