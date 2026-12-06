// Notifications of the live activity's alerts on the web (packages/contracts/ui/README.md § 2.2): through the renderer's
// service worker (`/__ow/sw.js`, scoped to `/__ow/` so it controls no page and handles no fetch), which can carry the
// activity's controls; without one, a plain `Notification`. Shown only when the person allowed notifications.
import type { LiveActivity, LiveAlert } from "@ownwing/sdk/ui";
import { notificationOf } from "./live.ts";

export const WORKER = "/__ow/sw.js";
export const WORKER_SCOPE = "/__ow/";

let registering: Promise<ServiceWorkerRegistration | null> | null = null;

/** The renderer's service worker, registered once and active (null when the browser has none or refuses it). */
export function liveWorker(nav: Navigator = navigator): Promise<ServiceWorkerRegistration | null> {
  if (!nav.serviceWorker) return Promise.resolve(null);
  registering ??= (async () => {
    try {
      const reg = await nav.serviceWorker.register(WORKER, { scope: WORKER_SCOPE });
      if (reg.active) return reg;
      // the scope controls no page, so `serviceWorker.ready` never resolves here: wait for this worker to activate
      const w = reg.installing ?? reg.waiting;
      if (!w) return reg.active ? reg : null;
      return await new Promise<ServiceWorkerRegistration | null>((resolve) => {
        const done = setTimeout(() => resolve(reg.active ? reg : null), 10000);
        w.addEventListener("statechange", () => {
          if (w.state === "activated") {
            clearTimeout(done);
            resolve(reg);
          } else if (w.state === "redundant") {
            clearTimeout(done);
            resolve(null);
          }
        });
      });
    } catch {
      return null;
    }
  })();
  const p = registering;
  void p.then((r) => {
    if (!r && registering === p) registering = null; // try again next time
  });
  return p;
}

export interface NotifyEnv {
  N?: { permission: string; new (title: string, o?: NotificationOptions): Notification };
  worker?: () => Promise<ServiceWorkerRegistration | null>;
}

/** Shows an alert as a notification; false when notifications aren't allowed or can't be shown. `onClick`: a plain notification's tap (no worker). */
export async function notifyAlert(alert: LiveAlert, activity: LiveActivity | null, open: string, headers: Record<string, string>, onClick: () => void, e: NotifyEnv = {}): Promise<boolean> {
  const N = e.N ?? (typeof Notification === "undefined" ? undefined : Notification);
  if (!N || N.permission !== "granted") return false;
  const n = notificationOf(alert, activity, open, headers);
  const reg = await (e.worker ?? liveWorker)();
  if (reg) {
    try {
      await reg.showNotification(n.title, n.options as NotificationOptions);
      return true;
    } catch {
      /* fall through to a plain one */
    }
  }
  try {
    const { actions: _a, data: _d, ...plain } = n.options;
    void _a;
    void _d;
    const note = new N(n.title, plain);
    note.onclick = () => {
      window.focus();
      note.close();
      onClick();
    };
    return true;
  } catch {
    return false;
  }
}
