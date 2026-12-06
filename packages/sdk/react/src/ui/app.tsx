// <AdaptiveApp>: an extension's screens drawn from its `ui.entry` (packages/contracts/ui/README.md § 1):
// the signed-in requests, the navigation stack (push, sheet, full screen, in place), the shell an
// extension gets for free (top bar, title, toolbar, back, search, avatar), toasts and dialogs, the
// offline cache and step-up.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { Json, ScreenDocument } from "@ownwing/sdk/ui";
import { isMap, isLocalPath, paramsOf } from "../runtime/values.ts";
import { Client, MEDIA_TYPE, NetworkError, RefusedError } from "../runtime/client.ts";
import { Connectivity, idbCache, type CachedScreen, type ScreenCache } from "../runtime/cache.ts";
import { EnvStore, decimalOf, notificationState } from "../runtime/env.ts";
import { runActions, type Host, type Present } from "../runtime/actions.ts";
import { judge } from "../runtime/document.ts";
import { StepUp } from "../runtime/stepup.ts";
import type { ScreenController } from "../runtime/controller.ts";
import { setLocale, t, tr } from "../i18n/index.ts";
import { PersistStore } from "../runtime/persist.ts";
import { Accessory } from "./accessory.tsx";
import { LiveHost } from "./live.tsx";
import { AppContext, type AppValue } from "./context.tsx";
import { ScreenView } from "./screen.tsx";
import { Modal, frontModal, watchModals } from "./overlays.tsx";
import { useCompact } from "./compact.ts";
import { Icon } from "./icons.tsx";
import { Menu, useMenuState } from "./menu.tsx";
import "./register.ts";
import { widthStore } from "../runtime/table.ts";

export interface AppInfo {
  id: string;
  name: string;
  /** the extension's colour (`launcher.color`): the accent */
  color: string;
  /** the app's mark, a path on its own address (default `/icon.svg`) */
  icon?: string;
}
export interface PersonInfo {
  sub: string;
  name: string;
  username: string;
}

export interface AdaptiveAppProps {
  /** the manifest's `ui.entry`, e.g. `/api/ui/home` */
  entry: string;
  app: AppInfo;
  person?: PersonInfo;
  /** the person's language (BCP 47); default the browser's */
  locale?: string;
  /** where the extension answers; "" (default) is this origin */
  base?: string;
  /** the install's basemap (a MapLibre style URL), for `map` blocks */
  mapStyle?: string;
  /** the manifest's `ui.accessory`: a small screen drawn on every screen of the extension (README § 2.1, revision 3) */
  accessory?: string;
  /** the manifest's `ui.live`: the live document (README § 2.2, revision 4): the tab's title, alerts, the focus sound */
  live?: string;
  /** tests: another fetch, cache, clock */
  fetch?: typeof fetch;
  cache?: ScreenCache;
  now?: () => Date;
}

interface Entry {
  id: string;
  path: string;
  present: "push" | "sheet" | "fullScreen";
  /** push entries below this depth stay; sheets belong to the push depth they opened on */
  depth: number;
  /** a document that came with the entry (http `replace`, a cached screen) */
  doc?: ScreenDocument;
  cached?: CachedScreen | null;
  rev: number;
}
interface Toast {
  id: number;
  message: string;
  style: "info" | "success" | "error";
  action?: { label: string; run: () => void };
  /** ms before it goes (README § 4.5: 4,000, 6,000 with an action) */
  duration: number;
}
interface ConfirmReq {
  opts: Parameters<Host["confirm"]>[0];
  resolve: (ok: boolean) => void;
}

let uid = 0;

