// One screen's live state (packages/contracts/ui/README.md §§ 6, 7): its `state` variables, its data
// sources (parallel fetches, paging, refresh, intervals, events, the offline fallback) and their
// statuses, as an external store React subscribes to. The document's blocks only read it.
import type { Animation, Json, ScreenDocument, Source } from "@ownwing/sdk/ui";
import { Client, NetworkError, RefusedError } from "./client.ts";
import { Connectivity, type CachedScreen, type ScreenCache } from "./cache.ts";
import type { EnvStore } from "./env.ts";
import { ev, getPath, isExpr, isMap, paramsOf, setPath, warn, type Scope } from "./values.ts";
import { t } from "../i18n/index.ts";
import type { PersistStore } from "./persist.ts";

export interface Status {
  loading: boolean;
  error: string | null;
  more: boolean;
  offline: boolean;
  updatedAt: string | null;
}

export interface Snapshot {
  state: Record<string, Json>;
  data: Record<string, Json>;
  status: Record<string, Status>;
  params: Record<string, string>;
  /** the animation of the `set` that just ran, while its changes settle (README § 4.5) */
  animating: Animation | null;
}

export interface ControllerOptions {
  doc: ScreenDocument;
  path: string;
  client: Client;
  cache: ScreenCache;
  env: EnvStore;
  connectivity: Connectivity;
  /** the values a cached copy of this screen kept, used when a source can't be reached */
  cached?: CachedScreen | null;
  /** where the document's `persist` keys are kept (revision 3, § 7); none: nothing is */
  persist?: PersistStore;
  /** timers (tests pass shorter ones) */
  debounceMs?: number;
}

const idle = (): Status => ({ loading: false, error: null, more: false, offline: false, updatedAt: null });

interface Src {
  def: Source;
  seq: number;
  url: string | null | undefined;
  cursor: string | null;
  timer?: ReturnType<typeof setInterval>;
}

export class ScreenController {
  readonly doc: ScreenDocument;
  readonly path: string;
  private snap: Snapshot;
  private subs = new Set<() => void>();
  private srcs = new Map<string, Src>();
  private stopped = false;
  private visible = true;
  private urlTimer?: ReturnType<typeof setTimeout>;
  private eventTimer?: ReturnType<typeof setTimeout>;
  private pendingEvents = new Set<string>();
  private animTimer?: ReturnType<typeof setTimeout>;
  private saveTimer?: ReturnType<typeof setTimeout>;
  private persistTimer?: ReturnType<typeof setTimeout>;
  private sse?: AbortController;
  private firstLoad = new Set<string>();
  private resolveReady!: () => void;
  /** resolves when every source delivered (or failed) once: `onAppear` runs then */
  readonly ready = new Promise<void>((r) => (this.resolveReady = r));

  constructor(private o: ControllerOptions) {
    this.doc = o.doc;
    this.path = o.path;
    const params = paramsOf(o.path);
    const state: Record<string, Json> = {};
    for (const [k, v] of Object.entries(o.doc.state ?? {})) state[k] = isExpr(v) ? ev(v, { params }, o.env.get()) : (v as Json);
    // persisted keys replace their first value before the first evaluation (§ 7)
    for (const [k, scope] of Object.entries(o.doc.persist ?? {})) {
      const stored = o.persist?.read(scope, o.path, k);
      if (stored !== undefined && k in state) state[k] = stored;
    }
    const data: Record<string, Json> = {};
    const status: Record<string, Status> = {};
    for (const name of Object.keys(o.doc.data ?? {})) {
      data[name] = null;
      status[name] = idle();
    }
    this.snap = { state, data, status, params, animating: null };
  }

  // --- the store ---------------------------------------------------------------------------------

  subscribe = (f: () => void) => {
    this.subs.add(f);
    return () => {
      this.subs.delete(f);
    };
  };
  getSnapshot = () => this.snap;
  private emit(next: Partial<Snapshot>) {
    this.snap = { ...this.snap, ...next };
    for (const f of this.subs) f();
  }

  /** The roots an expression reads from this screen (the rest come from the block's place). */
  scope(): Scope {
    const s = this.snap;
    return { state: s.state, data: s.data, status: s.status as unknown as Json, params: s.params };
  }

  // --- state -------------------------------------------------------------------------------------

  setState(path: string, value: Json, animate?: Animation) {
    this.setMany({ [path]: value }, animate);
  }

