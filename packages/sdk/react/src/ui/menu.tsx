import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { Actions, MenuItem } from "@ownwing/sdk/ui";
import { truthyJson } from "../runtime/values.ts";
import { Icon } from "./icons.tsx";
import { useEval } from "./context.tsx";
import { t } from "../i18n/index.ts";
import { shortcutInfo } from "./shortcuts.tsx";

export interface Item {
  label: string;
  icon?: string;
  destructive?: boolean;
  disabled?: boolean;
  action?: Actions;
  divider?: boolean;
  sub?: Item[];
  /** the author's shortcut (revision 3): shown in the row, run by the screen */
  shortcut?: string;
  /** the shell's own rows that open a new tab: an ↗ at the end, this its spoken label */
  hint?: string;
  /** the shell's account menu: who you are, a heading (the name) over this line (the @username), not a row */
  detail?: string;
}

/** A menu's items with their expressions evaluated: `if` false items are gone (README § 4.4). */
export function resolveMenu(items: MenuItem[] | undefined, val: (v: unknown) => unknown): Item[] {
  const out: Item[] = [];
  for (const it of items ?? []) {
    if (it.if !== undefined && !truthyJson(val(it.if) as never)) continue;
    if (it.divider) {
      out.push({ label: "", divider: true });
      continue;
    }
    const icon = val(it.icon);
    out.push({
      label: String(val(it.label) ?? ""),
      icon: typeof icon === "string" ? icon : undefined,
      destructive: it.role === "destructive",
      disabled: it.disabled !== undefined && truthyJson(val(it.disabled) as never),
      action: it.action,
      shortcut: it.shortcut,
      sub: it.items ? resolveMenu(it.items, val) : undefined,
    });
  }
  return out;
}

export function useResolvedMenu(items: MenuItem[] | undefined): Item[] {
  const x = useEval();
  return resolveMenu(items, x.val);
}

/** Events in a portal bubble through React's tree to the block that opened it: they stop here. */
export const isolate = {
  onPointerDown: (e: React.SyntheticEvent) => e.stopPropagation(),
  onPointerUp: (e: React.SyntheticEvent) => e.stopPropagation(),
  onClick: (e: React.SyntheticEvent) => e.stopPropagation(),
  onContextMenu: (e: React.SyntheticEvent) => e.stopPropagation(),
};

export type Anchor = { x: number; y: number } | { el: HTMLElement };

/** A popover menu: arrow keys, Home/End, Escape, a click outside; focus goes in and returns. */
export function Menu({ items, anchor, onPick, onClose }: { items: Item[]; anchor: Anchor; onPick: (a: Actions | undefined) => void; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const opener = useRef<Element | null>(typeof document === "undefined" ? null : document.activeElement);

  useLayoutEffect(() => {
    const m = ref.current;
    if (!m) return;
    const r = { width: m.offsetWidth, height: m.offsetHeight }; // its own size: it opens scaled down
    let x: number, y: number;
    if ("el" in anchor) {
      const a = anchor.el.getBoundingClientRect();
      const rtl = getComputedStyle(anchor.el).direction === "rtl";
      x = rtl ? a.left : a.right - r.width;
      y = a.bottom + 6;
    } else {
      x = anchor.x;
      y = anchor.y;
    }
    x = Math.max(8, Math.min(x, window.innerWidth - r.width - 8));
    y = Math.max(8, Math.min(y, window.innerHeight - r.height - 8));
    setPos({ left: x, top: y });
  }, [anchor, items]);

  useEffect(() => {
    const away = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node)) onClose();
    };
    document.addEventListener("pointerdown", away, true);
    const back = opener.current;
    return () => {
      document.removeEventListener("pointerdown", away, true);
      if (back instanceof HTMLElement && document.contains(back)) back.focus();
    };
  }, [onClose]);

  // focus goes in once the menu is placed (a hidden element can't take it)
  const placed = pos !== null;
  useEffect(() => {
    if (placed) ref.current?.querySelector<HTMLElement>('[role="menuitem"]:not(:disabled)')?.focus();
  }, [placed]);

  const key = (e: React.KeyboardEvent) => {
    const all = [...(ref.current?.querySelectorAll<HTMLElement>('[role="menuitem"]:not(:disabled)') ?? [])];
    const i = all.indexOf(document.activeElement as HTMLElement);
    const go = (n: number) => {
      all[(n + all.length) % all.length]?.focus();
      e.preventDefault();
    };
    if (e.key === "ArrowDown") go(i + 1);
    else if (e.key === "ArrowUp") go(i - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(all.length - 1);
    else if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      onClose();
    }
  };

  const row = (it: Item, i: number, nested = false): ReactNode => {
    const keys = shortcutInfo(it.shortcut);
    if (it.detail !== undefined)
      return (
        <div key={i} className="ow-menu-head">
          <strong>{it.label}</strong>
          <bdi dir="ltr">{it.detail}</bdi>
        </div>
      );
    return it.divider ? (
      <div key={i} className="ow-menu-sep" role="separator" />
    ) : (
      <div key={i}>
        <button
          type="button"
          role="menuitem"
          disabled={it.disabled}
          aria-haspopup={it.sub ? "menu" : undefined}
          aria-expanded={it.sub ? open === i : undefined}
          aria-keyshortcuts={keys.aria}
          className={`ow-menu-item${it.destructive ? " is-danger" : ""}${nested ? " is-nested" : ""}`}
          onClick={() => (it.sub ? setOpen(open === i ? null : i) : onPick(it.action))}
        >
          {it.icon ? <Icon name={it.icon} size={18} /> : <span className="ow-menu-gap" />}
          <span>{it.label}</span>
          {keys.glyphs ? <kbd className="ow-menu-keys" aria-hidden>{keys.glyphs}</kbd> : null}
          {it.hint ? <span className="ow-menu-end"><Icon name="external" size={15} label={it.hint} /></span> : null}
          {it.sub ? <Icon name="chevronDown" size={16} /> : null}
        </button>
        {it.sub && open === i ? it.sub.map((s, j) => row(s, j, true)) : null}
      </div>
    );
  };

  return createPortal(
    <div ref={ref} className="ow-menu" role="menu" aria-label={t("ui.menu", "Menu")} style={{ left: pos?.left ?? 0, top: pos?.top ?? 0, visibility: pos ? "visible" : "hidden" }} onKeyDown={key} {...isolate}>
      {items.map((it, i) => row(it, i))}
    </div>,
    document.body,
  );
}

/** A button that opens a menu below it. */
export function useMenuState() {
  const [anchor, setAnchor] = useState<Anchor | null>(null);
  const close = useCallback(() => setAnchor(null), []);
  return { anchor, openAt: setAnchor, close };
}