export function AdaptiveApp(props: AdaptiveAppProps) {
  const { app, person } = props;
  const base = props.base ?? "";
  const [lang, setLang] = useState(() => ({ dir: "ltr" as "ltr" | "rtl", tag: props.locale ?? navigator.language }));
  useEffect(() => {
    let live = true;
    void setLocale(props.locale ?? navigator.language).then((tt) => {
      if (!live) return;
      document.documentElement.lang = tt.lang;
      document.documentElement.dir = tt.dir;
      setLang({ dir: tt.dir, tag: tt.lang });
    });
    return () => {
      live = false;
    };
  }, [props.locale]);
  const rtl = lang.dir === "rtl";

  // accent: the extension's colour
  useEffect(() => {
    const r = document.documentElement.style;
    r.setProperty("--accent", app.color);
    r.setProperty("--accent-ink", "#fff");
    return () => {
      r.removeProperty("--accent");
      r.removeProperty("--accent-ink");
    };
  }, [app.color]);

  const [signedOut, setSignedOut] = useState(false);
  const connectivity = useMemo(() => new Connectivity(), []);
  const env = useMemo(
    () =>
      new EnvStore(
        { locale: lang.tag, timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone, app: { id: app.id, name: app.name, color: app.color }, person: person ?? { sub: "", name: "", username: "" } },
        props.now,
      ),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [app.id, app.name, app.color, person?.sub],
  );
  useEffect(() => env.set({ locale: lang.tag, decimal: decimalOf(lang.tag) }), [env, lang.tag]);
  const writes = useMemo(() => new Set<() => void>(), []);
  const onWrite = useCallback((f: () => void) => {
    writes.add(f);
    return () => void writes.delete(f);
  }, [writes]);
  const events = useMemo(() => new Set<() => void>(), []);
  const onEvent = useCallback((f: () => void) => {
    events.add(f);
    return () => void events.delete(f);
  }, [events]);
  const persist = useMemo(() => new PersistStore(person?.sub ?? "me"), [person?.sub]);
  const client = useMemo(
    () =>
      new Client({
        base,
        locale: () => env.get().locale as string,
        timeZone: env.get().timeZone as string,
        fetch: props.fetch,
        onReach: (ok) => connectivity.set(!ok),
        onWrite: () => writes.forEach((f) => f()),
        onEvent: () => events.forEach((f) => f()),
        onSignedOut: () => {
          widthStore.clear();
          persist.clear();
          setSignedOut(true);
        },
      }),
    [base, env, connectivity, props.fetch, writes, events, persist],
  );
  const cache = useMemo(() => props.cache ?? idbCache(person?.sub ?? "me", app.id), [props.cache, person?.sub, app.id]);
  // the window, the colour scheme and reduced motion feed `env`
  const [reduced, setReduced] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const dark = matchMedia("(prefers-color-scheme: dark)");
    const rm = matchMedia("(prefers-reduced-motion: reduce)");
    const scheme = () => {
      const forced = document.documentElement.dataset.theme;
      env.set({ colorScheme: forced === "dark" || (forced !== "light" && dark.matches) ? "dark" : "light" });
    };
    const motion = () => {
      setReduced(rm.matches);
      env.set({ reducedMotion: rm.matches });
    };
    scheme();
    motion();
    dark.addEventListener("change", scheme);
    rm.addEventListener("change", motion);
    // the window until the screen in front measures its body (screen.tsx `useBodySize`)
    env.setSize(window.innerWidth, window.innerHeight);
    // `env.notifications` (revision 4): asked by `allowNotifications`, changed in the browser's settings
    const perm = () => env.set({ notifications: notificationState() });
    perm();
    document.addEventListener("visibilitychange", perm);
    let status: PermissionStatus | null = null;
    void navigator.permissions?.query({ name: "notifications" as PermissionName }).then((s) => {
      status = s;
      s.addEventListener("change", perm);
    }, () => {});
    return () => {
      dark.removeEventListener("change", scheme);
      rm.removeEventListener("change", motion);
      document.removeEventListener("visibilitychange", perm);
      status?.removeEventListener("change", perm);
    };
  }, [env]);
  useEffect(() => {
    env.set({ offline: connectivity.offline });
    return connectivity.subscribe((off) => env.set({ offline: off }));
  }, [env, connectivity]);

  const value = useMemo<AppValue>(() => ({ client, cache, env, connectivity, rtl, reducedMotion: reduced, mapStyle: props.mapStyle, persist, onWrite, onEvent }), [client, cache, env, connectivity, rtl, reduced, props.mapStyle, persist, onWrite, onEvent]);

  return (
    <AppContext.Provider value={value}>
      <div className="ow-root" ref={rootRef} dir={lang.dir}>
        <Shell {...props} signedOut={signedOut} />
      </div>
    </AppContext.Provider>
  );
}