  setMany(values: Record<string, Json>, animate?: Animation) {
    let state = this.snap.state;
    for (const [p, v] of Object.entries(values)) {
      if (!(p.split(".")[0]! in (this.doc.state ?? {}))) warn(`set: ${p.split(".")[0]} isn't declared in state`);
      state = setPath(state, p, v);
    }
    this.emit({ state });
    if (this.o.persist && Object.keys(values).some((p) => p.split(".")[0]! in (this.doc.persist ?? {}))) this.queuePersist();
    if (animate && animate.type !== "none") this.animateFor(animate);
    this.scheduleUrlCheck();
  }

  /** `persist`'s keys are written 500 ms after the last change, and when the screen goes (§ 7). */
  private queuePersist() {
    clearTimeout(this.persistTimer);
    this.persistTimer = setTimeout(() => this.flushPersist(), 500);
  }
  private flushPersist() {
    clearTimeout(this.persistTimer);
    this.persistTimer = undefined;
    for (const [k, scope] of Object.entries(this.doc.persist ?? {})) {
      const v = this.snap.state[k];
      if (v !== undefined) this.o.persist?.write(scope, this.path, k, v);
    }
  }

  private animateFor(a: Animation) {
    clearTimeout(this.animTimer);
    this.emit({ animating: a });
    this.animTimer = setTimeout(() => this.emit({ animating: null }), (a.duration ?? 300) + 60);
  }

  // --- sources -----------------------------------------------------------------------------------

  start() {
    this.stopped = false;
    this.firstLoad.clear();
    const names = Object.keys(this.doc.data ?? {});
    for (const name of names) {
      const def = this.doc.data![name]!;
      const src: Src = { def, seq: 0, url: undefined, cursor: null };
      this.srcs.set(name, src);
      this.firstLoad.add(name);
      if (def.interval) src.timer = setInterval(() => this.visible && void this.fetch(name, { quiet: true }), Math.max(15, def.interval) * 1000);
    }
    if (names.length === 0) this.resolveReady();
    for (const name of names) void this.fetch(name);
    if (this.doc.events?.url) void this.listen(this.doc.events.url);
    this.offlineSub = this.o.connectivity.subscribe((off) => {
      if (!off) this.refresh(undefined, true);
    });
  }
  private offlineSub?: () => void;

  stop() {
    this.stopped = true;
    for (const s of this.srcs.values()) clearInterval(s.timer);
    clearTimeout(this.urlTimer);
    clearTimeout(this.eventTimer);
    clearTimeout(this.animTimer);
    clearTimeout(this.saveTimer);
    if (this.persistTimer) this.flushPersist();
    this.sse?.abort();
    this.offlineSub?.();
  }

  /** The screen is in view (a pushed screen popped, the tab visible again): refresh quietly. */
  setVisible(v: boolean) {
    const back = v && !this.visible;
    this.visible = v;
    if (back) this.refresh(undefined, true);
  }

  private urlOf(src: Src): string | null {
    const raw = src.def.url;
    if (raw === undefined) return null;
    const v = ev(raw, this.scope(), this.o.env.get());
    return typeof v === "string" && v ? v : null;
  }

  private scheduleUrlCheck() {
    if (![...this.srcs.values()].some((s) => isExpr(s.def.url))) return;
    clearTimeout(this.urlTimer);
    this.urlTimer = setTimeout(() => {
      for (const [name, s] of this.srcs) if (isExpr(s.def.url) && this.urlOf(s) !== s.url) void this.fetch(name, { quiet: true });
    }, this.o.debounceMs ?? 250);
  }

  /** Fetches those sources again (all when none named); values stay until the answer arrives. */
  refresh(names?: string[], quiet = false): Promise<unknown> {
    return Promise.all([...this.srcs.keys()].filter((n) => !names || names.includes(n)).map((n) => this.fetch(n, { quiet })));
  }

  /** The next page of a paged source; nothing when there is none or one is loading. */
  more(name: string): Promise<void> {
    const s = this.srcs.get(name);
    const st = this.snap.status[name];
    if (!s || !st || !st.more || st.loading || s.cursor === null) return Promise.resolve();
    return this.fetch(name, { more: true });
  }

  private setStatus(name: string, patch: Partial<Status>, data?: Json) {
    const status = { ...this.snap.status, [name]: { ...(this.snap.status[name] ?? idle()), ...patch } };
    this.emit(data === undefined ? { status } : { status, data: { ...this.snap.data, [name]: data } });
  }

  private settle(name: string) {
    if (this.firstLoad.delete(name) && this.firstLoad.size === 0) this.resolveReady();
  }

