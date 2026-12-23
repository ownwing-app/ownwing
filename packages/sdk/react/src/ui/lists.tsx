// Ready-made blocks for lists and detail: list, settings, section, row, detail, empty, progress
// (packages/contracts/ui/README.md § 4.3), drawn as OwnWing's grouped rows.
import { createContext, useContext, useRef, useState, type ReactNode } from "react";
import type { Block, Json } from "@ownwing/sdk/ui";
import { str } from "@ownwing/sdk/ui";
import { color } from "../runtime/style.ts";
import { isMap, truthyJson } from "../runtime/values.ts";
import { Frame, useRun } from "./frame.tsx";
import { BlockView, ChildLayout, Kids, Slot, register, type BlockProps } from "./block.tsx";
import { useApp, useEval, useScreen } from "./context.tsx";
import { Icon } from "./icons.tsx";
import { Menu, resolveMenu, useMenuState, type Item } from "./menu.tsx";
import { useSrc } from "./content.tsx";
import { t } from "../i18n/index.ts";
import type { Entry } from "../runtime/expand.ts";

const Kind = createContext<"list" | "settings">("list");

function Group({ entries, header, footer }: { entries: Entry[]; header?: string; footer?: string }) {
  return (
    <section className="ow-group">
      {header ? <h3 className="ow-group-title">{header}</h3> : null}
      {entries.length ? (
        <div className="ow-card" role="list">
          {entries.map((e) => (
            <div className="ow-cell" key={e.key} role="listitem">
              <BlockView entry={e} />
            </div>
          ))}
        </div>
      ) : null}
      {footer ? <p className="ow-group-footer">{footer}</p> : null}
    </section>
  );
}

function Section({ block }: BlockProps) {
  const x = useEval();
  const header = block.header === undefined ? undefined : str(x.val(block.header));
  const footer = block.footer === undefined ? undefined : str(x.val(block.footer));
  return (
    <Frame block={block} className="ow-section-frame">
      <Group entries={x.expand(block.children as Block[])} header={header} footer={footer} />
    </Frame>
  );
}

/** Consecutive blocks that aren't sections share one implicit group; sections are their own. */
export function groupEntries(entries: Entry[]): ReactNode[] {
  const parts: ReactNode[] = [];
  let loose: Entry[] = [];
  const flush = () => {
    if (loose.length) parts.push(<Group key={`g${loose[0]!.key}`} entries={loose} />);
    loose = [];
  };
  for (const e of entries) {
    if (e.block.type === "section") {
      flush();
      parts.push(<BlockView key={e.key} entry={e} />);
    } else loose.push(e);
  }
  flush();
  return parts;
}

function ListLike({ block, kind }: BlockProps & { kind: "list" | "settings" }) {
  const x = useEval();
  const run = useRun();
  const entries = x.expand(block.children as Block[]);
  const style = kind === "settings" ? "insetGrouped" : String(x.val(block.style) ?? "insetGrouped");
  const parts = groupEntries(entries);
  return (
    <Kind.Provider value={kind}>
      <Frame block={block} className={`ow-list is-${style}`}>
        <PullScroll onRefresh={block.onRefresh} onEnd={block.onEnd} run={run}>
          <ChildLayout axis="col" scroll="y">
            <div className="ow-list-inner">{parts}</div>
          </ChildLayout>
        </PullScroll>
      </Frame>
    </Kind.Provider>
  );
}

/** The list's own scroll: pull to refresh on touch, "near the end" via a sentinel. */
function PullScroll({ children, onRefresh, onEnd, run }: { children: ReactNode; onRefresh: unknown; onEnd: unknown; run: (a: unknown) => Promise<boolean> }) {
  const [pull, setPull] = useState(0);
  const [busy, setBusy] = useState(false);
  const start = useState<{ y: number } | null>(null);
  const ref = (el: HTMLDivElement | null) => {
    if (!el || !onEnd) return;
    const sentinel = el.querySelector(".ow-end");
    if (!sentinel || (el as unknown as { _io?: IntersectionObserver })._io) return;
    const io = new IntersectionObserver((en) => en.some((e) => e.isIntersecting) && void run(onEnd), { root: el, rootMargin: "0px 0px 240px 0px" });
    io.observe(sentinel);
    (el as unknown as { _io?: IntersectionObserver })._io = io;
  };
  return (
    <div
      className="ow-list-scroll"
      ref={ref}
      onTouchStart={onRefresh ? (e) => (start[1]((e.currentTarget.scrollTop <= 0 ? { y: e.touches[0]!.clientY } : null))) : undefined}
      onTouchMove={onRefresh ? (e) => start[0] && setPull(Math.max(0, Math.min(90, (e.touches[0]!.clientY - start[0].y) * 0.5))) : undefined}
      onTouchEnd={
        onRefresh
          ? async () => {
              const s = start[0];
              start[1](null);
              if (s && pull >= 56) {
                setBusy(true);
                setPull(48);
                await run(onRefresh);
                setBusy(false);
              }
              setPull(0);
            }
          : undefined
      }
    >
      {onRefresh ? <div className="ow-pull" style={{ height: pull }}>{pull > 8 ? <span className={busy ? "ow-spinner" : "ow-pull-dot"} /> : null}</div> : null}
      {children}
      {onEnd ? <div className="ow-end" aria-hidden /> : null}
    </div>
  );
}