// -------------------------------------------------------------------------------------------------

function Shell({ entry, app, person, signedOut, accessory, live }: AdaptiveAppProps & { signedOut: boolean }) {
  const { client, cache, env, connectivity } = useAppValue();
  const stepUp = useMemo(() => new StepUp(typeof sessionStorage === "undefined" ? null : sessionStorage, (u) => location.assign(u)), []);
  const resumed = useRef<ReturnType<StepUp["resume"]> | undefined>(undefined);
  if (resumed.current === undefined) resumed.current = stepUp.resume();
  const [stack, setStack] = useState<Entry[]>(() => {
    const paths = resumed.current?.stack?.length ? resumed.current.stack : [entry];
    return paths.map((p, i) => ({ id: `e${++uid}`, path: p, present: "push" as const, depth: i, rev: 0 }));
  });
  const [toast1, setToast] = useState<Toast | null>(null);
  const [confirm, setConfirm] = useState<ConfirmReq | null>(null);
  const [searchSlot, setSearchSlot] = useState<HTMLElement | null>(null);
  const [topSlot, setTopSlot] = useState<HTMLElement | null>(null);
  const [bottomSlot, setBottomSlot] = useState<HTMLElement | null>(null);
  const wide = !useCompact();
  // the accent of each page screen that sets one: a sheet over it takes it too
  const [accents, setAccents] = useState<Record<string, Record<string, string> | null>>({});
  const onAccent = useCallback((id: string, v: Record<string, string> | null) => setAccents((m) => (JSON.stringify(m[id] ?? null) === JSON.stringify(v) ? m : { ...m, [id]: v })), []);
  const ctrls = useRef(new Map<string, ScreenController>());
  const stackRef = useRef(stack);
  stackRef.current = stack;
  const reducedMotion = env.get().reducedMotion === true;

  // browser history: each pushed page is an entry, so the back button pops it
  useEffect(() => {
    history.replaceState({ ow: stackRef.current.filter((e) => e.present === "push").length - 1 }, "");
    const pop = (e: PopStateEvent) => {
      const n = typeof e.state?.ow === "number" ? e.state.ow : 0;
      setStack((s) => (s.some((x) => x.depth > n) ? s.filter((x) => x.depth <= n) : s));
    };
    window.addEventListener("popstate", pop);
    return () => window.removeEventListener("popstate", pop);
  }, []);

  // one toast at a time: a new one replaces the last (README § 4.5)
  const toast = useCallback<Host["toast"]>((message, style = "info", opts) => {
    setToast({ id: ++uid, message, style, action: opts?.action, duration: opts?.duration ?? (opts?.action ? 6000 : 4000) });
  }, []);

  const copy = useCallback(async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      document.execCommand("copy");
      ta.remove();
    }
  }, []);

  const push = useCallback(
    async (to: string, present: Present, from: Entry | null) => {
      if (!isLocalPath(to)) return;
      let cached: CachedScreen | null | undefined;
      if (connectivity.offline) {
        cached = await cache.get(to);
        if (!cached) return toast(t("ui.offline.action", "You're offline"), "error");
      }
      setStack((s) => {
        const top = s[s.length - 1];
        if (present === "replace") {
          const at = from ? s.findIndex((e) => e.id === from.id) : s.length - 1;
          if (at < 0) return s;
          const e = s[at]!;
          return [...s.slice(0, at), { ...e, id: `e${++uid}`, path: to, doc: undefined, cached, rev: e.rev + 1 }, ...s.slice(at + 1)];
        }
        const pushes = s.filter((e) => e.present === "push").length;
        if (present === "push") {
          history.pushState({ ow: pushes }, "");
          return [...s, { id: `e${++uid}`, path: to, present: "push", depth: pushes, cached, rev: 0 }];
        }
        return [...s, { id: `e${++uid}`, path: to, present: present === "sheet" ? "sheet" : "fullScreen", depth: top?.depth ?? 0, cached, rev: 0 }];
      });
    },
    [cache, connectivity, toast],
  );

  const hostFor = useCallback(
    (e: Entry): Host => ({
      navigate: (to, present) => push(to, present, e),
      back: () => {
        const s = stackRef.current;
        const top = s[s.length - 1];
        if (!top) return;
        if (top.present !== "push") setStack((l) => l.slice(0, -1));
        else if (s.filter((x) => x.present === "push").length > 1) history.back();
      },
      confirm: (opts) => new Promise<boolean>((resolve) => setConfirm({ opts, resolve })),
      toast,
      open: (url) => void window.open(url, "_blank", "noopener,noreferrer"),
      share: async (o) => {
        try {
          if (navigator.share) await navigator.share(o);
          else {
            await copy(o.url ?? o.text ?? "");
            toast(t("ui.copied", "Copied"), "info");
          }
        } catch {
          /* cancelled */
        }
      },
      copy,
      scrollTo: (id, anchor, animate) => document.querySelector(`[data-block-id="${CSS.escape(id)}"]`)?.scrollIntoView({ behavior: animate && !reducedMotion ? "smooth" : "auto", block: anchor, inline: "nearest" }),
      stepUp: async (_reason, resume) => {
        const paths = stackRef.current.filter((x) => x.present === "push").map((x) => x.path);
        return stepUp.ensure({ stack: paths, actions: resume.actions, scope: sanitize(resume.scope), block: resume.block }, location.pathname + location.search);
      },
      replaceScreen: (body) => {
        const check = judge(body, JSON.stringify(body).length);
        if (!check.ok) return toast(t("ui.error.generic", "Something went wrong"), "error");
        setStack((l) => l.map((x) => (x.id === e.id ? { ...x, doc: body as unknown as ScreenDocument, rev: x.rev + 1 } : x)));
      },
    }),
    [push, toast, copy, stepUp, reducedMotion],
  );

  // a step-up that came back: its action runs once, on the screen it interrupted
  const onController = useCallback(
    (id: string, c: ScreenController | null) => {
      if (!c) return void ctrls.current.delete(id);
      ctrls.current.set(id, c);
      const r = resumed.current;
      const top = stackRef.current[stackRef.current.length - 1];
      if (r && top && top.id === id) {
        resumed.current = null;
        void runActions(r.actions, { ctrl: c, client, host: hostFor(top), env, connectivity, extra: r.scope as Record<string, Json>, block: r.block });
      }
    },
    [client, env, connectivity, hostFor],
  );

  const pushes = stack.filter((e) => e.present === "push");
  const topPush = pushes[pushes.length - 1];
  const overlays = stack.filter((e) => e.present !== "push");
  const topId = stack[stack.length - 1]?.id;

  if (signedOut) return <SignedOut app={app} />;
  return (
    <div className="ow-shell">
      <div className="ow-top">
        <a className="ow-brand" href="/" aria-label={app.name}>
          <img src={app.icon ?? "/icon.svg"} alt="" width={30} height={30} onError={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} />
          <span>{app.name}</span>
        </a>
        <div className="ow-top-gap" />
        <div className="ow-search-slot" ref={setSearchSlot} />
        <div className="ow-accessory-slot is-top" ref={setTopSlot} />
        {person ? <Avatar person={person} /> : null}
      </div>
      <div className="ow-main">
        <div className="ow-accessory-slot is-bottom" ref={setBottomSlot} />
        {pushes.map((e) => (
          <EntryView key={`${e.id}:${e.rev}`} entry={e} hidden={e !== topPush || overlays.length > 0 && false} active={e === topPush && overlays.length === 0} hostFor={hostFor} canBack={pushes.length > 1} mode="page" searchSlot={searchSlot} onController={onController} visibleTop={e === topPush} onAccent={onAccent} />
        ))}
      </div>
      {live && stack.length ? <LiveHost path={live} entry={entry} host={hostFor(stack[stack.length - 1]!)} top={stack[stack.length - 1]!.path} screens={topId ?? ""} /> : null}
      {accessory ? <Accessory path={accessory} host={hostFor(stack[stack.length - 1] ?? { id: "", path: entry, present: "push", depth: 0, rev: 0 })} top={topSlot} bottom={bottomSlot} wide={wide} retry={stack.length} /> : null}
      {overlays.map((e) => (
        <Modal key={`${e.id}:${e.rev}`} open onClose={() => hostFor(e).back()} className={e.present === "sheet" ? "ow-sheet" : "ow-fullscreen"} style={accents[topPush?.id ?? ""] ?? undefined}>
          <EntryView entry={e} hidden={false} active={e.id === topId} hostFor={hostFor} canBack mode="sheet" searchSlot={null} onController={onController} visibleTop measure={e.present === "fullScreen"} fullScreen={e.present === "fullScreen"} />
        </Modal>
      ))}
      <Toasts>
        {toast1 ? <ToastView key={toast1.id} toast={toast1} onClose={() => setToast((c) => (c?.id === toast1.id ? null : c))} /> : null}
      </Toasts>
      <Modal open={!!confirm} onClose={() => { confirm?.resolve(false); setConfirm(null); }} className="ow-alert">
        {confirm ? (
          <>
            <h2 className="ow-alert-title">{confirm.opts.title}</h2>
            {confirm.opts.message ? <p className="ow-alert-msg">{confirm.opts.message}</p> : null}
            <div className="ow-alert-buttons">
              <button type="button" className="ow-btn is-secondary" onClick={() => { confirm.resolve(false); setConfirm(null); }}>{confirm.opts.cancel || t("ui.cancel", "Cancel")}</button>
              <button type="button" autoFocus className={`ow-btn ${confirm.opts.role === "destructive" ? "is-destructive" : "is-primary"}`} onClick={() => { confirm.resolve(true); setConfirm(null); }}>{confirm.opts.confirm || t("ui.ok", "OK")}</button>
            </div>
          </>
        ) : null}
      </Modal>
    </div>
  );
}

