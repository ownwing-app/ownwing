import { createContext, useContext, useMemo, useSyncExternalStore, type ReactNode, type RefObject } from "react";
import type { Block, Env, Json } from "@ownwing/sdk/ui";
import type { Client } from "../runtime/client.ts";
import type { Connectivity, ScreenCache } from "../runtime/cache.ts";
import type { PersistStore } from "../runtime/persist.ts";
import type { EnvStore } from "../runtime/env.ts";
import type { ScreenController, Snapshot } from "../runtime/controller.ts";
import type { Host } from "../runtime/actions.ts";
import { expand, type Entry } from "../runtime/expand.ts";
import { ev, evDeep, type Scope } from "../runtime/values.ts";

/** What every screen of the app shares. */
export interface AppValue {
  client: Client;
  cache: ScreenCache;
  env: EnvStore;
  connectivity: Connectivity;
  rtl: boolean;
  reducedMotion: boolean;
  /** MapLibre style URL of the install's basemap, if it has one (the `map` block) */
  mapStyle?: string;
  /** `persist`'s keys on this device (README § 7, revision 3) */
  persist?: PersistStore;
  /** `f` runs after every successful request other than GET (the accessory refreshes); returns the unsubscribe */
  onWrite: (f: () => void) => () => void;
  /** `f` runs when an event arrives on any screen's stream (the live activity refreshes); returns the unsubscribe */
  onEvent?: (f: () => void) => () => void;
}
export const AppContext = createContext<AppValue | null>(null);
export const useApp = () => {
  const v = useContext(AppContext);
  if (!v) throw new Error("outside <AdaptiveApp>");
  return v;
};

/** One screen: its store, its host (navigation, dialogs) and a current snapshot. */
export interface ScreenValue {
  ctrl: ScreenController;
  host: Host;
  snap: Snapshot;
  /** `a11y`-labelled hints and ids are per screen */
  screenId: string;
  /** the screen is in front (nothing pushed or presented over it); absent: always (the accessory) */
  active?: boolean;
}
export const ScreenContext = createContext<ScreenValue | null>(null);
export const useScreen = () => {
  const v = useContext(ScreenContext);
  if (!v) throw new Error("outside a screen");
  return v;
};

/** The names a block's place adds to the roots: item, index, box, form… */
export const ScopeContext = createContext<Scope>({});

/** Inside a block whose `background` is a gradient: its ink applies (README § 3, the ink rule). */
export const InkContext = createContext(false);

/** How the parent lays its children out: for `fill`, `grow`, `frame`, `span`. */
export type Axis = "row" | "col" | "abs" | "grid" | "none";
export interface Layout {
  axis: Axis;
  /** the scroll axes this block sits in */
  scrolls: { x: boolean; y: boolean };
  /** the nearest `absolute` ancestor's element: gestures report positions in its coordinates */
  abs: RefObject<HTMLElement | null> | null;
}
export const LayoutContext = createContext<Layout>({ axis: "col", scrolls: { x: false, y: false }, abs: null });

export function ScopeProvider({ scope, children }: { scope: Scope; children: ReactNode }) {
  return <ScopeContext.Provider value={scope}>{children}</ScopeContext.Provider>;
}

/** The screen's snapshot, live. */
export function useSnapshot(ctrl: ScreenController): Snapshot {
  return useSyncExternalStore(ctrl.subscribe, ctrl.getSnapshot, ctrl.getSnapshot);
}

/** A part of the page in its own appearance (an ambient screen, README § 2.3): `env.colorScheme` there is this one. */
export const SchemeContext = createContext<"light" | "dark" | null>(null);

export function useEnv(): Env {
  const { env } = useApp();
  const e = useSyncExternalStore((f) => env.subscribe(f), () => env.get());
  const own = useContext(SchemeContext);
  return useMemo(() => (own && e.colorScheme !== own ? { ...e, colorScheme: own } : e), [e, own]);
}

/** Evaluating in a block's place: the block's locals over the screen's roots. */
export function useEval() {
  const { snap, ctrl } = useScreen();
  const locals = useContext(ScopeContext);
  const env = useEnv();
  const scope = useMemo<Scope>(() => ({ ...locals, state: snap.state, data: snap.data, status: snap.status as unknown as Json, params: snap.params }), [locals, snap]);
  return useMemo(
    () => ({
      scope,
      env,
      ctrl,
      val: (v: unknown) => ev(v, scope, env),
      deep: (v: unknown) => evDeep(v, scope, env),
      expand: (children: Block[] | undefined, s: Scope = scope): Entry[] => expand(children, s, env),
    }),
    [scope, env, ctrl],
  );
}
export type Evaluator = ReturnType<typeof useEval>;
