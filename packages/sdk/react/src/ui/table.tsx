// The `table` block (packages/contracts/ui/README.md § 4.9): a grid of divs with a sticky header and footer, sortable and
// resizable columns (widths remembered per device), selection, a row actions menu, keyboard navigation, and
// under 600 px the `compact` template as a list. The logic is in runtime/table.ts.
import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent as RPointerEvent, type ReactNode } from "react";
import type { Block, Json } from "@ownwing/sdk/ui";
import { ev, getPath, isMap, truthyJson, type Scope } from "../runtime/values.ts";
import { MAX_WIDTH, NARROW, alignOf, buildRows, cellText, clampWidth, columnsOf, minWidthOf, nextSort, readSort, sortRows, widthKey, widthStore, type Column, type Row, type Sort } from "../runtime/table.ts";
import { BlockView, Slot, register, type BlockProps } from "./block.tsx";
import { Frame, useRun } from "./frame.tsx";
import { useApp, useEval, useScreen } from "./context.tsx";
import { Icon } from "./icons.tsx";
import { Menu, resolveMenu, type Anchor, type Item } from "./menu.tsx";
import { t } from "../i18n/index.ts";

const ROW_H = { regular: 40, compact: 28 };
const SELECT_W = 44;
const ACTIONS_W = 40;

interface Model {
  block: Block;
  columns: Column[];
  rows: Row[];
  shown: Row[];
  sort: Sort;
  setSort: (s: Sort) => void;
  cells: Map<string, string[]>;
  footer: string[] | null;
  footerLabel: string;
  selection: "none" | "single" | "multi";
  selected: Set<string>;
  select: (keys: string[]) => void;
  menuFor: (row: Row) => Item[];
  runRow: (action: unknown, row: Row) => void;
}

function useModel(block: Block): Model {
  const x = useEval();
  const { snap, ctrl } = useScreen();
  const run = useRun();
  const columns = useMemo(() => columnsOf(block), [block]);
  const rows = useMemo(() => buildRows(block, x.scope, x.env), [block, x.scope, x.env]);

  // the sort: two-way with a state path, else the table's own
  const sortPath = typeof block.sort === "string" ? block.sort : undefined;
  const [own, setOwn] = useState<Sort>({ by: null, dir: "asc" });
  const sort = sortPath ? readSort(getPath(snap.state, sortPath), columns) : own;
  const setSort = (s: Sort) => (sortPath ? ctrl.setState(sortPath, { by: s.by, dir: s.dir }) : setOwn(s));

  const shown = useMemo(() => {
    const col = columns.find((c) => c.id === sort.by);
    if (!col) return rows;
    return sortRows(rows, (r) => ev(col.sortValue ?? col.value, r.scope, x.env), sort.dir);
  }, [rows, columns, sort, x.env]);

  const cells = useMemo(() => {
    const m = new Map<string, string[]>();
    for (const r of rows) m.set(r.key, columns.map((c) => cellText(c, ev(c.value, r.scope, x.env), r.scope, x.env)));
    return m;
  }, [rows, columns, x.env]);

  const f = isMap(block.footer as Json) ? (block.footer as { label?: unknown; cells?: Record<string, unknown> }) : null;
  const footer = useMemo(() => {
    if (!f) return null;
    // a footer cell has no row of its own; a column's own options (`currency: "=item.currency"`) read the first row's
    const scope: Scope = { ...x.scope, rows: rows.map((r) => r.item), item: rows[0]?.item ?? null, index: 0 };
    return columns.map((c) => (f.cells && c.id in f.cells ? cellText(c, ev(f.cells[c.id], scope, x.env), scope, x.env) : ""));
  }, [f, columns, rows, x.scope, x.env]);
  const footerLabel = f?.label === undefined ? "" : String(ev(f.label, x.scope, x.env) ?? "");

  const selection = block.selection === "single" || block.selection === "multi" ? block.selection : "none";
  const selPath = typeof block.selected === "string" ? block.selected : undefined;
  const raw = selPath ? getPath(snap.state, selPath) : null;
  const selected = useMemo(() => new Set(Array.isArray(raw) ? raw.map(String) : []), [raw]);
  const select = (keys: string[]) => selPath && ctrl.setState(selPath, keys);

  const ev2 = (row: Row) => ({ key: row.key, item: row.item, index: row.index });
  const menuFor = (row: Row) => resolveMenu(block.rowActions as never, (v) => ev(v, { ...row.scope, event: ev2(row) }, x.env));
  const runRow = (action: unknown, row: Row) => void run(action, { event: ev2(row), item: row.item, index: row.index });
  return { block, columns, rows, shown, sort, setSort, cells, footer, footerLabel, selection, selected, select, menuFor, runRow };
}