/** The scope a step-up keeps across the round trip: JSON only. */
function sanitize(scope: Record<string, Json>): Record<string, Json> {
  const out: Record<string, Json> = {};
  for (const k of ["event", "form", "item", "index", "box", "value", "result"]) if (k in scope) out[k] = scope[k]!;
  for (const [k, v] of Object.entries(scope)) if (!(k in out) && !["state", "data", "status", "params", "env"].includes(k)) out[k] = v;
  try {
    return JSON.parse(JSON.stringify(out)) as Record<string, Json>;
  } catch {
    return {};
  }
}

import { useContext } from "react";
import { AppContext as AC } from "./context.tsx";
function useAppValue(): AppValue {
  const v = useContext(AC);
  if (!v) throw new Error("outside <AdaptiveApp>");
  return v;
}

// ---- loading one screen --------------------------------------------------------------------------

type Loaded =
  | { s: "loading" }
  | { s: "ready"; doc: ScreenDocument; cached: CachedScreen | null }
  | { s: "error"; message: string }
  | { s: "version" }
  | { s: "size" };

function EntryView(p: {
  entry: Entry;
  hidden: boolean;
  active: boolean;
  hostFor: (e: Entry) => Host;
  canBack: boolean;
  mode: "page" | "sheet";
  searchSlot: HTMLElement | null;
  onController: (id: string, c: ScreenController | null) => void;
  visibleTop: boolean;
  onAccent?: (id: string, v: Record<string, string> | null) => void;
  measure?: boolean;
  fullScreen?: boolean;
}) {
  const { client, cache } = useAppValue();
  const { entry } = p;
  const [state, setState] = useState<Loaded>(entry.doc ? { s: "ready", doc: entry.doc, cached: entry.cached ?? null } : { s: "loading" });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (entry.doc) return;
    let live = true;
    setState({ s: "loading" });
    void (async () => {
      try {
        const res = await client.request(entry.path);
        if (!live) return;
        if (!res.ok) {
          const m = isMap(res.body) && typeof res.body.error === "string" ? res.body.error : t("ui.error.generic", "Something went wrong");
          return setState({ s: "error", message: m });
        }
        const v = judge(res.body, JSON.stringify(res.body).length);
        if (!v.ok) return setState({ s: v.why === "size" ? "size" : v.why === "version" ? "version" : "error", message: t("ui.error.generic", "Something went wrong") } as Loaded);
        const doc = res.body as unknown as ScreenDocument;
        const cached = await cache.get(entry.path);
        if (doc.cache !== false && !doc.data) await cache.put(entry.path, { doc, data: {}, updatedAt: new Date().toISOString().replace(/\.\d{3}Z$/, "Z") });
        setState({ s: "ready", doc, cached });
      } catch (e) {
        if (!live) return;
        if (e instanceof NetworkError) {
          const cached = await cache.get(entry.path);
          if (!cached) return setState({ s: "error", message: t("ui.error.unreachable", "Couldn't reach {app}", { app: String(client.headers()["X-OwnWing-UI"] && "") }) });
          return setState({ s: "ready", doc: cached.doc, cached });
        }
        setState({ s: "error", message: e instanceof RefusedError ? e.message : t("ui.error.generic", "Something went wrong") });
      }
    })();
    return () => {
      live = false;
    };
  }, [client, cache, entry.path, entry.doc, attempt]);
  const host = useMemo(() => p.hostFor(entry), [p, entry]);
  const onCtrl = useCallback((c: ScreenController | null) => p.onController(entry.id, c), [p, entry.id]);
  const { onAccent } = p;
  const accent = useCallback((v: Record<string, string> | null) => onAccent?.(entry.id, v), [onAccent, entry.id]);
  return (
    <div className="ow-entry" hidden={p.hidden} aria-hidden={p.hidden || undefined}>
      {state.s === "ready" ? (
        <ScreenView doc={state.doc} path={entry.path} host={host} cached={state.cached} mode={p.mode} active={p.active} searchSlot={p.searchSlot} canBack={p.canBack} onController={onCtrl} onAccent={accent} measure={p.measure} fullScreen={p.fullScreen} />
      ) : state.s === "loading" ? (
        <div className="ow-center" role="status" aria-label={t("ui.loading", "Loading")}><span className="ow-spinner" /></div>
      ) : state.s === "error" ? (
        <div className="ow-center">
          <Icon name="error" size={40} style={{ color: "var(--ink-3)" }} />
          <p className="ow-center-msg">{state.message}</p>
          <button type="button" className="ow-btn is-secondary" onClick={() => setAttempt((n) => n + 1)}>{t("ui.retry", "Try again")}</button>
          {p.mode === "sheet" ? <button type="button" className="ow-btn is-plain" onClick={() => host.back()}>{t("ui.close", "Close")}</button> : null}
        </div>
      ) : (
        <div className="ow-center">
          <div className="ow-unknown is-big" role="note">
            <span>{state.s === "size" ? t("ui.tooLarge", "This screen is too large") : t("ui.updateApp", "Update the app to open this")}</span>
            {state.s === "version" ? <button type="button" className="ow-link" onClick={() => location.reload()}>{t("ui.unknown.update", "Update")}</button> : null}
          </div>
        </div>
      )}
    </div>
  );
}

