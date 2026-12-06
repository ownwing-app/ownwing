// Step-up on the web (packages/contracts/ui/README.md § 4.5.2): OwnWing ID's `prompt=login` round trip
// through the extension's own `/auth/login` (ownwing-extension-signin), after which the session's
// `auth_time` is fresh for a minute. The page leaves and returns, so the action that wanted the
// check is remembered (its resolved scope, in sessionStorage) and run again on return, once.
import type { Actions, Json } from "@ownwing/sdk/ui";

export const STEP_UP_SECONDS = 60;
const KEY = "ownwing-ui-stepup";

export interface Pending {
  at: number;
  /** where the person was: the screen stack's paths */
  stack: string[];
  actions: Actions;
  scope: Record<string, Json>;
  block?: string;
}

interface Store {
  getItem(k: string): string | null;
  setItem(k: string, v: string): void;
  removeItem(k: string): void;
}

export class StepUp {
  private freshAt = -Infinity;
  constructor(
    private store: Store | null,
    private go: (url: string) => void,
    private now = () => Date.now(),
    private base = "",
  ) {}

  /** A step-up completed less than a minute ago (this page or the one that sent the person away). */
  get fresh(): boolean {
    return this.now() - this.freshAt < (STEP_UP_SECONDS - 5) * 1000;
  }

  /** On startup: a returning round trip makes the session fresh and gives back what it interrupted. */
  resume(): Pending | null {
    let raw: string | null;
    try {
      raw = this.store?.getItem(KEY) ?? null;
      this.store?.removeItem(KEY);
    } catch {
      return null;
    }
    if (!raw) return null;
    try {
      const p = JSON.parse(raw) as Pending;
      if (this.now() - p.at > 5 * 60 * 1000) return null;
      this.freshAt = this.now();
      return p;
    } catch {
      return null;
    }
  }

  /** Fresh now: true. Else the person goes to OwnWing ID and comes back: false. */
  ensure(pending: Omit<Pending, "at">, next: string): boolean {
    if (this.fresh) return true;
    try {
      this.store?.setItem(KEY, JSON.stringify({ ...pending, at: this.now() }));
    } catch {
      /* the check still happens; the action isn't repeated */
    }
    this.go(`${this.base}/auth/login?prompt=login&next=${encodeURIComponent(next)}`);
    return false;
  }
}
