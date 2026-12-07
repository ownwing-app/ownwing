// The `env` root of expressions (packages/contracts/ui/README.md § 8.3): the person's language and zone,
// the clock, the screen body's size and orientation, notifications, the connection. One object per change, so a
// screen agrees with itself within a pass; the clock advances each minute.
import type { Env, Json } from "@ownwing/sdk/ui";

export interface EnvInit {
  locale: string;
  timeZone: string;
  app: { id: string; name: string; color: string };
  person: { sub: string; name: string; username: string };
  firstWeekday?: number;
  hour12?: boolean | null;
}

export class EnvStore {
  private env: Env;
  private subs = new Set<() => void>();
  constructor(init: EnvInit, now = () => new Date()) {
    this.nowFn = now;
    this.env = {
      locale: init.locale,
      timeZone: init.timeZone,
      now: iso(now()),
      firstWeekday: init.firstWeekday ?? 1,
      hour12: init.hour12 ?? null,
      decimal: decimalOf(init.locale),
      platform: "web",
      colorScheme: "light",
      width: 0,
      height: 0,
      orientation: "portrait",
      sizeClass: "regular",
      notifications: notificationState(),
      reducedMotion: false,
      offline: false,
      app: init.app as unknown as Json,
      person: init.person as unknown as Json,
    };
  }
  private nowFn: () => Date;
  get(): Env {
    return this.env;
  }
  set(patch: Partial<Env>) {
    const next = { ...this.env, ...patch } as Env;
    if (Object.keys(patch).every((k) => JSON.stringify(this.env[k]) === JSON.stringify(next[k]))) return;
    this.env = next;
    for (const f of this.subs) f();
  }
  private screen: [number, number] = [0, 0];
  private tabPage: [number, number] | null = null;
  /** The space the screen's body gets (README § 5.6): `width`, `height`, `orientation`, `sizeClass`. */
  setSize(width: number, height: number) {
    this.screen = [width, height];
    this.resize();
  }
  /** A `tabs` body's page, without its tab bar or side list: while one is drawn it is the body's space (README § 5.6); null when it goes. */
  setTabPage(size: [number, number] | null) {
    this.tabPage = size;
    this.resize();
  }
  private resize() {
    const [w, h] = this.tabPage ?? this.screen;
    this.set(sizeOf(w, h));
  }
  tick() {
    this.set({ now: iso(this.nowFn()) });
  }
  subscribe(f: () => void) {
    this.subs.add(f);
    return () => this.subs.delete(f);
  }
}

/** An instant as `YYYY-MM-DDTHH:MM:SSZ`. */
export const iso = (d: Date) => d.toISOString().replace(/\.\d{3}Z$/, "Z");

/** The locale's decimal separator, "." or "," (`env.decimal`, README § 8.3). */
export function decimalOf(locale: string): "." | "," {
  try {
    const d = new Intl.NumberFormat(locale).formatToParts(1.1).find((p) => p.type === "decimal")?.value;
    return d === "," ? "," : ".";
  } catch {
    return ".";
  }
}

/** `env.width`, `height`, `orientation` (landscape when wider than tall, revision 4) and `sizeClass` of a body's size. */
export function sizeOf(width: number, height: number): Pick<Env, "width" | "height" | "orientation" | "sizeClass"> {
  const w = Math.round(width);
  const h = Math.round(height);
  return { width: w, height: h, orientation: w > h ? "landscape" : "portrait", sizeClass: w < 600 ? "compact" : "regular" };
}

/** `env.notifications` (revision 4): the browser's permission, `unsupported` without the Notifications API. */
export function notificationState(N: { permission?: string } | undefined = typeof Notification === "undefined" ? undefined : Notification): "granted" | "denied" | "default" | "unsupported" {
  const p = N?.permission;
  return p === "granted" || p === "denied" || p === "default" ? p : "unsupported";
}
