// The one scheduler of the timers (packages/contracts/ui/README.md § 4.7): it sleeps until the earliest instant any
// timer asked to wake at (a wall-clock second, or a minute for `hm`), wakes the ones that are due and
// goes back to sleep. A timer never accumulates ticks: it reads the clock again each time it wakes.
export interface Clock {
  now(): number;
  setTimeout(f: () => void, ms: number): unknown;
  clearTimeout(h: unknown): void;
}
export const realClock: Clock = {
  now: () => Date.now(),
  setTimeout: (f, ms) => setTimeout(f, ms),
  clearTimeout: (h) => clearTimeout(h as ReturnType<typeof setTimeout>),
};

export interface Sleeper {
  /** the instant (epoch ms) to be woken at, or null to sleep until told otherwise */
  wakeAt(at: number | null): void;
  remove(): void;
}

export class Ticker {
  private entries = new Set<{ wake: number | null; cb: () => void }>();
  private handle: unknown = null;
  private armedFor: number | null = null;
  constructor(private clock: Clock = realClock) {}

  add(cb: () => void): Sleeper {
    const e = { wake: null as number | null, cb };
    this.entries.add(e);
    return {
      wakeAt: (at) => {
        e.wake = at;
        this.arm();
      },
      remove: () => {
        this.entries.delete(e);
        this.arm();
      },
    };
  }

  /** timers that are waiting */
  get waiting(): number {
    let n = 0;
    for (const e of this.entries) if (e.wake !== null) n++;
    return n;
  }

  private arm() {
    let first: number | null = null;
    for (const e of this.entries) if (e.wake !== null && (first === null || e.wake < first)) first = e.wake;
    if (first === this.armedFor && (this.handle !== null || first === null)) return;
    if (this.handle !== null) this.clock.clearTimeout(this.handle);
    this.handle = null;
    this.armedFor = first;
    if (first === null) return;
    this.handle = this.clock.setTimeout(() => this.fire(), Math.max(0, first - this.clock.now()));
  }

  private fire() {
    this.handle = null;
    this.armedFor = null;
    const now = this.clock.now();
    const due = [...this.entries].filter((e) => e.wake !== null && e.wake <= now);
    for (const e of due) e.wake = null;
    this.arm(); // the ones not due yet (a timeout that fired a hair early)
    for (const e of due) e.cb();
  }
}

export const ticker = new Ticker();