/** The table, or under 600 px (when it has a `compact` template) a list of that template's rows. */
function Table({ block }: BlockProps) {
  const m = useModel(block);
  const node = useRef<HTMLElement | null>(null);
  const [width, setWidth] = useState(1000);
  useLayoutEffect(() => {
    const el = node.current;
    if (!el) return;
    const measure = () => setWidth(el.clientWidth);
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const compact = isMap(block.compact as Json) && width < NARROW;
  return (
    <Frame block={block} className={`ow-table-block${compact ? " is-compact" : ""}`} elRef={(n) => void (node.current = n)} style={{ minWidth: 0 }} role={compact ? "none" : undefined}>
      {compact ? <CompactList m={m} /> : <Grid m={m} width={width} />}
    </Frame>
  );
}

// ---- the grid -----------------------------------------------------------------------------------

function Grid({ m, width }: { m: Model; width: number }) {
  const { block, columns, shown, sort, cells, selection, selected } = m;
  const x = useEval();
  const { rtl } = useApp();
  const { ctrl } = useScreen();
  const ext = String(x.env.app && (x.env.app as { id?: string }).id);
  const tableId = typeof block.id === "string" ? block.id : "";
  const keyOf = useCallback((c: Column) => widthKey(ext, ctrl.path, tableId, c.id), [ext, ctrl.path, tableId]);

  // widths people chose: remembered per device, per screen (localStorage, guarded)
  const resizable = block.resizable === undefined || truthyJson(x.val(block.resizable));
  const [chosen, setChosen] = useState<Record<string, number>>(() => {
    const o: Record<string, number> = {};
    if (tableId) for (const c of columns) {
      const w = widthStore.get(keyOf(c));
      if (w !== undefined) o[c.id] = w;
    }
    return o;
  });
  const widthOf = (c: Column): number | null => {
    if (resizable && chosen[c.id] !== undefined) return clampWidth(chosen[c.id]!, minWidthOf(c));
    return typeof c.width === "number" ? clampWidth(c.width, 20) : null;
  };
  const dense = block.density === "compact" ? "compact" : "regular";
  const rowH = ROW_H[dense];
  const hasActions = Array.isArray(block.rowActions) && block.rowActions.length > 0;
  const lead = selection !== "none" ? SELECT_W : 0;
  const trail = hasActions ? ACTIONS_W : 0;
  const template = [lead ? `${lead}px` : null, ...columns.map((c) => (widthOf(c) !== null ? `${widthOf(c)}px` : `minmax(${minWidthOf(c)}px, 1fr)`)), trail ? `${trail}px` : null].filter(Boolean).join(" ");
  const minTotal = lead + trail + columns.reduce((n, c) => n + (widthOf(c) ?? minWidthOf(c)), 0);
  const height = typeof x.val(block.height) === "number" ? (x.val(block.height) as number) : undefined;
  const scrollsX = minTotal > width;
  const sticky = block.stickyHeader === undefined || truthyJson(x.val(block.stickyHeader));
  const [scrolled, setScrolled] = useState(false);
  const run = m.runRow;
  const lazy = shown.length > 200;

  // --- resizing ---
  const setWidth = (c: Column, w: number, save: boolean) => {
    const v = clampWidth(w, minWidthOf(c));
    setChosen((o) => ({ ...o, [c.id]: v }));
    if (save && tableId) widthStore.set(keyOf(c), v);
  };
  const resetWidth = (c: Column) => {
    setChosen((o) => {
      const rest = { ...o };
      delete rest[c.id];
      return rest;
    });
    if (tableId) widthStore.delete(keyOf(c));
  };
  const drag = useRef<{ c: Column; x: number; w: number } | null>(null);
  const headRefs = useRef<Record<string, HTMLElement | null>>({});
  const down = (c: Column) => (e: RPointerEvent<HTMLElement>) => {
    e.stopPropagation();
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { c, x: e.clientX, w: headRefs.current[c.id]?.offsetWidth ?? minWidthOf(c) };
  };
  const move = (e: RPointerEvent<HTMLElement>) => {
    const d = drag.current;
    if (d) setWidth(d.c, d.w + (e.clientX - d.x) * (rtl ? -1 : 1), false);
  };
  const up = (e: RPointerEvent<HTMLElement>) => {
    const d = drag.current;
    drag.current = null;
    if (d) setWidth(d.c, d.w + (e.clientX - d.x) * (rtl ? -1 : 1), true);
  };
  const handleKey = (c: Column) => (e: KeyboardEvent<HTMLElement>) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    e.stopPropagation();
    const step = (e.shiftKey ? 32 : 8) * (e.key === "ArrowRight" ? 1 : -1) * (rtl ? -1 : 1);
    setWidth(c, (headRefs.current[c.id]?.offsetWidth ?? minWidthOf(c)) + step, true);
  };

  // --- the menu ---
  const [menu, setMenu] = useState<{ row: Row; anchor: Anchor } | null>(null);
  const menuItems = menu ? m.menuFor(menu.row) : [];
  const press = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  // --- selection ---
  const anchorKey = useRef<string | null>(null);
  const pick = (row: Row, e?: { shiftKey?: boolean; ctrlKey?: boolean; metaKey?: boolean }) => {
    if (selection === "none") return;
    if (selection === "single") return m.select([row.key]);
    const order = shown.map((r) => r.key);
    if (e?.shiftKey && anchorKey.current !== null && order.includes(anchorKey.current)) {
      const [a, b] = [order.indexOf(anchorKey.current), order.indexOf(row.key)].sort((p, q) => p - q) as [number, number];
      return m.select(order.slice(a, b + 1));
    }
    anchorKey.current = row.key;
    m.select(selected.has(row.key) ? [...selected].filter((k) => k !== row.key) : [...selected, row.key]);
  };
  const allOn = shown.length > 0 && shown.every((r) => selected.has(r.key));

  // --- keyboard: one tab stop, arrows between cells ---
  const [at, setAt] = useState<{ r: number; c: number }>({ r: 0, c: 0 });
  const focusNext = useRef(false);
  const lastR = shown.length;
  const clampAt = (r: number, c: number) => ({ r: Math.max(0, Math.min(lastR, r)), c: Math.max(0, Math.min(columns.length - 1, c)) });
  const go = (r: number, c: number) => {
    focusNext.current = true;
    setAt(clampAt(r, c));
  };
  useEffect(() => {
    if (!focusNext.current) return;
    focusNext.current = false;
    document.getElementById(`${gid}-${at.r}-${at.c}`)?.focus();
  });
  const gid = `t${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const sortBy = (c: Column) => c.sortable && m.setSort(nextSort(sort, c.id));
  const onKey = (e: KeyboardEvent<HTMLElement>) => {
    const cell = (e.target as HTMLElement).closest<HTMLElement>("[data-rc]");
    if (!cell || (e.target as HTMLElement) !== cell) return;
    const [r, c] = cell.dataset.rc!.split(":").map(Number) as [number, number];
    const fwd = rtl ? -1 : 1;
    const row = r > 0 ? shown[r - 1] : undefined;
    const alt = e.altKey && r === 0 && (e.key === "ArrowLeft" || e.key === "ArrowRight");
    if (alt) {
      handleKey(columns[c]!)(e);
      return;
    }
    switch (e.key) {
      case "ArrowRight": go(r, c + fwd); break;
      case "ArrowLeft": go(r, c - fwd); break;
      case "ArrowDown": if (e.shiftKey && selection === "multi" && row) pick(shown[r]!, { shiftKey: true }); go(r + 1, c); break;
      case "ArrowUp": if (e.shiftKey && selection === "multi" && row) pick(shown[r - 2] ?? row, { shiftKey: true }); go(r - 1, c); break;
      case "Home": go(e.ctrlKey || e.metaKey ? 0 : r, 0); break;
      case "End": go(e.ctrlKey || e.metaKey ? lastR : r, columns.length - 1); break;
      case "PageDown": go(r + 10, c); break;
      case "PageUp": go(r - 10, c); break;
      case "Enter":
        if (r === 0) sortBy(columns[c]!);
        else if (row && block.onRowTap && selection === "none") run(block.onRowTap, row);
        else if (row) pick(row);
        break;
      case " ":
        if (r === 0) sortBy(columns[c]!);
        else if (row) pick(row, e);
        break;
      case "a":
      case "A":
        if ((e.ctrlKey || e.metaKey) && selection === "multi") m.select(shown.map((q) => q.key));
        else return;
        break;
      case "ContextMenu": if (row && hasActions) setMenu({ row, anchor: { el: cell } }); break;
      case "F10": if (e.shiftKey && row && hasActions) setMenu({ row, anchor: { el: cell } }); else return; break;
      default: return;
    }
    e.preventDefault();
  };

  const gridStyle: CSSProperties = { gridTemplateColumns: template };
  const cellStyle = (c: Column): CSSProperties => ({ justifyContent: alignOf(c) === "start" ? "flex-start" : alignOf(c) === "end" ? "flex-end" : "center", textAlign: alignOf(c) });
  const numeric = (c: Column) => ["number", "currency", "percent", "duration"].includes(c.format ?? "text");
  const stickyFirst = (ci: number) => (ci === 0 ? ({ insetInlineStart: lead } as CSSProperties) : undefined);
  const roving = (r: number, c: number) => ({ id: `${gid}-${r}-${c}`, "data-rc": `${r}:${c}`, tabIndex: at.r === r && at.c === c ? 0 : -1, onFocus: () => setAt({ r, c }) });

  const body: ReactNode = (
    <div
      className={`ow-table${scrolled ? " is-scrolled" : ""}${dense === "compact" ? " is-dense" : ""}`}
      role="grid"
      aria-rowcount={shown.length + 1 + (m.footer ? 1 : 0)}
      aria-colcount={columns.length + (lead ? 1 : 0) + (trail ? 1 : 0)}
      aria-multiselectable={selection === "multi" ? true : undefined}
      aria-label={block.a11y?.label === undefined ? undefined : String(x.val(block.a11y.label))}
      style={{ "--ow-row-h": `${rowH}px`, minWidth: minTotal } as CSSProperties}
      onKeyDown={onKey}
    >
      <div className={`ow-trow ow-thead${sticky ? " is-sticky" : ""}`} role="row" aria-rowindex={1} style={gridStyle}>
        {lead ? (
          <div className="ow-tcell is-lead is-sticky-col" role="columnheader" aria-colindex={1}>
            {selection === "multi" ? <input type="checkbox" tabIndex={-1} aria-label={t("ui.table.selectAll", "Select all rows")} checked={allOn} onChange={() => m.select(allOn ? [] : shown.map((r) => r.key))} /> : null}
          </div>
        ) : null}
        {columns.map((c, ci) => {
          const sorted = sort.by === c.id;
          return (
            <div
              key={c.id}
              ref={(n) => void (headRefs.current[c.id] = n)}
              className={`ow-tcell ow-th${c.sortable ? " is-sortable" : ""}${ci === 0 ? " is-sticky-col" : ""}`}
              role="columnheader"
              aria-colindex={ci + 1 + (lead ? 1 : 0)}
              aria-sort={c.sortable ? (sorted ? (sort.dir === "asc" ? "ascending" : "descending") : "none") : undefined}
              style={{ ...cellStyle(c), ...stickyFirst(ci) }}
              onClick={() => sortBy(c)}
              {...roving(0, ci)}
            >
              <span className="ow-tcell-text">{c.title}</span>
              {sorted ? <Icon name={sort.dir === "asc" ? "chevronUp" : "chevronDown"} size={16} /> : null}
              {resizable ? (
                <span
                  className="ow-resize"
                  role="separator"
                  aria-orientation="vertical"
                  aria-label={t("ui.table.resize", "Resize column {title}", { title: c.title })}
                  aria-valuenow={headRefs.current[c.id]?.offsetWidth}
                  aria-valuemin={minWidthOf(c)}
                  aria-valuemax={MAX_WIDTH}
                  tabIndex={-1}
                  onPointerDown={down(c)}
                  onPointerMove={move}
                  onPointerUp={up}
                  onClick={(e) => e.stopPropagation()}
                  onDoubleClick={(e) => {
                    e.stopPropagation();
                    resetWidth(c);
                  }}
                  onKeyDown={handleKey(c)}
                />
              ) : null}
            </div>
          );
        })}
        {trail ? <div className="ow-tcell is-trail" role="columnheader" aria-hidden="true" /> : null}
      </div>
      {shown.length === 0 && isMap(block.empty as Json) ? <div className="ow-tempty"><Slot block={block.empty as Block} /></div> : null}
      {shown.map((row, ri) => {
        const on = selected.has(row.key);
        const texts = cells.get(row.key) ?? [];
        return (
          <div
            key={row.key}
            className={`ow-trow ow-tbody${on ? " is-selected" : ""}${lazy ? " is-lazy" : ""}${block.onRowTap && selection === "none" ? " is-action" : ""}`}
            role="row"
            aria-rowindex={ri + 2}
            aria-selected={selection !== "none" ? on : undefined}
            style={gridStyle}
            onClick={(e) => {
              if ((e.target as HTMLElement).closest("button, input, [role=separator]")) return;
              if (selection !== "none") pick(row, e);
              else if (block.onRowTap) run(block.onRowTap, row);
            }}
            onContextMenu={(e) => {
              if (!hasActions) return;
              e.preventDefault();
              setMenu({ row, anchor: { x: e.clientX, y: e.clientY } });
            }}
            onPointerDown={(e) => {
              if (e.pointerType === "touch" && hasActions) press.current = setTimeout(() => setMenu({ row, anchor: { x: e.clientX, y: e.clientY } }), 500);
            }}
            onPointerUp={() => clearTimeout(press.current)}
            onPointerMove={() => clearTimeout(press.current)}
            onPointerCancel={() => clearTimeout(press.current)}
          >
            {lead ? (
              <div className="ow-tcell is-lead is-sticky-col" role="gridcell" aria-colindex={1}>
                <input type={selection === "multi" ? "checkbox" : "radio"} tabIndex={-1} aria-label={t("ui.table.selectRow", "Select row")} checked={on} onChange={() => undefined} onClick={(e) => { e.stopPropagation(); pick(row, e); }} />
              </div>
            ) : null}
            {columns.map((c, ci) => (
              <div key={c.id} className={`ow-tcell${numeric(c) ? " is-num" : ""}${ci === 0 ? " is-sticky-col" : ""}`} role="gridcell" aria-colindex={ci + 1 + (lead ? 1 : 0)} style={{ ...cellStyle(c), ...stickyFirst(ci) }} {...roving(ri + 1, ci)}>
                <span className="ow-tcell-text" title={texts[ci] || undefined}>{texts[ci]}</span>
              </div>
            ))}
            {trail ? (
              <div className="ow-tcell is-trail" role="gridcell" aria-colindex={columns.length + (lead ? 1 : 0) + 1}>
                <button type="button" className="ow-icon-btn ow-row-actions" aria-label={t("ui.table.rowActions", "Row actions")} aria-haspopup="menu" onClick={(e) => { e.stopPropagation(); setMenu({ row, anchor: { el: e.currentTarget } }); }}>
                  <Icon name="more" size={18} />
                </button>
              </div>
            ) : null}
          </div>
        );
      })}
      {m.footer ? (
        <div className="ow-trow ow-tfoot" role="row" aria-rowindex={shown.length + 2} style={gridStyle}>
          {lead ? <div className="ow-tcell is-lead is-sticky-col" role="gridcell" /> : null}
          {columns.map((c, ci) => (
            <div key={c.id} className={`ow-tcell${numeric(c) ? " is-num" : ""}${ci === 0 ? " is-sticky-col" : ""}`} role="gridcell" style={{ ...cellStyle(c), ...stickyFirst(ci) }}>
              <span className="ow-tcell-text">{m.footer![ci] || (ci === 0 ? m.footerLabel : "")}</span>
            </div>
          ))}
          {trail ? <div className="ow-tcell is-trail" role="gridcell" /> : null}
        </div>
      ) : null}
      {menu ? <Menu items={menuItems} anchor={menu.anchor} onClose={() => setMenu(null)} onPick={(a) => { const r = menu.row; setMenu(null); run(a, r); }} /> : null}
    </div>
  );

  // an own scroll with a `height`, or sideways when the columns don't fit; else the screen's scroll carries it (so the header sticks to it)
  const own = height !== undefined || scrollsX;
  return (
    <div className={`ow-table-scroll${own ? " is-own" : ""}`} style={height !== undefined ? { maxHeight: height } : undefined} onScroll={(e) => setScrolled(Math.abs(e.currentTarget.scrollLeft) > 0)}>
      {body}
    </div>
  );
}

// ---- under 600 px: the compact template's rows ---------------------------------------------------

function CompactList({ m }: { m: Model }) {
  const { block, columns, shown, sort, selection, selected } = m;
  const x = useEval();
  const [menu, setMenu] = useState<Anchor | null>(null);
  const tmpl = block.compact as Block;
  const actions = (Array.isArray(block.rowActions) ? block.rowActions : []) as Record<string, unknown>[];
  const sortable = columns.filter((c) => c.sortable);
  const S = (by: string | null, dir: "asc" | "desc") => ({ __sort: { by, dir } }) as never;
  const dirItem = (c: Column, dir: "asc" | "desc"): Item => ({ label: dir === "asc" ? t("ui.table.ascending", "Ascending") : t("ui.table.descending", "Descending"), icon: sort.by === c.id && sort.dir === dir ? "check" : undefined, action: S(c.id, dir) });
  const menuItems: Item[] = [
    ...(sort.by ? [{ label: t("ui.table.sourceOrder", "Source order"), action: S(null, "asc") }] : []),
    ...sortable.map((c) => ({ label: c.title, icon: sort.by === c.id ? (sort.dir === "asc" ? "chevronUp" : "chevronDown") : undefined, sub: [dirItem(c, "asc"), dirItem(c, "desc")] })),
  ];
  const toggle = (key: string) => (selection === "single" ? m.select([key]) : m.select(selected.has(key) ? [...selected].filter((k) => k !== key) : [...selected, key]));
  const f = m.footer;
  return (
    <div className="ow-tcompact">
      {sortable.length ? (
        <div className="ow-tcompact-bar">
          <button type="button" className="ow-btn is-secondary is-small" aria-haspopup="menu" aria-expanded={!!menu} onClick={(e) => setMenu({ el: e.currentTarget })}>
            <Icon name="sort" size={16} />
            <span>{t("ui.table.sort", "Sort")}</span>
          </button>
        </div>
      ) : null}
      {menu ? <Menu items={menuItems} anchor={menu} onClose={() => setMenu(null)} onPick={(a) => { setMenu(null); const o = (a as unknown as { __sort?: Sort } | undefined)?.__sort; if (o) m.setSort(o); }} /> : null}
      {shown.length === 0 && isMap(block.empty as Json) ? <Slot block={block.empty as Block} /> : null}
      {shown.length ? (
        <div className="ow-group">
          <div className="ow-card" role="list">
            {shown.map((row) => {
              const on = selected.has(row.key);
              const event = { key: row.key, item: row.item, index: row.index };
              const swipe = actions.filter((a) => !a.divider && (a.if === undefined || truthyJson(ev(a.if, { ...row.scope, event }, x.env)))).slice(0, 4);
              const rb = { ...tmpl, onTap: tmpl.onTap ?? (selection === "none" ? block.onRowTap : undefined), swipe: tmpl.swipe ?? (swipe.length ? swipe : undefined), menu: tmpl.menu ?? (block.rowActions as never), accessory: selection === "single" && on ? "check" : tmpl.accessory } as Block;
              return (
                <div className={`ow-cell ow-tcompact-row${on ? " is-selected" : ""}`} key={row.key} role="listitem" aria-selected={selection !== "none" ? on : undefined} onClick={selection !== "none" ? () => toggle(row.key) : undefined}>
                  {selection === "multi" ? (
                    <button type="button" className={`ow-tcheck${on ? " is-on" : ""}`} role="checkbox" aria-checked={on} aria-label={t("ui.table.selectRow", "Select row")} onClick={(e) => { e.stopPropagation(); toggle(row.key); }}>
                      {on ? <Icon name="check" size={14} /> : null}
                    </button>
                  ) : null}
                  <div className="ow-tcompact-body"><BlockView entry={{ block: rb, scope: { ...row.scope, event }, key: row.key }} /></div>
                </div>
              );
            })}
          </div>
        </div>
      ) : null}
      {f ? (
        <div className="ow-group">
          <div className="ow-card">
            {columns.map((c, i) => (f[i] ? <div className="ow-cell" key={c.id}><div className="ow-row"><div className="ow-row-main"><div className="ow-row-title">{c.title}</div></div><span className="ow-row-value" dir="auto">{f[i]}</span></div></div> : null))}
          </div>
        </div>
      ) : null}
    </div>
  );
}

register({ table: Table });
