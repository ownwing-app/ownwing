// Keyboard shortcuts on the web (packages/contracts/ui/README.md § 4.4, revision 3): matching a `keydown` against a parsed
// step, chords (the second step within 1.5 s), and how the keys read in a tooltip (⌘ ⌥ ⇧ on a Mac, Ctrl+Shift+K
// elsewhere) and in `aria-keyshortcuts`. Pure: the events and the platform come in as arguments.
import { parseShortcut, type ShortcutStep } from "@ownwing/sdk/ui";

export const CHORD_MS = 1500;

export interface KeyLike {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

const NAMED: Record<string, { key: string; code: string; label: string; glyph?: string }> = {
  enter: { key: "Enter", code: "Enter", label: "Enter", glyph: "↩" },
  escape: { key: "Escape", code: "Escape", label: "Esc", glyph: "⎋" },
  space: { key: " ", code: "Space", label: "Space", glyph: "Space" },
  backspace: { key: "Backspace", code: "Backspace", label: "Backspace", glyph: "⌫" },
  delete: { key: "Delete", code: "Delete", label: "Delete", glyph: "⌦" },
  up: { key: "ArrowUp", code: "ArrowUp", label: "Up", glyph: "↑" },
  down: { key: "ArrowDown", code: "ArrowDown", label: "Down", glyph: "↓" },
  left: { key: "ArrowLeft", code: "ArrowLeft", label: "Left", glyph: "←" },
  right: { key: "ArrowRight", code: "ArrowRight", label: "Right", glyph: "→" },
  slash: { key: "/", code: "Slash", label: "/" },
  period: { key: ".", code: "Period", label: "." },
  comma: { key: ",", code: "Comma", label: "," },
};

/** Does this keydown press `step`? Modifiers must match exactly (`mod` is ⌘ on a Mac, Control elsewhere; `ctrl` is Control). */
export function stepMatches(step: ShortcutStep, e: KeyLike, mac: boolean): boolean {
  const wantCtrl = step.ctrl || (step.mod && !mac);
  const wantMeta = step.mod && mac;
  if (e.ctrlKey !== wantCtrl || e.metaKey !== wantMeta || e.altKey !== step.alt || e.shiftKey !== step.shift) return false;
  const k = step.key;
  const named = NAMED[k];
  if (named) return e.key === named.key || e.code === named.code;
  if (/^f([1-9]|1[0-2])$/.test(k)) return e.code === k.toUpperCase() || e.key === k.toUpperCase();
  if (/^[0-9]$/.test(k)) return e.code === `Digit${k}` || e.code === `Numpad${k}` || e.key === k;
  // letters: the key as typed, or its physical key (Option on a Mac changes the character)
  return e.key.toLowerCase() === k || e.code === `Key${k.toUpperCase()}`;
}

export interface Bound {
  steps: ShortcutStep[];
  /** only fires when no text field has focus */
  bare: boolean;
  canonical: string;
}

export const bound = (shortcut: string | undefined): Bound | null => {
  if (shortcut === undefined) return null;
  const p = parseShortcut(shortcut);
  return p.ok ? { steps: p.steps, bare: p.bare, canonical: p.canonical } : null;
};

/** The chord in progress: the first step's matches and when it was pressed. */
export class Chords {
  private first: { items: Set<unknown>; at: number } | null = null;

  /**
   * One keydown over the registered shortcuts: the item to run, or null. `typing`: a text field has focus (a step with no
   * mod, ctrl or alt then doesn't fire, nor start a chord).
   */
  feed<T extends { bound: Bound }>(items: T[], e: KeyLike, mac: boolean, now: number, typing: boolean): { hit: T | null; consumed: boolean } {
    const pending = this.first && now - this.first.at <= CHORD_MS ? this.first.items : null;
    this.first = null;
    const fires = (b: Bound, i: number) => !(typing && b.steps[i] && !b.steps[i]!.mod && !b.steps[i]!.ctrl && !b.steps[i]!.alt);
    // a second step
    if (pending) {
      for (const it of items) {
        if (pending.has(it) && it.bound.steps.length === 2 && fires(it.bound, 1) && stepMatches(it.bound.steps[1]!, e, mac)) return { hit: it, consumed: true };
      }
    }
    const started = new Set<unknown>();
    let single: T | null = null;
    for (const it of items) {
      if (!fires(it.bound, 0) || !stepMatches(it.bound.steps[0]!, e, mac)) continue;
      if (it.bound.steps.length === 1) single ??= it;
      else started.add(it);
    }
    if (single) return { hit: single, consumed: true };
    if (started.size) {
      this.first = { items: started, at: now };
      return { hit: null, consumed: true };
    }
    return { hit: null, consumed: false };
  }
}

/** How the keys read to a person: `⌘⇧K` on a Mac, `Ctrl+Shift+K` elsewhere; a chord's steps are separated by a space. */
export function glyphs(canonical: string, mac: boolean): string {
  return canonical
    .split(" ")
    .map((step) => {
      const bits = step.split("+");
      const key = bits.pop()!;
      const mods = bits;
      const n = NAMED[key];
      const keyText = n ? (mac ? (n.glyph ?? n.label) : n.label) : key.length === 1 ? key.toUpperCase() : key.toUpperCase();
      if (mac) {
        const g: Record<string, string> = { ctrl: "⌃", alt: "⌥", shift: "⇧", mod: "⌘" };
        return ["ctrl", "alt", "shift", "mod"].filter((m) => mods.includes(m)).map((m) => g[m]).join("") + keyText;
      }
      const t: Record<string, string> = { mod: "Ctrl", ctrl: "Ctrl", alt: "Alt", shift: "Shift" };
      const seen: string[] = [];
      for (const m of ["mod", "ctrl", "alt", "shift"]) if (mods.includes(m) && !seen.includes(t[m]!)) seen.push(t[m]!);
      return [...seen, keyText].join("+");
    })
    .join(" ");
}

/** `aria-keyshortcuts`: the DOM's names (`Meta+Shift+K`, `Control+E`); a chord's steps are space separated. */
export function ariaKeys(canonical: string, mac: boolean): string {
  return canonical
    .split(" ")
    .map((step) => {
      const bits = step.split("+");
      const key = bits.pop()!;
      const out: string[] = [];
      for (const m of ["mod", "ctrl", "alt", "shift"]) {
        if (!bits.includes(m)) continue;
        const name = m === "mod" ? (mac ? "Meta" : "Control") : m === "ctrl" ? "Control" : m === "alt" ? "Alt" : "Shift";
        if (!out.includes(name)) out.push(name);
      }
      const n = NAMED[key];
      return [...out, n ? n.key : key.length === 1 ? key.toUpperCase() : key.toUpperCase()].join("+");
    })
    .join(" ");
}

export const isMac = (): boolean => typeof navigator !== "undefined" && /Mac|iPhone|iPad|iPod/.test(navigator.platform || navigator.userAgent);
