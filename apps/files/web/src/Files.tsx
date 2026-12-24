// The list and the grid of a folder (or of Recent, Starred, Trash, search results): virtualised on
// the page's own scroll, so a folder of 50,000 files scrolls like one of 50. Click selects, ⌘/Ctrl
// toggles, Shift extends, double-click opens; on a phone a tap opens and a long press selects.
// Items drag onto folders and breadcrumbs to move; files dropped from the computer upload.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import * as ContextMenu from "@radix-ui/react-context-menu";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import type { Node } from "./api";
import * as act from "./actions";
import { Cover, Glyph } from "./filelook";
import { MeaningBadge, sensitiveLabel } from "./ai";
import { bytes, itemCount, when } from "./format";
import { dir, rtl, t } from "./i18n";
import { CaretDown, Copy, Download, DotsThree, FolderOpen, Info, Lock, Move, Palette, Pencil, Restore, Share, ShieldWarning, Star, Trash, X } from "./icons";
import { shareSheet } from "./ShareSheet";
import { useLook } from "./look";
import { navigate } from "./router";
import { details, dialog, viewer } from "./ui";

export type Mode = "folder" | "recent" | "starred" | "trash" | "search" | "viewer";

const ROW = 56;
const coarse = () => matchMedia("(pointer: coarse)").matches;
const typing = (e: KeyboardEvent) => {
  const t = e.target as HTMLElement | null;
  return !!t && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName));
};
const overlayOpen = () => !!document.querySelector("[data-overlay-open]");

/** The window range of rows on screen (with a margin), for a list starting at `el`. */
function useWindowRange(el: React.RefObject<HTMLElement | null>, rows: number, rowH: number) {
  const [range, setRange] = useState<[number, number]>([0, 40]);
  useLayoutEffect(() => {
    let raf = 0;
    const on = () => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => {
        const node = el.current;
        if (!node) return;
        const top = node.getBoundingClientRect().top;
        const first = Math.max(0, Math.floor(-top / rowH) - 6);
        const last = Math.min(rows, Math.ceil((innerHeight - top) / rowH) + 6);
        setRange((r) => (r[0] === first && r[1] === last ? r : [first, Math.max(first, last)]));
      });
    };
    on();
    addEventListener("scroll", on, { passive: true });
    addEventListener("resize", on);
    return () => {
      cancelAnimationFrame(raf);
      removeEventListener("scroll", on);
      removeEventListener("resize", on);
    };
  }, [el, rows, rowH]);
  return range;
}

function useWidth(el: React.RefObject<HTMLElement | null>, shown: boolean) {
  const [w, setW] = useState(0);
  useLayoutEffect(() => {
    if (!el.current) return;
    const ro = new ResizeObserver(([e]) => setW(e.contentRect.width));
    ro.observe(el.current);
    return () => ro.disconnect();
  }, [el, shown]); // the list isn't there while a folder is empty
  return w;
}

