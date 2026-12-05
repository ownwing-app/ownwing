// Keyboard shortcuts (packages/contracts/ui/README.md § 4.4, revision 3): parse an author's string into its canonical form, or say
// why it is refused. Held equal across the validator and the renderers by `shortcuts` in packages/contracts/ui/vectors.json.

export type ShortcutRefusal = "syntax" | "modifier" | "key" | "refused";

export interface ShortcutStep {
  mod: boolean;
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  key: string;
}

export type ShortcutParse =
  | { ok: true; canonical: string; steps: ShortcutStep[]; /** some step has none of mod, ctrl, alt: it only fires when no text field has focus */ bare: boolean }
  | { ok: false; reason: ShortcutRefusal; message: string };

const MODIFIERS = ["mod", "ctrl", "alt", "shift"] as const;
export const SHORTCUT_KEYS: readonly string[] = [
  ..."abcdefghijklmnopqrstuvwxyz".split(""),
  ..."0123456789".split(""),
  ...Array.from({ length: 12 }, (_, i) => `f${i + 1}`),
  "enter", "escape", "space", "backspace", "delete", "up", "down", "left", "right", "slash", "period", "comma",
];

/** Canonical single steps no shortcut may take: clipboard and editing keys, the app's and the browser's own, a bare escape. */
export const REFUSED_SHORTCUTS: readonly string[] = [
  "mod+c", "mod+v", "mod+x", "mod+z", "mod+shift+z", "mod+y", "mod+a",
  "mod+q", "mod+w", "mod+t", "mod+shift+t", "mod+n", "mod+shift+n", "mod+r", "mod+shift+r", "mod+l", "mod+h", "mod+m", "mod+p", "mod+f", "mod+0",
  "f5", "f11", "f12", "mod+tab", "escape",
];

/** Most shortcuts one document may carry (toolbar, menus, buttons and `shortcuts` together are not counted: only `shortcuts`). */
export const MAX_SHORTCUTS = 50;

const fail = (reason: ShortcutRefusal, message: string): ShortcutParse => ({ ok: false, reason, message });

/** Parses `"Shift+Mod+K"`, `"g i"`: the canonical form (lowercase, modifiers in the order mod, ctrl, alt, shift), or why not. */
export function parseShortcut(input: string): ShortcutParse {
  if (typeof input !== "string" || input === "") return fail("syntax", "a shortcut is one or two steps");
  const raw = input.toLowerCase().split(" ");
  if (raw.length > 2) return fail("syntax", "a shortcut is one step or a chord of two");
  const steps: ShortcutStep[] = [];
  const canon: string[] = [];
  for (const part of raw) {
    if (part === "") return fail("syntax", "steps are separated by exactly one space");
    const bits = part.split("+");
    if (bits.some((b) => b === "")) return fail("syntax", `"${part}" has an empty part`);
    const key = bits.pop()!;
    const have = { mod: false, ctrl: false, alt: false, shift: false };
    for (const m of bits) {
      if (!(MODIFIERS as readonly string[]).includes(m)) return fail("modifier", `${m} isn't a modifier (mod, ctrl, alt, shift)`);
      if (have[m as keyof typeof have]) return fail("modifier", `${m} is given twice`);
      have[m as keyof typeof have] = true;
    }
    const text = [...MODIFIERS.filter((m) => have[m]), key].join("+");
    if (REFUSED_SHORTCUTS.includes(text)) return fail("refused", `${text} belongs to the system or the browser`);
    if (!SHORTCUT_KEYS.includes(key)) return fail("key", `${key} isn't a key a shortcut can use`);
    steps.push({ ...have, key });
    canon.push(text);
  }
  return { ok: true, canonical: canon.join(" "), steps, bare: steps.some((s) => !s.mod && !s.ctrl && !s.alt) };
}

/** The canonical form of a shortcut, or null when it is refused. */
export function normalizeShortcut(input: string): string | null {
  const p = parseShortcut(input);
  return p.ok ? p.canonical : null;
}