const CHIP_TEXT = "#fff";

function Row({ block }: BlockProps) {
  const x = useEval();
  const kind = useContext(Kind);
  const srcOf = useSrc();
  const menu = useMenuState();
  const run = useRun();
  const title = str(x.val(block.title));
  const subtitle = block.subtitle === undefined ? "" : str(x.val(block.subtitle));
  const value = block.value === undefined ? "" : str(x.val(block.value));
  const badge = block.badge === undefined ? "" : str(x.val(block.badge));
  const accessory = String(x.val(block.accessory) ?? "none");
  const destructive = x.val(block.role) === "destructive";
  const iconColor = color(x.val(block.iconColor)) ?? (destructive ? "var(--danger)" : "var(--accent)");
  const iconName = block.icon === undefined ? null : str(x.val(block.icon));
  const img = block.image === undefined ? null : srcOf(x.val(block.image));
  type Swipe = { label: string; icon?: string; role?: string; action?: unknown };
  const toItems = (l: unknown) => resolveMenu(((l as Swipe[] | undefined) ?? []).map((s) => ({ label: s.label, icon: s.icon, role: s.role === "destructive" ? "destructive" : "default", action: s.action as never })), x.val);
  const trailingItems = toItems(block.swipe);
  const leadingItems = toItems(block.leadingSwipe);
  const swipeItems = [...leadingItems, ...trailingItems];
  const { rtl } = useApp();
  // on touch the actions come with a swipe: toward the end for `swipe`, toward the start for `leadingSwipe`
  const touch = useRef<{ x: number; y: number } | null>(null);
  const [swiped, setSwiped] = useState<Item[] | null>(null);
  const swipeHandlers = swipeItems.length
    ? {
        onTouchStart: (e: React.TouchEvent) => void (touch.current = { x: e.touches[0]!.clientX, y: e.touches[0]!.clientY }),
        onTouchEnd: (e: React.TouchEvent) => {
          const s = touch.current;
          touch.current = null;
          const t = e.changedTouches[0];
          if (!s || !t) return;
          const dx = (t.clientX - s.x) * (rtl ? -1 : 1);
          const dy = t.clientY - s.y;
          if (Math.abs(dx) < 56 || Math.abs(dx) < Math.abs(dy) * 2) return;
          const list = dx < 0 ? trailingItems : leadingItems;
          if (list.length) {
            menu.openAt({ x: t.clientX, y: (e.currentTarget as HTMLElement).getBoundingClientRect().bottom });
            setSwiped(list);
          }
        },
      }
    : {};
  const leading = isMap(block.leading as Json);
  const label = [title, subtitle, value].filter(Boolean).join(", ");
  return (
    <Frame block={block} className={`ow-row${block.onTap ? " is-action" : ""}${destructive ? " is-destructive" : ""}`} attrs={{ ...(block.onTap && !block.a11y?.label ? { "aria-label": label } : {}), ...swipeHandlers }}>
      {leading ? (
        <span className="ow-row-leading"><Slot block={block.leading as Block} axis="row" /></span>
      ) : iconName ? (
        kind === "settings" ? (
          <span className="ow-chip" style={{ background: iconColor, color: CHIP_TEXT }}><Icon name={iconName} size={18} /></span>
        ) : (
          <span className="ow-row-icon" style={{ color: iconColor }}><Icon name={iconName} size={22} /></span>
        )
      ) : null}
      {img && !leading ? <img className="ow-thumb" src={img} alt="" loading="lazy" /> : null}
      <div className="ow-row-main">
        {isMap(block.content as Json) ? (
          <Slot block={block.content as Block} />
        ) : (
          <>
            <div className="ow-row-title">{title}</div>
            {subtitle ? <div className="ow-row-sub">{subtitle}</div> : null}
          </>
        )}
      </div>
      {badge ? <span className="ow-badge">{badge}</span> : null}
      {isMap(block.trailing as Json) ? <Slot block={block.trailing as Block} axis="row" /> : value ? <span className="ow-row-value" dir="auto">{value}</span> : null}
      {accessory === "chevron" ? <Icon name="chevronEnd" size={18} style={{ color: "var(--ink-3)" }} /> : null}
      {accessory === "check" ? <Icon name="check" size={20} style={{ color: "var(--accent)" }} /> : null}
      {accessory === "info" ? <Icon name="info" size={20} style={{ color: "var(--accent)" }} /> : null}
      {swipeItems.length ? (
        <button
          type="button"
          className="ow-row-more"
          aria-label={t("ui.row.actions", "More actions")}
          aria-haspopup="menu"
          onPointerDown={(e) => e.stopPropagation()}
          onClick={(e) => {
            e.stopPropagation();
            menu.openAt({ el: e.currentTarget });
          }}
        >
          <Icon name="more" size={20} />
        </button>
      ) : null}
      {menu.anchor ? (
        <Menu items={swiped ?? swipeItems} anchor={menu.anchor} onClose={() => { menu.close(); setSwiped(null); }} onPick={(a) => { menu.close(); setSwiped(null); void run(a); }} />
      ) : null}
    </Frame>
  );
}

