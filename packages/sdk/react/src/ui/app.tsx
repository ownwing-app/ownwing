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
import { screenLocale, setLocale, t, tr } from "../i18n/index.ts";
import { LanguageNotice } from "../i18n/LanguageNotice.tsx";
import { localeInfo, speaksTags } from "../i18n/runtime.ts";
import { PersistStore } from "../runtime/persist.ts";
import { Accessory } from "./accessory.tsx";
import { LiveHost } from "./live.tsx";
import { AppContext, type AppValue } from "./context.tsx";
import { ScreenView } from "./screen.tsx";
import { Modal, frontModal, watchModals } from "./overlays.tsx";
import { useCompact } from "./compact.ts";
import { Icon } from "./icons.tsx";
import { Menu, useMenuState } from "./menu.tsx";
import { PlacesContext, type PlacesHost } from "./places.tsx";
import { NotificationsBell, NotificationsPage, NotificationsPlace, useFeed } from "./notifications.tsx";
import type { Feed } from "../runtime/notifications.ts";
import { toggleSidebar, useSidebar } from "../runtime/sidebar.ts";
import "./register.ts";
import { widthStore } from "../runtime/table.ts";

export interface AppInfo {
  id: string;
  name: string;
  /** the extension's colour (`launcher.color`): the accent */
  color: string;
  /** the app's mark, a path on its own address (default `/icon.svg`) */
  icon?: string;
  /** what it speaks besides English (the manifest's `languages`, BCP 47 tags); absent: English only */
  languages?: readonly string[];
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
  /** the language the person chose at OwnWing (BCP 47); absent = automatic, the browser's. One the app doesn't
   * speak: its screens are in English, and a notice says so */
  locale?: string;
  /** where the extension answers; "" (default) is this origin */
  base?: string;
  /** the install's basemap (a MapLibre style URL), for `map` blocks */
  mapStyle?: string;
  /** the manifest's `ui.accessory`: a small screen drawn on every screen of the extension (README § 2.1, revision 3) */
  accessory?: string;
  /** the manifest's `ui.live`: the live document (README § 2.2, revision 4): the tab's title, alerts, the focus sound */
  live?: string;
  /** it posts notifications (its manifest's `notifications`): the frame's Notifications place, read from its
   * `/api/notifications` relay (ui/notifications.tsx; packages/contracts/notifications/README.md) */
  notifications?: boolean;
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
  const speaks = useMemo(() => speaksTags(app.languages), [app.languages]);
  const code = screenLocale(props.locale, speaks);
  const [lang, setLang] = useState(() => ({ dir: "ltr" as "ltr" | "rtl", tag: localeInfo(code).bcp47 }));
  useEffect(() => {
    let live = true;
    void setLocale(code).then((tt) => {
      if (!live) return;
      document.documentElement.lang = tt.lang;
      document.documentElement.dir = tt.dir;
      setLang({ dir: tt.dir, tag: tt.lang });
    });
    return () => {
      live = false;
    };
  }, [code]);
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

function Shell(props: AdaptiveAppProps & { signedOut: boolean }) {
  const { client } = useAppValue();
  if (!props.notifications) return <ShellIn {...props} feed={null} />;
  return <ShellWithNotifications {...props} client={client} />;
}

/** The shell of an extension that posts notifications: its feed polls while the page is open. */
function ShellWithNotifications({ client, ...props }: AdaptiveAppProps & { signedOut: boolean; client: Client }) {
  const feed = useFeed(client, props.app.name);
  return <ShellIn {...props} feed={feed} />;
}

function ShellIn({ entry, app, person, locale, signedOut, accessory, live, feed }: AdaptiveAppProps & { signedOut: boolean; feed: Feed | null }) {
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
  // the places (app-shell.md): the first page's tabs claim the sidebar; until they do, the last visit's answer (no jump)
  const placesKey = `ownwing-places:${app.id}`;
  const [places, setPlaces] = useState<{ on: boolean; settings?: () => void }>(() => {
    try {
      return { on: localStorage.getItem(placesKey) === "1" };
    } catch {
      return { on: false };
    }
  });
  const claim = useCallback((on: boolean, settings?: () => void) => {
    setPlaces((p) => (p.on === on && p.settings === settings ? p : { on, settings }));
    try {
      localStorage.setItem(placesKey, on ? "1" : "0");
    } catch {
      /* private mode */
    }
  }, [placesKey]);
  const claimed = places.on;
  const [placesSlot, setPlacesSlot] = useState<HTMLElement | null>(null);
  const peek = useSidebarPeek(useSidebar() === "open" || !wide);
  // ⌘\ / Ctrl+\ opens and closes the sidebar (not while typing)
  useEffect(() => {
    if (!wide || !claimed) return;
    const k = (e: KeyboardEvent) => {
      if (e.key !== "\\" || !(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return;
      const el = e.target as HTMLElement | null;
      if (el && (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) || el.isContentEditable)) return;
      e.preventDefault();
      toggleSidebar();
    };
    document.addEventListener("keydown", k);
    return () => document.removeEventListener("keydown", k);
  }, [wide, claimed]);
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
  const covered = pushes.length > 1;
  const placesHost = useMemo<PlacesHost>(
    () => ({ slot: wide ? placesSlot : null, claim, covered, toRoot: () => history.go(-(stackRef.current.filter((x) => x.present === "push").length - 1)) }),
    [wide, placesSlot, claim, covered],
  );

  // the Notifications page (feed: the extension posts them): over the pages, an entry in the browser's history so Back closes it
  const [notesOpen, setNotesOpen] = useState(false);
  useEffect(() => {
    const pop = (e: PopStateEvent) => setNotesOpen(e.state?.owNotes === 1);
    window.addEventListener("popstate", pop);
    return () => window.removeEventListener("popstate", pop);
  }, []);
  const openNotes = useCallback(() => {
    if (history.state?.owNotes === 1) return;
    history.pushState({ ow: stackRef.current.filter((x) => x.present === "push").length - 1, owNotes: 1 }, "");
    setNotesOpen(true);
  }, []);
  const closeNotes = useCallback(() => {
    if (history.state?.owNotes === 1) history.back();
    else setNotesOpen(false);
  }, []);
  // choosing one of the app's places closes it
  const onSideClick = useCallback((e: React.MouseEvent) => {
    if (e.target instanceof Element && e.target.closest('[role="tab"]')) closeNotes();
  }, [closeNotes]);

  if (signedOut) return <SignedOut app={app} />;
  const sideShown = wide && claimed;
  const notes = !!feed && notesOpen;
  return (
    <div className={`ow-shell${sideShown ? " has-side" : ""}${notes ? " is-notes" : ""}`}>
      <div className="ow-top">
        <div className="ow-brand-pill">
          <a className="ow-brand" href="/" aria-label={t("ui.home", "{app}, home", { app: app.name })}>
            <img src={app.icon ?? "/icon.svg"} alt="" width={30} height={30} onError={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} />
            <span>{app.name}</span>
          </a>
          {sideShown ? <SideToggle /> : null}
        </div>
        <div className="ow-top-gap" />
        <div className="ow-search-slot" ref={setSearchSlot} />
        <div className="ow-accessory-slot is-top" ref={setTopSlot} />
        {feed && !sideShown ? <NotificationsBell feed={feed} on={notes} onOpen={notes ? closeNotes : openNotes} /> : null}
        {person && !sideShown ? <Avatar person={person} settings={places.settings} /> : null}
      </div>
      {wide ? (
        <aside className="ow-side" id="sidebar" ref={peek.ref} data-peek={peek.on || undefined} hidden={!sideShown}>
          <nav className="ow-side-nav" aria-label={t("ui.places", "Places")} onClick={feed ? onSideClick : undefined}>
            <div className="ow-side-places" ref={setPlacesSlot} />
            {feed && sideShown ? <NotificationsPlace feed={feed} on={notes} onOpen={openNotes} /> : null}
          </nav>
          {person && sideShown ? (
            <div className="ow-side-foot">
              <Avatar person={person} settings={places.settings} pill />
            </div>
          ) : null}
        </aside>
      ) : null}
      <div className="ow-main">
        <div className="ow-accessory-slot is-bottom" ref={setBottomSlot} />
        {pushes.map((e) => (
          <EntryView key={`${e.id}:${e.rev}`} entry={e} hidden={e !== topPush || notes} active={e === topPush && overlays.length === 0 && !notes} hostFor={hostFor} canBack={pushes.length > 1} mode="page" searchSlot={searchSlot} onController={onController} visibleTop={e === topPush} onAccent={onAccent} places={e === pushes[0] ? placesHost : undefined} />
        ))}
        {notes ? (
          <div className="ow-entry">
            <NotificationsPage feed={feed!} app={app} confirm={hostFor(stack[stack.length - 1] ?? { id: "", path: entry, present: "push", depth: 0, rev: 0 }).confirm} onBack={sideShown ? undefined : closeNotes} />
          </div>
        ) : null}
      </div>
      {live && stack.length ? <LiveHost path={live} entry={entry} host={hostFor(stack[stack.length - 1]!)} top={stack[stack.length - 1]!.path} screens={topId ?? ""} /> : null}
      {accessory ? <Accessory path={accessory} host={hostFor(stack[stack.length - 1] ?? { id: "", path: entry, present: "push", depth: 0, rev: 0 })} top={topSlot} bottom={bottomSlot} wide={wide} retry={stack.length} /> : null}
      {overlays.map((e) => (
        <Modal key={`${e.id}:${e.rev}`} open onClose={() => hostFor(e).back()} className={e.present === "sheet" ? "ow-sheet" : "ow-fullscreen"} style={accents[topPush?.id ?? ""] ?? undefined}>
          <EntryView entry={e} hidden={false} active={e.id === topId} hostFor={hostFor} canBack mode="sheet" searchSlot={null} onController={onController} visibleTop measure={e.present === "fullScreen"} fullScreen={e.present === "fullScreen"} />
        </Modal>
      ))}
      <LanguageNotice app={app.name} chosen={locale} speaks={speaksTags(app.languages)} />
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
  /** the first page of the stack: its tabs are the shell's places */
  places?: PlacesHost;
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
        <PlacesContext.Provider value={p.places ?? null}>
          <ScreenView doc={state.doc} path={entry.path} host={host} cached={state.cached} mode={p.mode} active={p.active} searchSlot={p.searchSlot} canBack={p.canBack} onController={onCtrl} onAccent={accent} measure={p.measure} fullScreen={p.fullScreen} />
        </PlacesContext.Provider>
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
        <p>{t("ui.signedOut.body", "Sign in with OwnWing to open {app}.", { app: app.name })}</p>
        <a className="ow-btn is-primary" href={`/auth/login?next=${encodeURIComponent(location.pathname + location.search)}`}>{t("ui.signIn", "Sign in")}</a>
      </div>
    </div>
  );
}

/** The first letters of the first and last names, else the username's first letter (app-shell.md § The avatar). */
function initials(person: PersonInfo): string {
  const words = person.name.split(/\s+/).filter(Boolean);
  const picked = words.length > 1 ? [words[0]!, words[words.length - 1]!] : words;
  return (picked.map((w) => [...w][0]!.toUpperCase()).join("") || [...person.username][0]?.toUpperCase() || "?");
}

/** The avatar and its menu, the same in every OwnWing app: who you are, Settings (the app's Settings place, if it has
 * one), Your OwnWing account and All apps (new tabs, through the app's own `/auth/account` and `/auth/apps`), Sign
 * out. `pill`: the sidebar's foot (avatar, name, @username), opening toward the page; else the round avatar, opening down. */
function Avatar({ person, settings, pill = false }: { person: PersonInfo; settings?: () => void; pill?: boolean }) {
  const menu = useMenuState();
  const { cache, persist } = useAppValue();
  const name = person.name || person.username;
  const label = t("ui.account.named", "Your account: {name}", { name });
  const open = (e: React.MouseEvent<HTMLButtonElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const rtl = getComputedStyle(e.currentTarget).direction === "rtl";
    // the sidebar's pill opens beside itself, toward the page, its foot on the pill's
    menu.openAt(pill ? { x: rtl ? r.left - 254 : r.right + 14, y: r.bottom - 8 } : { el: e.currentTarget });
  };
  const newTab = t("ui.new_tab", "Opens in a new tab");
  return (
    <>
      {pill ? (
        <button type="button" className="ow-user-pill" aria-label={label} aria-haspopup="menu" aria-expanded={!!menu.anchor} onClick={open}>
          <span className="ow-avatar-dot">{initials(person)}</span>
          <span className="ow-user-text">
            <span className="ow-user-name">{name}</span>
            <bdi className="ow-user-handle" dir="ltr">@{person.username}</bdi>
          </span>
        </button>
      ) : (
        <button type="button" className="ow-avatar" aria-label={label} aria-haspopup="menu" aria-expanded={!!menu.anchor} onClick={open}>
          <span className="ow-avatar-dot">{initials(person)}</span>
        </button>
      )}
      {menu.anchor ? (
        <Menu
          anchor={menu.anchor}
          onClose={menu.close}
          items={[
            { label: name, detail: `@${person.username}` },
            ...(settings ? [{ label: t("ui.settings", "Settings"), icon: "settings", action: "settings" as never }] : []),
            { label: t("ui.account", "Your OwnWing account"), icon: "person", action: "account" as never, hint: newTab },
            { label: t("ui.all_apps", "All apps"), icon: "grid", action: "apps" as never, hint: newTab },
            { divider: true, label: "" },
            { label: t("ui.signOut", "Sign out"), icon: "power", action: "signout" as never, destructive: true },
          ]}
          onPick={(a) => {
            menu.close();
            const what = a as unknown as string;
            // the app's own routes (ownwing-extension-signin): the account and the launcher are OwnWing's, logout ends this app's session
            if (what === "settings") settings?.();
            else if (what === "account") window.open("/auth/account", "_blank", "noopener");
            else if (what === "apps") window.open("/auth/apps", "_blank", "noopener");
            else if (what === "signout")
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

/** The brand pill's sidebar toggle: its icon says what it will do (collapse, or expand). */
function SideToggle() {
  const open = useSidebar() === "open";
  const label = open ? t("ui.sidebar.hide", "Hide the sidebar") : t("ui.sidebar.show", "Show the sidebar");
  return (
    <button type="button" className="ow-side-toggle" onClick={toggleSidebar} aria-expanded={open} aria-controls="sidebar" aria-label={label} title={label}>
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden className="ow-mirror">
        <rect x="3" y="4" width="18" height="16" rx="4" />
        <path d="M9 4v16" />
        <path d={open ? "M15.5 10 13.5 12l2 2" : "M13.5 10l2 2-2 2"} />
      </svg>
    </button>
  );
}

/** A peek while closed (app-shell.md): a hovering pointer resting 150 ms on the rail, or keyboard focus entering it,
 * opens it over the page (`data-peek`; the page doesn't move, the stored choice doesn't change). It closes 250 ms after
 * the pointer leaves, when focus leaves, on Escape, or once a place is chosen. No peek on touch screens. */
function useSidebarPeek(open: boolean) {
  const ref = useRef<HTMLElement | null>(null);
  const [on, setOn] = useState(false);
  useEffect(() => {
    const side = ref.current;
    if (!side || open) return;
    const canPeek = () => matchMedia("(hover: hover) and (pointer: fine)").matches;
    let shown = false;
    let timer = 0;
    let hovered = false;
    let keyed = false;
    let quiet = false;
    const show = (next: boolean) => {
      clearTimeout(timer);
      if (next === shown) return;
      shown = next;
      setOn(next);
    };
    const menuOpen = () => !!side.querySelector('[aria-expanded="true"]');
    const idle = () => !hovered && !keyed && !menuOpen();
    const enter = (e: PointerEvent) => {
      if (e.pointerType !== "mouse" || !canPeek()) return;
      hovered = true;
      quiet = false;
      clearTimeout(timer);
      if (!shown) timer = window.setTimeout(() => show(true), 150);
    };
    const leave = (e: PointerEvent) => {
      if (e.pointerType !== "mouse") return;
      hovered = false;
      quiet = false;
      clearTimeout(timer);
      if (shown && idle()) timer = window.setTimeout(() => idle() && show(false), 250);
    };
    const focusIn = (e: FocusEvent) => {
      if (!(e.target instanceof HTMLElement) || !e.target.matches(":focus-visible") || !canPeek()) return;
      keyed = true;
      if (!quiet) show(true);
    };
    const focusOut = (e: FocusEvent) => {
      if (e.relatedTarget instanceof Node && side.contains(e.relatedTarget)) return;
      keyed = false;
      quiet = false;
      if (idle()) show(false);
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !shown || menuOpen()) return;
      quiet = true;
      show(false);
    };
    const chose = (e: MouseEvent) => {
      if (!shown || !(e.target instanceof Element) || !e.target.closest('[role="tab"]')) return;
      quiet = true;
      show(false);
    };
    side.addEventListener("pointerenter", enter);
    side.addEventListener("pointerleave", leave);
    side.addEventListener("focusin", focusIn);
    side.addEventListener("focusout", focusOut);
    side.addEventListener("click", chose);
    document.addEventListener("keydown", key);
    return () => {
      clearTimeout(timer);
      side.removeEventListener("pointerenter", enter);
      side.removeEventListener("pointerleave", leave);
      side.removeEventListener("focusin", focusIn);
      side.removeEventListener("focusout", focusOut);
      side.removeEventListener("click", chose);
      document.removeEventListener("keydown", key);
      setOn(false);
    };
  }, [open]);
  return { ref, on: on && !open };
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
