// The `env` root of expressions (packages/contracts/ui/README.md § 8.3): the person's language and zone,
// the clock, the window, the connection. One object per change, so a screen agrees with itself
// within a pass; the clock advances each minute.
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
      sizeClass: "regular",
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
  setWidth(width: number) {
    const w = Math.round(width);
    this.set({ width: w, sizeClass: w < 600 ? "compact" : "regular" });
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
