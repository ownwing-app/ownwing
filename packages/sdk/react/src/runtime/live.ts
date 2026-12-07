// The live activity on the web (packages/contracts/ui/README.md § 2.2, revision 4): the manifest's `ui.live` document,
// fetched when a screen appears, after a write, on a screen's event, when the page comes back, at `refreshAt` and after
// a control; checked with the SDK's `validateLive` (an invalid one is ignored, a failed fetch keeps what is shown). Its
// alerts are timed here (each fetch replaces them; a passed one is skipped). No React: ui/live.tsx draws it.
import { nextChange, timerText, validateLive, type LiveActivity, type LiveAlert, type LiveDocument, type TimerSpec } from "@ownwing/sdk/ui";
import type { Answer } from "./client.ts";
import { realClock, type Clock } from "./ticker.ts";

/** setTimeout's longest wait; an alert further away is timed at a later fetch. */
const MAX_DELAY = 2 ** 31 - 1;

export interface LiveOptions {
  path: string;
  request: (path: string) => Promise<Answer>;
  /** an alert's instant came */
  onAlert: (alert: LiveAlert, activity: LiveActivity | null) => void;
  validate?: (doc: unknown) => boolean;
  clock?: Clock;
}

export class LiveStore {
  private doc: LiveDocument | null = null;
  private subs = new Set<() => void>();
  private alerts: unknown[] = [];
  private refresh: unknown = null;
  private inflight: Promise<void> | null = null;
  private again = false;
  private stopped = false;
  private clock: Clock;
  constructor(private o: LiveOptions) {
    this.clock = o.clock ?? realClock;
  }

  get activity(): LiveActivity | null {
    return this.doc?.activity ?? null;
  }
  get document(): LiveDocument | null {
    return this.doc;
  }
  subscribe(f: () => void) {
    this.subs.add(f);
    return () => void this.subs.delete(f);
  }

  /** Fetches the live document; calls while one is on its way coalesce into one more after it. */
  fetch(): Promise<void> {
    if (this.stopped) return Promise.resolve();
    if (this.inflight) {
      this.again = true;
      return this.inflight;
    }
    this.inflight = (async () => {
      try {
        do {
          this.again = false;
          await this.once();
        } while (this.again && !this.stopped);
      } finally {
        this.inflight = null;
      }
    })();
    return this.inflight;
  }

  private async once() {
    let res: Answer;
    try {
      res = await this.o.request(this.o.path);
    } catch {
      return; // a failed fetch keeps what is shown
    }
    if (this.stopped || !res.ok) return;
    const ok = (this.o.validate ?? ((d: unknown) => validateLive(d).ok))(res.body);
    if (!ok) return;
    this.apply(res.body as unknown as LiveDocument);
  }

  /** A document that passed the checks: shown, its alerts and `refreshAt` timed. */
  apply(doc: LiveDocument) {
    this.doc = doc;
    for (const h of this.alerts) this.clock.clearTimeout(h);
    this.alerts = [];
    if (this.refresh !== null) this.clock.clearTimeout(this.refresh);
    this.refresh = null;
    const now = this.clock.now();
    for (const a of doc.alerts ?? []) {
      const wait = a.at - now;
      if (!(wait > 0) || wait > MAX_DELAY) continue;
      this.alerts.push(this.clock.setTimeout(() => this.o.onAlert(a, this.activity), wait));
    }
    if (typeof doc.refreshAt === "number" && doc.refreshAt > now && doc.refreshAt - now <= MAX_DELAY) {
      this.refresh = this.clock.setTimeout(() => {
        this.refresh = null;
        void this.fetch();
      }, doc.refreshAt - now);
    }
    for (const f of this.subs) f();
  }

  /** The alerts timed now (tests). */
  get scheduled(): number {
    return this.alerts.length;
  }

  /** After `stop`: fetches again (a remounted host). */
  resume() {
    this.stopped = false;
  }

  stop() {
    this.stopped = true;
    for (const h of this.alerts) this.clock.clearTimeout(h);
    this.alerts = [];
    if (this.refresh !== null) this.clock.clearTimeout(this.refresh);
    this.refresh = null;
  }
}

/** The activity's counter as the `timer` block's arithmetic (§ 4.7) sees it; null without a timer. */
export function liveTimer(a: LiveActivity | null): TimerSpec | null {
  const t = a?.timer;
  if (!t) return null;
  const countdown = typeof t.until === "number";
  const at = countdown ? t.until! : typeof t.since === "number" ? t.since : null;
  return { countdown, at, running: t.running !== false, base: typeof t.base === "number" ? t.base : 0 };
}

/** Is the activity's timer counting now (running, and a countdown not finished)? */
export function liveRunning(a: LiveActivity | null, nowMs: number): boolean {
  const t = liveTimer(a);
  if (!t || !t.running || t.at === null) return false;
  return !t.countdown || t.at > nowMs;
}

/** The tab's title while an activity with a timer runs (`12:34 · Focus`) or is paused (`Paused · Focus`); null otherwise. */
export function liveTitle(a: LiveActivity | null, nowMs: number, locale: string, paused: string): string | null {
  const t = liveTimer(a);
  if (!a || !t) return null;
  if (!t.running || t.at === null) return `${paused} · ${a.title}`;
  const text = timerText(t, nowMs, "auto", { locale });
  return text === null ? a.title : `${text} · ${a.title}`;
}

/** When the title's counter next changes (a whole second), or null when it doesn't. */
export function liveNextChange(a: LiveActivity | null, nowMs: number): number | null {
  const t = liveTimer(a);
  return t ? nextChange(t, nowMs, "auto") : null;
}

/** The focus sound wanted now (§ 2.2: while the timer runs, stopped when it is paused or ends), with its volume. */
export function liveSound(a: LiveActivity | null, nowMs: number): { kind: "white" | "pink" | "brown" | "tick"; volume: number } | null {
  const kind = a?.sound;
  if (kind !== "white" && kind !== "pink" && kind !== "brown" && kind !== "tick") return null;
  if (!liveRunning(a, nowMs)) return null;
  const v = typeof a!.volume === "number" && Number.isFinite(a!.volume) ? Math.min(1, Math.max(0, a!.volume)) : 0.5;
  return { kind, volume: v };
}

/** The notification of an alert (the service worker's `showNotification`): its controls (at most 2 on the web) only when `actions` is true. */
export function notificationOf(alert: LiveAlert, activity: LiveActivity | null, open: string, headers: Record<string, string>) {
  const controls = (activity?.actions ?? []).slice(0, 2);
  return {
    title: alert.title,
    options: {
      body: alert.body ?? "",
      tag: `live-${alert.id}`,
      silent: alert.sound === false,
      data: { open: activity?.open ?? open, actions: controls.map((c) => ({ id: c.id, path: c.path, method: c.method ?? "POST", body: c.body ?? null })), headers },
      actions: alert.actions === true ? controls.map((c) => ({ action: c.id, title: c.label })) : [],
    },
  };
}