export function Files({ items, mode, empty }: { items: Node[]; mode: Mode; folder?: number; empty: ReactNode }) {
  const { view } = useLook();
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [anchor, setAnchor] = useState<number | null>(null);
  const [focus, setFocus] = useState<number | null>(null);
  const [dropOn, setDropOn] = useState<number | null>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const width = useWidth(wrap, items.length > 0);

  // the selection is what is selected and still listed (a new folder mounts a new list: see FolderPage)
  const selected = useMemo(() => items.filter((n) => sel.has(n.id)), [items, sel]);

  const grid = view === "grid";
  const gap = 14;
  const cols = grid ? Math.max(2, Math.floor((width + gap) / ((width < 600 ? 150 : 190) + gap))) : 1;
  const cardW = grid ? (width - gap * (cols - 1)) / cols : 0;
  const rowH = grid ? Math.round(cardW * 0.78 + 58 + gap) : ROW;
  const rows = Math.ceil(items.length / cols);
  const [r0, r1] = useWindowRange(wrap, rows, rowH);

  const selectOnly = (id: number) => {
    setSel(new Set([id]));
    setAnchor(id);
    setFocus(id);
  };
  const toggle = (id: number) => {
    const s = new Set(sel);
    if (s.has(id)) s.delete(id);
    else s.add(id);
    setSel(s);
    setAnchor(id);
    setFocus(id);
  };
  const extend = (id: number) => {
    const a = items.findIndex((n) => n.id === (anchor ?? id));
    const b = items.findIndex((n) => n.id === id);
    const [lo, hi] = a < b ? [a, b] : [b, a];
    setSel(new Set(items.slice(lo, hi + 1).map((n) => n.id)));
    setFocus(id);
  };

  const onItemClick = (e: React.MouseEvent, n: Node) => {
    if (coarse()) {
      if (selected.length) toggle(n.id);
      else act.open(n, items);
      return;
    }
    if (e.shiftKey) extend(n.id);
    else if (e.metaKey || e.ctrlKey) toggle(n.id);
    else selectOnly(n.id);
  };

  // long press selects on touch screens
  const press = useRef<{ t: number; id: number } | null>(null);
  const onPointerDown = (e: React.PointerEvent, n: Node) => {
    if (e.pointerType !== "touch") return;
    const t = window.setTimeout(() => {
      press.current = null;
      toggle(n.id);
      navigator.vibrate?.(8);
    }, 450);
    press.current = { t, id: n.id };
  };
  const cancelPress = () => {
    if (press.current) clearTimeout(press.current.t);
    press.current = null;
  };

  const forMenu = (n: Node) => (sel.has(n.id) ? selected : [n]);

  // ---------- keyboard ----------
  const state = useRef({ items, sel, focus, selected, cols });
  useLayoutEffect(() => {
    state.current = { items, sel, focus, selected, cols };
  });
  const onKey = useCallback(
    (e: KeyboardEvent) => {
      if (typing(e) || overlayOpen()) return;
      const { items, focus, selected, cols } = state.current;
      const mod = e.metaKey || e.ctrlKey;
      const idx = items.findIndex((n) => n.id === focus);
      const move = (d: number) => {
        e.preventDefault();
        const next = items[Math.min(items.length - 1, Math.max(0, (idx < 0 ? (d > 0 ? -1 : items.length) : idx) + d))];
        if (!next) return;
        if (e.shiftKey) extend(next.id);
        else selectOnly(next.id);
        document.querySelector(`[data-node="${next.id}"]`)?.scrollIntoView({ block: "nearest" });
      };
      if (e.key === "ArrowDown") return move(cols);
      if (e.key === "ArrowUp") return move(-cols);
      // along the reading direction: in a right-to-left language the first tile is on the right
      if (e.key === "ArrowRight" && cols > 1) return move(rtl() ? -1 : 1);
      if (e.key === "ArrowLeft" && cols > 1) return move(rtl() ? 1 : -1);
      if (mod && e.key.toLowerCase() === "a") {
        e.preventDefault();
        setSel(new Set(items.map((n) => n.id)));
        return;
      }
      if (e.key === "Escape" && selected.length) {
        setSel(new Set());
        return;
      }
      if (mode === "trash") {
        if ((e.key === "Delete" || e.key === "Backspace") && selected.length) act.deleteForever(selected);
        return;
      }
      if (mod && e.key.toLowerCase() === "c" && selected.length) return void act.copy(selected);
      if (mod && e.key.toLowerCase() === "x" && selected.length) return void act.cut(selected);
      if (!selected.length) return;
      const one = selected.length === 1 ? selected[0] : null;
      if (e.key === "Enter" && one) return void (e.preventDefault(), act.open(one, items));
      if (e.key === " " && one && !one.folder) return void (e.preventDefault(), act.open(one, items));
      if (e.key === "Delete" || e.key === "Backspace") return void (e.preventDefault(), act.trash(selected));
      if ((e.key === "F2" || e.key === "r") && one && !mod && act.canChange([one])) return void (e.preventDefault(), dialog.set({ kind: "rename", node: one }));
      if (e.key === "s" && !mod) return void act.star(selected, !selected.every((n) => n.starred));
      if (e.key === "i" && one && !mod) return void details.set(one.id);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [mode],
  );
  useEffect(() => {
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, [onKey]);

  // a click on empty space clears the selection
  useEffect(() => {
    const off = (e: MouseEvent) => {
      const t = e.target as HTMLElement;
      if (t.closest("[data-node], [data-keep-selection], [role=menu], [role=dialog], [data-sonner-toast]")) return;
      if (!e.shiftKey && !e.metaKey && !e.ctrlKey) setSel(new Set());
    };
    addEventListener("mousedown", off);
    return () => removeEventListener("mousedown", off);
  }, []);

  // ---------- dragging items onto folders ----------
  const onDragStart = (e: React.DragEvent, n: Node) => {
    const moving = sel.has(n.id) ? selected : [n];
    if (!sel.has(n.id)) selectOnly(n.id);
    e.dataTransfer.setData("application/x-files", JSON.stringify(moving.map((m) => ({ id: m.id, name: m.name, parent: m.parent }))));
    e.dataTransfer.effectAllowed = "move";
    const ghost = document.createElement("div");
    ghost.className = "drag-ghost";
    ghost.textContent = moving.length === 1 ? moving[0].name : itemCount(moving.length);
    document.body.appendChild(ghost);
    e.dataTransfer.setDragImage(ghost, 14, 18);
    setTimeout(() => ghost.remove());
  };
  const dropProps = (n: Node) =>
    n.folder && mode !== "trash" && !n.readonly
      ? {
          onDragOver: (e: React.DragEvent) => {
            if (!e.dataTransfer.types.includes("application/x-files") || sel.has(n.id)) return;
            e.preventDefault();
            e.stopPropagation();
            e.dataTransfer.dropEffect = "move";
            setDropOn(n.id);
          },
          onDragLeave: () => setDropOn((d) => (d === n.id ? null : d)),
          onDrop: (e: React.DragEvent) => {
            setDropOn(null);
            const raw = e.dataTransfer.getData("application/x-files");
            if (!raw) return;
            e.preventDefault();
            e.stopPropagation();
            void act.moveTo(JSON.parse(raw) as Node[], n.id);
          },
        }
      : {};

  if (!items.length) return <div className="files-empty">{empty}</div>;

  const visible = items.slice(r0 * cols, r1 * cols);
  const showWhere = mode === "recent" || mode === "starred" || mode === "search" || mode === "trash";

  const item = (n: Node, i: number) => {
    const on = sel.has(n.id);
    const common = {
      "data-node": n.id,
      "data-selected": on || undefined,
      "data-drop": dropOn === n.id || undefined,
      "aria-selected": on,
      role: "row" as const,
      tabIndex: -1,
      draggable: mode !== "trash" && !coarse() && !act.fixed(n),
      onClick: (e: React.MouseEvent) => onItemClick(e, n),
      onDoubleClick: () => act.open(n, items),
      onPointerDown: (e: React.PointerEvent) => onPointerDown(e, n),
      onPointerUp: cancelPress,
      onPointerCancel: cancelPress,
      onPointerMove: cancelPress,
      onContextMenu: () => {
        if (!sel.has(n.id)) selectOnly(n.id);
      },
      onDragStart: (e: React.DragEvent) => onDragStart(e, n),
      ...dropProps(n),
    };
    const pos = Math.floor(i / cols);
    const style = grid
      ? { transform: `translate(${(rtl() ? -1 : 1) * (i % cols) * (cardW + gap)}px, ${pos * rowH}px)`, width: cardW, height: rowH - gap }
      : { transform: `translateY(${pos * ROW}px)` };
    return (
      <ContextMenu.Root key={n.id} dir={dir()} modal={false}>
        <ContextMenu.Trigger asChild>
          {grid ? (
            <div className="card-item" style={style} {...common}>
              <Cover node={n} />
              <div className="card-label">
                <span className="card-name" title={n.name}>
                  <bdi>{n.name}</bdi>
                </span>
                <span className="card-meta">
                  {n.starred && <Star size={13} weight="fill" className="star-on" />}
                  {n.readonly && n.parent === 1 && <Lock size={13} className="row-lock" aria-label={t("files.readonly_its_app", "Read-only: managed by its app")} />}
                  {n.folder ? when(n.mtime) : `${bytes(n.size)} · ${when(n.mtime)}`}
                </span>
              </div>
              <ItemMenu nodes={() => forMenu(n)} mode={mode} trigger="card" />
            </div>
          ) : (
            <div className="row-item" style={style} {...common}>
              <span className="c-name">
                <Glyph node={n} />
                <span className="name" title={n.name}>
                  <bdi>{n.name}</bdi>
                </span>
                {n.starred && <Star size={14} weight="fill" className="star-on" aria-label={t("files.starred", "Starred")} />}
                {n.readonly && n.parent === 1 && <Lock size={14} className="row-lock" aria-label={t("files.readonly_its_app", "Read-only: managed by its app")} />}
                {n.vault && <Lock size={14} className="row-lock" aria-label={t("files.vault", "Vault")} />}
                <RowExtras node={n} />
              </span>
              {showWhere && (
                <span className="c-where">
                  {n.folderName !== undefined && n.folderName !== null && (
                    <button
                      className="where-link"
                      onClick={(e) => {
                        e.stopPropagation();
                        navigate(`/drive/${n.parent ?? 1}`);
                      }}
                    >
                      {n.folderName}
                    </button>
                  )}
                  {mode === "trash" && n.folderName == null && <span className="muted">{t("files.in_trashed_folder", "in a trashed folder")}</span>}
                </span>
              )}
              <span className="c-date">{mode === "trash" && n.trashed_at ? when(n.trashed_at) : when(n.mtime)}</span>
              <span className={`c-size${n.folder ? " none" : ""}`}>{n.folder ? "—" : bytes(n.size)}</span>
              <span className="c-more">
                <ItemMenu nodes={() => forMenu(n)} mode={mode} trigger="row" />
              </span>
            </div>
          )}
        </ContextMenu.Trigger>
        <ContextMenu.Portal>
          <ContextMenu.Content className="menu" collisionPadding={12}>
            <MenuItems nodes={forMenu(n)} mode={mode} Item={ContextMenu.Item} Sep={ContextMenu.Separator} />
          </ContextMenu.Content>
        </ContextMenu.Portal>
      </ContextMenu.Root>
    );
  };

  const list = (
    <>
      {!grid && (
        <div className={`list-head${showWhere ? " with-where" : ""}`} role="row">
          <span className="c-name">{t("files.col.name", "Name")}</span>
          {showWhere && <span className="c-where">{mode === "trash" ? t("files.col.was_in", "Was in") : t("files.folder", "Folder")}</span>}
          <span className="c-date">{mode === "trash" ? t("files.col.trashed", "Trashed") : t("files.col.modified", "Modified")}</span>
          <span className="c-size">{t("files.col.size", "Size")}</span>
          <span className="c-more" />
        </div>
      )}
      <div
        ref={wrap}
        className={`files ${grid ? "as-grid" : "as-list"}${showWhere ? " with-where" : ""}${selected.length ? " selecting" : ""}`}
        role="grid"
        aria-multiselectable
        aria-rowcount={items.length}
        style={{ height: rows * rowH - (grid ? gap : 0) }}
      >
        {visible.map((n, k) => item(n, r0 * cols + k))}
      </div>
    </>
  );
  return (
    <>
      {list}
      {selected.length > 0 && <SelectionBar nodes={selected} mode={mode} onClear={() => setSel(new Set())} />}
    </>
  );
}

/** The "…" button of an item. */
function ItemMenu({ nodes, mode, trigger }: { nodes: () => Node[]; mode: Mode; trigger: "row" | "card" }) {
  const [list, setList] = useState<Node[]>([]);
  return (
    <Dropdown.Root dir={dir()} modal={false} onOpenChange={(o) => o && setList(nodes())}>
      <Dropdown.Trigger asChild>
        <button className={`more-btn ${trigger}`} aria-label={t("files.more_actions", "More actions")} onClick={(e) => e.stopPropagation()} onDoubleClick={(e) => e.stopPropagation()}>
          <DotsThree size={18} weight="bold" />
        </button>
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content className="menu" align="end" sideOffset={6} collisionPadding={12}>
          <MenuItems nodes={list} mode={mode} Item={Dropdown.Item} Sep={Dropdown.Separator} />
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

type ItemC = typeof Dropdown.Item | typeof ContextMenu.Item;
type SepC = typeof Dropdown.Separator | typeof ContextMenu.Separator;

/** The same actions in the context menu, the "…" menu and the phone's sheet. */
export function MenuItems({ nodes, mode, Item, Sep }: { nodes: Node[]; mode: Mode; Item: ItemC; Sep: SepC }) {
  if (!nodes.length) return null;
  const one = nodes.length === 1 ? nodes[0] : null;
  const I = Item as typeof Dropdown.Item;
  const S = Sep as typeof Dropdown.Separator;
  if (mode === "trash")
    return (
      <>
        <I className="menu-item" onSelect={() => act.restore(nodes)}>
          <Restore size={17} /> {t("files.restore", "Restore")}
        </I>
        {one && !one.folder && !viewer.get() && (
          <I className="menu-item" onSelect={() => act.open(one, nodes)}>
            <FolderOpen size={17} /> {t("files.preview", "Preview")}
          </I>
        )}
        <S className="menu-sep" />
        <I className="menu-item danger" onSelect={() => act.deleteForever(nodes)}>
          <Trash size={17} /> {t("files.delete_for_good", "Delete for good")}
        </I>
      </>
    );
  const allStarred = nodes.every((n) => n.starred);
  const free = act.canChange(nodes);
  return (
    <>
      {one && mode !== "viewer" && (
        <I className="menu-item" onSelect={() => act.open(one, nodes)}>
          <FolderOpen size={17} /> {t("files.open", "Open" /* verb */)}
        </I>
      )}
      <I className="menu-item" onSelect={() => act.downloadNodes(nodes)}>
        <Download size={17} />{" "}
        {one
          ? one.folder
            ? t("files.download_folder_zip", "Download folder (ZIP)")
            : t("files.download", "Download")
          : t("files.download_items_zip", "Download {count, plural, one {# item} other {# items}} (ZIP)", { count: nodes.length })}
      </I>
      <S className="menu-sep" />
      {one && free && (
        <I className="menu-item" onSelect={() => dialog.set({ kind: "rename", node: one })}>
          <Pencil size={17} /> {t("files.rename", "Rename")} <kbd>F2</kbd>
        </I>
      )}
      <I className="menu-item" onSelect={() => act.star(nodes, !allStarred)}>
        <Star size={17} weight={allStarred ? "fill" : "regular"} /> {allStarred ? t("files.unstar", "Remove from Starred") : t("files.star", "Add to Starred")} <kbd>S</kbd>
      </I>
      {free && (
        <I className="menu-item" onSelect={() => dialog.set({ kind: "move", nodes, copy: false })}>
          <Move size={17} /> {t("files.move_to", "Move to…")}
        </I>
      )}
      <I className="menu-item" onSelect={() => dialog.set({ kind: "move", nodes, copy: true })}>
        <Copy size={17} /> {t("files.copy_in", "Make a copy in…")}
      </I>
      {one?.folder && (
        <I className="menu-item" onSelect={() => dialog.set({ kind: "decorate", node: one })}>
          <Palette size={17} /> {t("files.decorate.menu", "Colour and emoji…")}
        </I>
      )}
      {one && !one.trashed_at && one.parent !== null && (
        <I className="menu-item" onSelect={() => shareSheet.set({ node: one })}>
          <Share size={17} /> {t("files.share.menu", "Share…")}
        </I>
      )}
      {one && (
        <I className="menu-item" onSelect={() => details.set(one.id)}>
          <Info size={17} /> {t("files.details", "Details")} <kbd>I</kbd>
        </I>
      )}
      {one && mode !== "folder" && (
        <I className="menu-item" onSelect={() => (viewer.set(null), navigate(`/drive/${one.parent ?? 1}`))}>
          <CaretDown size={17} style={{ rotate: rtl() ? "90deg" : "-90deg" }} /> {t("files.show_in_folder", "Show in folder")}
        </I>
      )}
      {free ? (
        <>
          <S className="menu-sep" />
          <I className="menu-item danger" onSelect={() => act.trash(nodes)}>
            <Trash size={17} /> {t("files.move_to_trash", "Move to trash")} <kbd>⌫</kbd>
          </I>
        </>
      ) : (
        nodes.some((n) => n.readonly) && (
          <div className="menu-note">
            <Lock size={14} /> {t("files.managed_by_its_app", "Managed by its app")}
          </div>
        )
      )}
    </>
  );
}

/** The floating black pill while something is selected. */
function SelectionBar({ nodes, mode, onClear }: { nodes: Node[]; mode: Mode; onClear: () => void }) {
  const allStarred = nodes.every((n) => n.starred);
  return (
    <div className="sel-bar" data-keep-selection role="toolbar" aria-label={t("files.selection", "Selection")}>
      <button className="sel-x" onClick={onClear} aria-label={t("files.selection.clear", "Clear the selection")}>
        <X size={16} weight="bold" />
      </button>
      <span className="sel-count">{t("files.selection.count", "{count, plural, one {# selected} other {# selected}}", { count: nodes.length })}</span>
      {mode === "trash" ? (
        <>
          <button className="sel-btn" onClick={() => act.restore(nodes)}>
            <Restore size={18} /> <span>{t("files.restore", "Restore")}</span>
          </button>
          <button className="sel-btn danger" onClick={() => act.deleteForever(nodes)}>
            <Trash size={18} /> <span>{t("files.delete_for_good", "Delete for good")}</span>
          </button>
        </>
      ) : (
        <>
          <button className="sel-btn" onClick={() => act.downloadNodes(nodes)} title={t("files.download", "Download")}>
            <Download size={18} /> <span>{t("files.download", "Download")}</span>
          </button>
          {act.canChange(nodes) && (
            <button className="sel-btn" onClick={() => dialog.set({ kind: "move", nodes, copy: false })} title={t("files.move_to", "Move to…")}>
              <Move size={18} /> <span>{t("files.move", "Move")}</span>
            </button>
          )}
          <button className="sel-btn" onClick={() => act.star(nodes, !allStarred)} title={allStarred ? t("files.unstar", "Remove from Starred") : t("files.star", "Add to Starred")}>
            <Star size={18} weight={allStarred ? "fill" : "regular"} /> <span>{allStarred ? t("files.unstar.short", "Unstar") : t("files.star.short", "Star")}</span>
          </button>
          {nodes.length === 1 && (
            <button className="sel-btn" onClick={() => details.set(nodes[0].id)} title={t("files.details", "Details")}>
              <Info size={18} /> <span>{t("files.details", "Details")}</span>
            </button>
          )}
          {act.canChange(nodes) && (
            <button className="sel-btn danger" onClick={() => act.trash(nodes)} title={t("files.move_to_trash", "Move to trash")}>
              <Trash size={18} /> <span>{t("files.place.trash", "Trash")}</span>
            </button>
          )}
        </>
      )}
    </div>
  );
}

/** A row's tags (the first two) and, in search, the passage of the file that matched (P3); a hit
 *  found by its meaning says so, and a file the guard flagged shows a shield (P4). */
function RowExtras({ node: n }: { node: Node }) {
  if (!n.tags?.length && !n.snippet && n.match !== "meaning" && !n.sensitive?.length) return null;
  return (
    <>
      {n.match === "meaning" && <MeaningBadge />}
      {!!n.sensitive?.length && (
        <span className="ai-flag" title={n.sensitive.map(sensitiveLabel).join(" · ")} aria-label={n.sensitive.map(sensitiveLabel).join(" · ")}>
          <ShieldWarning size={14} />
        </span>
      )}
      {n.tags?.slice(0, 2).map((tg) => (
        <span key={tg} className="row-tag">
          <bdi>{tg}</bdi>
        </span>
      ))}
      {n.snippet && <Snippet text={n.snippet} />}
    </>
  );
}

/** A search hit's passage, the matched words (between U+0002 and U+0003) in bold. */
export function Snippet({ text }: { text: string }) {
  const START = String.fromCharCode(2);
  const END = String.fromCharCode(3);
  // "a \u0002b\u0003 c" → ["a ", "b" (marked), " c"]
  const parts = text.split(START).flatMap((chunk, i) => {
    if (i === 0) return [{ text: chunk, hit: false }];
    const [hit, rest = ""] = chunk.split(END);
    return [
      { text: hit, hit: true },
      { text: rest, hit: false },
    ];
  });
  return (
    <span className="row-snippet" title={parts.map((p) => p.text).join("")}>
      {parts.map((p, i) => (p.hit ? <mark key={i}>{p.text}</mark> : p.text))}
    </span>
  );
}