function Detail({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const srcOf = useSrc();
  const { host } = useScreen();
  const img = block.image === undefined ? null : srcOf(x.val(block.image));
  const iconName = block.icon === undefined ? null : str(x.val(block.icon));
  const fields = ((block.fields as { label: string; value?: string; copyable?: boolean; onTap?: unknown; if?: string }[]) ?? []).filter((f) => f.if === undefined || truthyJson(x.val(f.if)));
  return (
    <Frame block={block} className="ow-detail">
      <header className="ow-detail-head">
        {img ? <img className="ow-detail-img" src={img} alt="" /> : iconName ? (
          <span className="ow-chip is-big" style={{ background: color(x.val(block.iconColor)) ?? "var(--accent)", color: CHIP_TEXT }}><Icon name={iconName} size={30} /></span>
        ) : null}
        <h2 className="ow-detail-title">{str(x.val(block.title))}</h2>
        {block.subtitle !== undefined ? <p className="ow-detail-sub">{str(x.val(block.subtitle))}</p> : null}
      </header>
      {fields.length ? (
        <div className="ow-group">
          <div className="ow-card">
            {fields.map((f, i) => {
              const v = f.value === undefined ? "" : str(x.val(f.value));
              const body = (
                <>
                  <span className="ow-field-label">{str(x.val(f.label))}</span>
                  <span className="ow-field-value">{v}</span>
                </>
              );
              return (
                <div className="ow-cell" key={i}>
                  {f.onTap ? (
                    <button type="button" className="ow-row is-action" onClick={() => void run(f.onTap)}>{body}</button>
                  ) : (
                    <div className="ow-row">{body}</div>
                  )}
                  {f.copyable ? (
                    <button type="button" className="ow-icon-btn" aria-label={t("ui.copy", "Copy")} onClick={() => void host.copy(v)}>
                      <Icon name="copy" size={18} />
                    </button>
                  ) : null}
                </div>
              );
            })}
          </div>
        </div>
      ) : null}
      <ChildLayout axis="col">
        <Kids list={block.children as Block[]} />
      </ChildLayout>
    </Frame>
  );
}

function Empty({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const b = block.button as { label: string; action: unknown } | undefined;
  return (
    <Frame block={block} className="ow-empty">
      {block.icon !== undefined && str(x.val(block.icon)) ? <Icon name={str(x.val(block.icon))} size={44} style={{ color: "var(--ink-3)" }} /> : null}
      <h2 className="ow-empty-title">{str(x.val(block.title))}</h2>
      {block.message !== undefined ? <p className="ow-empty-msg">{str(x.val(block.message))}</p> : null}
      {b ? <button type="button" className="ow-btn is-primary" onClick={() => void run(b.action)}>{str(x.val(b.label))}</button> : null}
    </Frame>
  );
}

function Progress({ block }: BlockProps) {
  const x = useEval();
  const v = x.val(block.value);
  const label = block.label === undefined ? undefined : str(x.val(block.label));
  const bar = x.val(block.style) === "bar";
  const n = typeof v === "number" ? Math.max(0, Math.min(1, v)) : null;
  return (
    <Frame block={block} className={`ow-progress${bar ? " is-bar" : ""}`} role="progressbar" attrs={{ "aria-label": label ?? t("ui.loading", "Loading"), "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuenow": n === null ? undefined : Math.round(n * 100) }}>
      {bar ? <span className="ow-bar"><span className={n === null ? "ow-bar-fill is-indeterminate" : "ow-bar-fill"} style={n === null ? undefined : { width: `${n * 100}%` }} /></span> : <span className="ow-spinner" />}
      {label ? <span className="ow-progress-label">{label}</span> : null}
    </Frame>
  );
}

register({
  list: (p) => <ListLike {...p} kind="list" />,
  settings: (p) => <ListLike {...p} kind="settings" />,
  section: Section,
  row: Row,
  detail: Detail,
  empty: Empty,
  progress: Progress,
});

export { useApp };
