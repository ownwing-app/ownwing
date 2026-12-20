// One screen: its store, its navigation bar (back, title, toolbar), the offline mark, its search
// field (in the shell's top bar) and the body (packages/contracts/ui/README.md §§ 2, 4.4, 12).
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { evaluate, str, type ScreenDocument } from "@ownwing/sdk/ui";
import { runActions, type Host } from "../runtime/actions.ts";
import { ScreenController } from "../runtime/controller.ts";
import { bodyNeedsScroll } from "../runtime/document.ts";
import type { CachedScreen } from "../runtime/cache.ts";
import { ScopeProvider, ScreenContext, useApp, useEval, useEnv, useScreen, useSnapshot } from "./context.tsx";
import { BlockView, ChildLayout } from "./block.tsx";
import { Icon } from "./icons.tsx";
import { Toolbar } from "./toolbar.tsx";
import { useRun } from "./frame.tsx";
import { truthyJson } from "../runtime/values.ts";
import { t } from "../i18n/index.ts";
import { checkFill, inkOn } from "@ownwing/sdk/ui";
import { color } from "../runtime/style.ts";
import { resolveColor } from "./appearance.ts";
import { Shortcut, ShortcutContext, ShortcutRegistry, useShortcutListener } from "./shortcuts.tsx";
import { ambientSpec } from "../runtime/ambient.ts";
import { useCompact } from "./compact.ts";
import { tabTitle } from "../runtime/title.ts";
import { Ambient } from "./ambient.tsx";