// ---- the signed-out screen and the avatar --------------------------------------------------------

function SignedOut({ app }: { app: AppInfo }) {
  return (
    <div className="ow-signedout">
      <div className="ow-card-big">
        <img src={app.icon ?? "/icon.svg"} alt="" width={56} height={56} />
        <h1>{t("ui.signedOut.title", "You're signed out")}</h1>
        <p>{t("ui.signedOut.body", "Sign in with OwnWing ID to open {app}.", { app: app.name })}</p>
        <a className="ow-btn is-primary" href={`/auth/login?next=${encodeURIComponent(location.pathname + location.search)}`}>{t("ui.signIn", "Sign in")}</a>
      </div>
    </div>
  );
}

function Avatar({ person }: { person: PersonInfo }) {
  const menu = useMenuState();
  const { cache, persist } = useAppValue();
  const initials = (person.name.split(/\s+/).filter(Boolean).slice(0, 2).map((w) => [...w][0]).join("") || [...person.username][0] || "?").toUpperCase();
  return (
    <>
      <button type="button" className="ow-avatar" aria-label={person.name || person.username} aria-haspopup="menu" aria-expanded={!!menu.anchor} onClick={(e) => menu.openAt({ el: e.currentTarget })}>
        {initials}
      </button>
      {menu.anchor ? (
        <Menu
          anchor={menu.anchor}
          onClose={menu.close}
          items={[
            { label: person.name || person.username, disabled: true },
            { label: t("ui.account", "Your OwnWing account"), icon: "external", action: "account" as never },
            { divider: true, label: "" },
            { label: t("ui.signOut", "Sign out"), icon: "power", action: "signout" as never },
          ]}
          onPick={(a) => {
            menu.close();
            // the app's own routes (ownwing-extension-signin): the account is OwnWing ID's, logout ends this app's session
            if ((a as unknown) === "account") window.open("/auth/account", "_blank", "noopener");
            else if ((a as unknown) === "signout")
              void (async () => {
                await cache.clear(); // signing out deletes the person's cache (README § 12) and persisted state (§ 7)
                persist?.clear();
                await fetch("/auth/logout", { method: "POST", headers: { "X-OwnWing-UI": "1" }, credentials: "same-origin" }).catch(() => {});
                location.assign("/");
              })();
          }}
        />
      ) : null}
    </>
  );
}

