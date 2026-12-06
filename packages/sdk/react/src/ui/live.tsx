// The live activity's host (packages/contracts/ui/README.md § 2.2, the web column): alive while any screen of the
// extension is open. It fetches the manifest's `ui.live` (runtime/live.ts) when a screen appears, after a write, on a
// screen's event, when the page comes back, at `refreshAt` and after a control; shows the counter in the tab's title;
// times the alerts (a notification through the service worker while the page is hidden, a toast and a chime while it
// is in front); plays the focus sound while the timer runs (from the first tap or key: the browser's rule).
import { useEffect, useMemo, useRef } from "react";
import type { LiveActivity, LiveAlert } from "@ownwing/sdk/ui";
import type { Host } from "../runtime/actions.ts";
import { LiveStore, liveNextChange, liveSound, liveTitle } from "../runtime/live.ts";
import { liveWorker, notifyAlert } from "../runtime/notify.ts";
import { LiveSound } from "../runtime/sound.ts";
import { tabTitle } from "../runtime/title.ts";
import { ticker } from "../runtime/ticker.ts";
import { isLocalPath } from "../runtime/values.ts";
import { useApp } from "./context.tsx";
import { t } from "../i18n/index.ts";

export interface LiveHostProps {
  /** the manifest's `ui.live` */
  path: string;
  /** the manifest's `ui.entry`: where a tap on an activity without `open` goes */
  entry: string;
  /** the screen on top's host (navigation, toasts) */
  host: Host;
  /** the screen on top's path */
  top: string;
  /** changes whenever a screen appears */
  screens: string;
}

export function LiveHost({ path, entry, host, top, screens }: LiveHostProps) {
  const app = useApp();
  const latest = useRef({ host, top, entry });
  latest.current = { host, top, entry };
  const sound = useMemo(() => new LiveSound(), []);
  const openScreen = (to: string) => {
    const l = latest.current;
    if (isLocalPath(to) && to !== l.top) void l.host.navigate(to, "push");
  };
  const store = useMemo(
    () =>
      new LiveStore({
        path,
        request: (p) => app.client.request(p),
        onAlert: (alert, activity) => void fire(alert, activity),
      }),
    // the store is the extension's for the page's life
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [path, app.client],
  );

  /** An alert's instant: a toast and a chime in front, else a notification (when allowed). */
  async function fire(alert: LiveAlert, activity: LiveActivity | null) {
    const l = latest.current;
    const control = alert.actions === true ? activity?.actions?.[0] : undefined;
    if (document.visibilityState === "visible") {
      l.host.toast(alert.body ? `${alert.title} — ${alert.body}` : alert.title, "info", {
        duration: 8000,
        action: control ? { label: control.label, run: () => void runControl(control) } : undefined,
      });
      if (alert.sound !== false) sound.chime();
      return;
    }
    await notifyAlert(alert, activity, activity?.open ?? l.entry, app.client.headers(), () => openScreen(activity?.open ?? l.entry));
  }

  async function runControl(c: NonNullable<LiveActivity["actions"]>[number]) {
    try {
      await app.client.request(c.path, { method: c.method ?? "POST", body: c.body ?? undefined });
    } catch {
      /* the fetch below shows what is true */
    }
    void store.fetch();
  }

  useEffect(() => {
    store.resume();
    return () => store.stop();
  }, [store]);
  // fetched: now and whenever a screen appears, after a write, on any screen's event, when the page comes back
  useEffect(() => {
    void store.fetch();
  }, [store, screens]);
  useEffect(() => {
    const offWrite = app.onWrite(() => void store.fetch());
    const offEvent = app.onEvent?.(() => void store.fetch());
    const vis = () => {
      if (document.visibilityState === "visible") void store.fetch();
    };
    document.addEventListener("visibilitychange", vis);
    // the service worker ran a control (live-refresh) or a notification was tapped (live-open)
    const sw = typeof navigator !== "undefined" ? navigator.serviceWorker : undefined;
    const msg = (e: MessageEvent) => {
      const d = e.data as { type?: string; open?: string } | null;
      if (d?.type === "live-refresh") void store.fetch();
      else if (d?.type === "live-open" && typeof d.open === "string") openScreen(d.open);
    };
    sw?.addEventListener("message", msg);
    sw?.startMessages?.();
    return () => {
      offWrite();
      offEvent?.();
      document.removeEventListener("visibilitychange", vis);
      sw?.removeEventListener("message", msg);
    };
  }, [store, app]);

  // the title's counter, the focus sound and the worker, each second while it runs
  useEffect(() => {
    const sleeper = ticker.add(() => update());
    let lastId: string | null = null;
    function update() {
      const a = store.activity;
      const now = Date.now();
      const locale = String(app.env.get().locale ?? "en-US");
      tabTitle.setLive(liveTitle(a, now, locale, t("ui.live.paused", "Paused")));
      sound.want(liveSound(a, now));
      sleeper.wakeAt(liveNextChange(a, now));
      // the worker is registered before an alert needs it (only when notifications are allowed)
      const doc = store.document;
      if (doc?.alerts?.length && typeof Notification !== "undefined" && Notification.permission === "granted" && a?.id !== lastId) void liveWorker();
      lastId = a?.id ?? null;
    }
    update();
    const off = store.subscribe(update);
    return () => {
      off();
      sleeper.remove();
      tabTitle.setLive(null);
      sound.want(null);
    };
  }, [store, sound, app.env]);
  useEffect(() => () => sound.dispose(), [sound]);
  return null;
}