/** While `on`, the element's size is `env.width`, `height`, `orientation` and `sizeClass` (README § 5.6, § 8.3): the space the screen's body gets. */
export function useBodySize(el: HTMLElement | null, on: boolean) {
  const { env } = useApp();
  useEffect(() => {
    if (!on || !el) return;
    const measure = () => {
      const r = el.getBoundingClientRect();
      if (r.width > 0 || r.height > 0) env.setSize(r.width, r.height);
    };
    measure();
    if (typeof ResizeObserver === "undefined") {
      window.addEventListener("resize", measure);
      return () => window.removeEventListener("resize", measure);
    }
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [el, on, env]);
}

/**
 * The width of the page's centred column (the first block in the body with a `maxWidth`, a few levels down), so the
 * header's title and toolbar sit on that column's edges: a page wider than the 760 column keeps them aligned.
 */
export function useColumnWidth(el: HTMLElement | null, on: boolean): number | null {
  const [width, setWidth] = useState<number | null>(null);
  useEffect(() => {
    if (!on || !el) return;
    const find = (): number | null => {
      let level: Element[] = [el];
      for (let depth = 0; depth < 6 && level.length; depth++) {
        for (const node of level) {
          if (node === el || !(node instanceof HTMLElement)) continue;
          const max = parseFloat(getComputedStyle(node).maxWidth);
          // a page column, not a narrow control inside one
          if (Number.isFinite(max) && max >= 600) return max;
        }
        level = level.flatMap((n) => [...n.children]);
      }
      return null;
    };
    const measure = () => setWidth(find());
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [el, on]);
  return width;
}

/** The CSS variables a screen's `accent` sets (README § 2, revision 3), or null when it has none. */
export function accentVars(value: unknown, scheme: string): Record<string, string> | null {
  if (typeof value !== "string" || !checkFill(value).ok) return null;
  const css = color(value);
  if (!css) return null;
  const resolve = resolveColor(scheme);
  const ink = inkOn(value, resolve, resolve("surface") ?? [255, 255, 255, 1]);
  return { "--accent": css, "--accent-soft": `color-mix(in oklab, ${css} 15%, var(--surface))`, "--accent-ink": ink === "dark" ? "#000" : "#fff" };
}

export interface ScreenViewProps {
  doc: ScreenDocument;
  path: string;
  host: Host;
  cached?: CachedScreen | null;
  mode: "page" | "sheet";
  /** the visible screen of the stack: its search shows, its sources refresh when it comes back */
  active: boolean;
  /** where the shell wants the search field */
  searchSlot?: HTMLElement | null;
  /** can go back (a pushed page with something below it, or a sheet) */
  canBack: boolean;
  onController?: (ctrl: ScreenController | null) => void;
  /** the screen's accent variables when it sets one (sheets over it take them too) */
  onAccent?: (vars: Record<string, string> | null) => void;
  /** its body's size is `env`'s while it is in front (pages and full-screen presentations, not sheets) */
  measure?: boolean;
  /** presented full screen (in a dialog, whose Escape closes it) */
  fullScreen?: boolean;
}

let seq = 0;

export function ScreenView(p: ScreenViewProps) {
  const app = useApp();
  const [ctrl] = useState(() => new ScreenController({ doc: p.doc, path: p.path, client: app.client, cache: app.cache, env: app.env, connectivity: app.connectivity, cached: p.cached, persist: app.persist }));
  const registry = useMemo(() => new ShortcutRegistry(), []);
  useShortcutListener(registry, p.active);
  const screenId = useMemo(() => `s${++seq}`, []);
  const snap = useSnapshot(ctrl);
  const { onController } = p;
  useEffect(() => {
    ctrl.start();
    onController?.(ctrl);
    let live = true;
    void ctrl.ready.then(() => {
      if (live && p.doc.onAppear) void runActions(p.doc.onAppear, { ctrl, client: app.client, host: p.host, env: app.env, connectivity: app.connectivity, extra: {}, block: "onAppear" });
    });
    return () => {
      live = false;
      ctrl.stop();
      onController?.(null);
    };
    // the screen's identity is its controller
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ctrl]);
  useEffect(() => ctrl.setVisible(p.active), [ctrl, p.active]);
  // the clock advances each minute, and when the screen appears (README § 8.3)
  useEffect(() => {
    app.env.tick();
    const h = setInterval(() => app.env.tick(), 60_000);
    return () => clearInterval(h);
  }, [app.env]);
  const value = useMemo(() => ({ ctrl, host: p.host, snap, screenId, active: p.active }), [ctrl, p.host, snap, screenId, p.active]);
  return (
    <ScreenContext.Provider value={value}>
      <ShortcutContext.Provider value={registry}>
        <ScopeProvider scope={{}}>
          <Chrome {...p} registry={registry} />
        </ScopeProvider>
      </ShortcutContext.Provider>
    </ScreenContext.Provider>
  );
}

function Chrome({ doc, host, mode, canBack, searchSlot, active, onAccent, registry, measure, fullScreen }: ScreenViewProps & { registry: ShortcutRegistry }) {
  const run = useRun("shortcuts");
  const x = useEval();
  const env = useEnv();
  const { snap } = useScreen();
  const title = doc.title === undefined ? "" : str(x.val(doc.title));
  const subtitle = doc.subtitle === undefined ? "" : str(x.val(doc.subtitle));
  const large = doc.largeTitle === true;
  useEffect(() => {
    if (active && title) tabTitle.setScreen(title);
  }, [active, title]);
  const accent = useMemo(() => (doc.accent === undefined ? null : accentVars(x.val(doc.accent), String(env.colorScheme ?? "light"))), [doc.accent, x, env.colorScheme]);
  const accentKey = accent ? JSON.stringify(accent) : "";
  useEffect(() => {
    onAccent?.(accent);
    // the vars' text is the identity
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [accentKey, onAccent]);
  const offline = env.offline === true;
  const updated = useMemo(() => {
    const at = Object.values(snap.status).map((s) => s.updatedAt).filter(Boolean).sort().pop();
    return at ?? null;
  }, [snap.status]);
  const [mainEl, setMainEl] = useState<HTMLElement | null>(null);
  const ambient = doc.ambient === undefined ? null : ambientSpec(x.deep(doc.ambient));
  useBodySize(ambient ? null : mainEl, active && measure !== false);
  const column = useColumnWidth(ambient ? null : mainEl, active);
  const shortcuts = (doc.shortcuts ?? []).map((sc, i) => (sc.if === undefined || truthyJson(x.val(sc.if)) ? <Shortcut key={`${i}:${sc.keys}`} keys={sc.keys} run={() => void run(sc.action)} /> : null));
  // an ambient screen (revision 4, README § 2.3): no chrome, its own frame
  if (ambient)
    return (
      <div className="ow-screen is-ambient" style={accent ?? undefined}>
        <Ambient doc={doc} spec={ambient} host={host} active={active && measure !== false} canBack={canBack} inDialog={!!fullScreen} shortcuts={shortcuts} rootRef={(el) => void (registry.root = el)} />
      </div>
    );
  const entries = x.expand([doc.body]);
  const wrapped = entries.length !== 1 || bodyNeedsScroll(entries[0]!.block);
  return (
    <div className={`ow-screen is-${mode}`} style={accent || column ? ({ ...accent, ...(column ? { "--ow-column": `${column}px` } : {}) } as React.CSSProperties) : undefined} ref={(el) => void (registry.root = el)}>
      {shortcuts}
      <header className={`ow-nav${large ? " is-large" : ""}`}>
        {mode === "page" && canBack ? (
          <button type="button" className="ow-tool is-icon ow-back" aria-label={t("ui.back", "Back")} onClick={() => host.back()}>
            <Icon name="chevronStart" size={24} />
          </button>
        ) : null}
        {mode === "sheet" ? (
          <button type="button" className="ow-tool is-icon" aria-label={t("ui.close", "Close")} onClick={() => host.back()}>
            <Icon name="close" size={22} />
          </button>
        ) : null}
        <div className="ow-nav-title">
          <h1>{title}</h1>
          {subtitle ? <p>{subtitle}</p> : null}
        </div>
        <Toolbar items={doc.toolbar} />
      </header>
      {offline ? (
        <div className="ow-offline" role="status">
          <Icon name="wifi" size={16} />
          <span>{updated ? t("ui.offline.updated", "Offline · updated {time}", { time: String(evaluate("formatDate(x, 'datetime')", { x: updated }, env).value ?? updated) }) : t("ui.offline.banner", "Offline")}</span>
        </div>
      ) : null}
      {doc.search && searchSlot && active ? createPortal(<Search search={doc.search} />, searchSlot) : null}
      <main className={`ow-body${wrapped ? " is-wrapped" : ""}`} id={`main-${mode}`} ref={setMainEl}>
        <ChildLayout axis="col" scroll={wrapped ? "y" : undefined}>
          {entries.map((e) => (
            <BlockView key={e.key} entry={e} />
          ))}
        </ChildLayout>
      </main>
    </div>
  );
}

/** The screen's search field: its text goes to `state.<bind>` 300 ms after the last key (README § 2). */
function Search({ search }: { search: NonNullable<ScreenDocument["search"]> }) {
  const { ctrl, host } = useScreen();
  const app = useApp();
  const x = useEval();
  const [text, setText] = useState(String(ctrl.getSnapshot().state[search.bind] ?? ""));
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const input = useRef<HTMLInputElement>(null);
  const push = (v: string) => {
    clearTimeout(timer.current);
    timer.current = setTimeout(() => ctrl.setState(search.bind, v), 300);
  };
  useEffect(() => () => clearTimeout(timer.current), []);
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key === "/" && !(e.target instanceof HTMLElement && /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) && !(e.target as HTMLElement).isContentEditable) {
        e.preventDefault();
        input.current?.focus();
      }
    };
    document.addEventListener("keydown", k);
    return () => document.removeEventListener("keydown", k);
  }, []);
  const placeholder = search.placeholder === undefined ? t("ui.search", "Search") : str(x.val(search.placeholder));
  // the phone's header: a round search button; tapped, the field takes the brand's place until it is left empty
  const compact = useCompact();
  const [open, setOpen] = useState(false);
  const shown = !compact || open || text !== "";
  const formRef = useRef<HTMLFormElement>(null);
  useEffect(() => {
    const top = formRef.current?.closest(".ow-top");
    if (!top || !compact) return;
    top.classList.add("is-searching");
    return () => top.classList.remove("is-searching");
  }, [compact, shown]);
  if (!shown)
    return (
      <button type="button" className="ow-search-btn" aria-label={placeholder} onClick={() => setOpen(true)}>
        <Icon name="search" size={20} />
      </button>
    );
  return (
    <form
      ref={formRef}
      className="ow-search"
      role="search"
      onSubmit={(e) => {
        e.preventDefault();
        clearTimeout(timer.current);
        ctrl.setState(search.bind, text);
        if (search.onSubmit) void runActions(search.onSubmit, { ctrl, client: app.client, host, env: app.env, connectivity: app.connectivity, extra: {}, block: "search" });
      }}
    >
      <Icon name="search" size={18} />
      <input
        ref={input}
        type="search"
        autoFocus={compact && open && !text}
        onBlur={() => { if (!input.current?.value) setOpen(false); }}
        aria-label={placeholder}
        placeholder={placeholder}
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          push(e.target.value);
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            setText("");
            push("");
            setOpen(false);
            input.current?.blur();
          }
        }}
      />
      <kbd aria-hidden>/</kbd>
      {text ? (
        <button type="button" className="ow-clear" aria-label={t("ui.clear", "Clear")} onClick={() => { setText(""); ctrl.setState(search.bind, ""); input.current?.focus(); }}>
          <Icon name="close" size={14} />
        </button>
      ) : null}
    </form>
  );
}