  private async fetch(name: string, opts: { quiet?: boolean; more?: boolean } = {}) {
    const s = this.srcs.get(name);
    if (!s || this.stopped) return;
    const def = s.def;
    if (def.value !== undefined && def.url === undefined) {
      this.setStatus(name, { ...idle(), updatedAt: this.o.env.get().now as string }, def.value as Json);
      this.settle(name);
      return;
    }
    const base = opts.more ? s.url ?? null : this.urlOf(s);
    if (!opts.more) s.url = base;
    if (base === null) {
      this.setStatus(name, idle(), null);
      this.settle(name);
      return;
    }
    let url = base;
    if (opts.more && def.page && s.cursor !== null) url += `${url.includes("?") ? "&" : "?"}${def.page.param}=${encodeURIComponent(s.cursor)}`;
    const seq = ++s.seq;
    if (!opts.quiet || this.snap.status[name]?.updatedAt == null) this.setStatus(name, { loading: true });
    try {
      const res = await this.o.client.request(url);
      if (this.stopped || seq !== s.seq) return;
      if (!res.ok) {
        const msg = isMap(res.body) && typeof res.body.error === "string" ? res.body.error : t("ui.error.generic", "Something went wrong");
        this.setStatus(name, { loading: false, error: msg });
        return;
      }
      this.o.connectivity.set(false);
      const answer = res.body;
      let value: Json;
      let more = false;
      if (def.page) {
        const items = getPath(answer, def.page.items);
        const list = Array.isArray(items) ? items : [];
        const cursor = getPath(answer, def.page.next);
        s.cursor = cursor === null || cursor === "" ? null : String(cursor);
        more = s.cursor !== null;
        const prev = this.snap.data[name];
        value = opts.more && Array.isArray(prev) ? [...prev, ...list] : list;
      } else {
        value = def.select ? getPath(answer, def.select) : answer;
      }
      this.setStatus(name, { loading: false, error: null, more, offline: false, updatedAt: this.o.env.get().now as string }, value);
      this.queueSave();
    } catch (e) {
      if (this.stopped || seq !== s.seq || (e as Error).name === "AbortError") return;
      if (e instanceof NetworkError) {
        this.o.connectivity.set(true);
        const cached = this.o.cached?.data[name];
        if (cached !== undefined && def.cache !== false) {
          this.setStatus(name, { loading: false, error: null, offline: true, updatedAt: this.o.cached!.updatedAt }, cached);
        } else this.setStatus(name, { loading: false, error: t("ui.error.unreachable", "Couldn't reach {app}", { app: String(this.o.env.get().app && isMap(this.o.env.get().app as Json) ? (this.o.env.get().app as Record<string, Json>).name : "") }) });
      } else if (e instanceof RefusedError) this.setStatus(name, { loading: false, error: e.message });
      else this.setStatus(name, { loading: false, error: t("ui.error.generic", "Something went wrong") });
    } finally {
      this.settle(name);
    }
  }

  /** Keeps the document and the sources' values for the offline copy (README § 12). */
  private queueSave() {
    if (this.doc.cache === false) return;
    clearTimeout(this.saveTimer);
    this.saveTimer = setTimeout(() => {
      const data: Record<string, Json> = {};
      for (const [n, s] of this.srcs) if (s.def.cache !== false && !this.snap.status[n]?.offline) data[n] = this.snap.data[n] ?? null;
      void this.o.cache.put(this.path, { doc: this.doc, data, updatedAt: this.o.env.get().now as string });
    }, 400);
  }

  // --- events ------------------------------------------------------------------------------------

  private async listen(url: string) {
    this.sse = new AbortController();
    const signal = this.sse.signal;
    let wait = 2000;
    while (!this.stopped && !signal.aborted) {
      try {
        await this.o.client.stream(url, (name) => this.onEvent(name), signal);
        wait = 2000;
      } catch {
        /* reconnect below */
      }
      if (this.stopped || signal.aborted) return;
      await new Promise((r) => setTimeout(r, wait));
      wait = Math.min(wait * 2, 60000);
    }
  }

  /** An event's name refreshes the sources whose `on` lists it, 250 ms after the burst's last (§ 6.4). */
  onEvent(name: string) {
    this.pendingEvents.add(name);
    clearTimeout(this.eventTimer);
    this.eventTimer = setTimeout(() => {
      const names = [...this.srcs].filter(([, s]) => s.def.on?.some((n) => this.pendingEvents.has(n))).map(([n]) => n);
      this.pendingEvents.clear();
      if (names.length) void this.refresh(names, true);
    }, this.o.debounceMs ?? 250);
  }
}
