// Keyboard shortcuts (packages/contracts/ui/README.md § 4.4, revision 3). A screen keeps a registry of the shortcuts of its
// controls (toolbar items, menu rows, buttons) and of the document's `shortcuts`; one `keydown` listener on the document
// runs the match while the screen is in front and no sheet, alert or menu is over it.
import { createContext, useContext, useEffect, useRef, type ReactNode } from "react";
import { ariaKeys, bound, Chords, glyphs, isMac, type Bound } from "../runtime/keys.ts";
import type { Item } from "./menu.tsx";

interface Entry {
  bound: Bound;
  run: () => void;
  enabled: boolean;
}

export class ShortcutRegistry {
  private items = new Set<Entry>();
  private chords = new Chords();
  /** the screen's own element: a dialog that doesn't contain it is over it */
  root: HTMLElement | null = null;
  add(e: Entry) {
    this.items.add(e);
    return () => void this.items.delete(e);
  }
  /** One keydown; true when it was used. */
  handle(e: KeyboardEvent): boolean {
    if (e.defaultPrevented || e.isComposing || e.repeat) return false;
    const dialogs = [...document.querySelectorAll("dialog[open]")];
    const top = dialogs[dialogs.length - 1];
    if (top && !(this.root && top.contains(this.root))) return false;
    if (document.querySelector('[role="menu"]')) return false;
    const t = e.target as HTMLElement | null;
    const typing = !!t && (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) && !/^(checkbox|radio|button|range)$/.test((t as HTMLInputElement).type ?? "") || t.isContentEditable);
    const live = [...this.items].filter((x) => x.enabled);
    const r = this.chords.feed(live, e, isMac(), e.timeStamp, typing);
    if (r.consumed) e.preventDefault();
    if (r.hit) r.hit.run();
    return r.consumed;
  }
}

export const ShortcutContext = createContext<ShortcutRegistry | null>(null);

/** Listens for the registry's shortcuts while `active`. */
export function useShortcutListener(registry: ShortcutRegistry, active: boolean) {
  useEffect(() => {
    if (!active) return;
    const f = (e: KeyboardEvent) => void registry.handle(e);
    document.addEventListener("keydown", f);
    return () => document.removeEventListener("keydown", f);
  }, [registry, active]);
}

export interface ShortcutInfo {
  /** `aria-keyshortcuts` for the control, undefined when the shortcut is none or refused */
  aria: string | undefined;
  /** the keys as shown in a tooltip or menu row (⌘⇧K on a Mac, Ctrl+Shift+K elsewhere), "" when none */
  glyphs: string;
}

/** What a shortcut looks like on this platform (a refused or absent one gives nothing). */
export function shortcutInfo(shortcut: string | undefined, mac = isMac()): ShortcutInfo {
  const b = bound(shortcut);
  return b ? { aria: ariaKeys(b.canonical, mac), glyphs: glyphs(b.canonical, mac) } : { aria: undefined, glyphs: "" };
}

/** Registers `shortcut` for the screen in front while `enabled`; `run` is the control's action. */
export function useShortcut(shortcut: string | undefined, run: () => void, enabled = true): ShortcutInfo {
  const reg = useContext(ShortcutContext);
  const latest = useRef(run);
  latest.current = run;
  const b = bound(shortcut);
  const key = b?.canonical;
  useEffect(() => {
    const parsed = bound(key);
    if (!reg || !parsed) return;
    return reg.add({ bound: parsed, enabled, run: () => latest.current() });
  }, [reg, key, enabled]);
  return shortcutInfo(shortcut);
}

/** A shortcut with nothing to draw (the document's `shortcuts`). */
export function Shortcut({ keys, run, enabled = true }: { keys: string; run: () => void; enabled?: boolean }): ReactNode {
  useShortcut(keys, run, enabled);
  return null;
}

/** The shortcuts of a menu's rows, however deep: they work while the menu is closed. */
export function MenuShortcuts({ items, run }: { items: Item[]; run: (a: Item["action"]) => void }): ReactNode {
  return (
    <>
      {items.map((it, i) => (
        <MenuShortcut key={i} item={it} run={run} />
      ))}
    </>
  );
}
function MenuShortcut({ item, run }: { item: Item; run: (a: Item["action"]) => void }): ReactNode {
  useShortcut(item.shortcut, () => run(item.action), !item.disabled && !item.sub);
  return item.sub ? <MenuShortcuts items={item.sub} run={run} /> : null;
}