void MEDIA_TYPE; void paramsOf; void tr;

/** The toasts' region, above every presentation: it moves into the modal dialog in front (a sheet, a full-screen or
 * ambient screen, an alert: the top layer, where the page outside is inert), else it sits in the shell. One element
 * moved, never remounted, so a toast keeps its time and focus. */
function Toasts({ children }: { children: ReactNode }) {
  const [el] = useState(() => {
    const d = document.createElement("div");
    d.className = "ow-toasts";
    d.setAttribute("role", "region");
    d.setAttribute("aria-label", t("ui.notifications", "Notifications"));
    return d;
  });
  const home = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const place = () => {
      const into = frontModal() ?? home.current?.parentElement;
      if (into && el.parentElement !== into) into.appendChild(el);
    };
    place();
    const off = watchModals(place);
    return () => {
      off();
      el.remove();
    };
  }, [el]);
  return (
    <>
      <span ref={home} hidden />
      {createPortal(children, el)}
    </>
  );
}

/** The toast: its message, an optional button (Undo) that runs its action and closes it; the time stops while it is hovered or focused. */
function ToastView({ toast, onClose }: { toast: Toast; onClose: () => void }) {
  const left = useRef(toast.duration);
  const since = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const start = useCallback(() => {
    clearTimeout(timer.current);
    since.current = Date.now();
    timer.current = setTimeout(onClose, left.current);
  }, [onClose]);
  const pause = useCallback(() => {
    if (!timer.current) return;
    clearTimeout(timer.current);
    timer.current = undefined;
    left.current = Math.max(1000, left.current - (Date.now() - since.current));
  }, []);
  useEffect(() => {
    start();
    return () => clearTimeout(timer.current);
  }, [start]);
  return (
    <div className={`ow-toast is-${toast.style}${toast.action ? " has-action" : ""}`} role={toast.style === "error" ? "alert" : "status"} onPointerEnter={pause} onPointerLeave={start} onFocus={pause} onBlur={start}>
      <span>{toast.message}</span>
      {toast.action ? (
        <button type="button" className="ow-toast-action" onClick={() => { const a = toast.action!; onClose(); a.run(); }}>
          {toast.action.label}
        </button>
      ) : null}
    </div>
  );
}
