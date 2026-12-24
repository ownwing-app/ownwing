// Revision 3's shell: shortcuts (the vectors, matching, chords, how keys read), badges, persisted state, env.decimal,
// the accent's variables, the accessory's document.
import { describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { normalizeShortcut, parseShortcut, type ScreenDocument } from "@ownwing/sdk/ui";
import { ariaKeys, bound, CHORD_MS, Chords, glyphs, stepMatches, type KeyLike } from "../src/runtime/keys.ts";
import { badgeText } from "../src/runtime/badge.ts";
import { PERSIST_LIMIT, PersistStore, clearAllPersisted } from "../src/runtime/persist.ts";
import { decimalOf, EnvStore } from "../src/runtime/env.ts";
import { accentVars } from "../src/ui/screen.tsx";
import { PIECES, roomVars } from "../src/runtime/room.ts";
import { accessoryDocument } from "../src/ui/accessory.tsx";
import { ScreenController } from "../src/runtime/controller.ts";
import { tick, world } from "./helpers.ts";

const vectors = JSON.parse(readFileSync(join(__dirname, "../../../contracts/ui/vectors.json"), "utf8"));

describe("shortcut vectors", () => {
  for (const c of vectors.shortcuts.cases as { input: string; canonical?: string; bare?: boolean; refused?: string }[]) {
    it(`${JSON.stringify(c.input)}`, () => {
      const p = parseShortcut(c.input);
      if (c.refused) {
        expect(p.ok).toBe(false);
        expect(normalizeShortcut(c.input)).toBeNull();
        expect(bound(c.input)).toBeNull();
      } else {
        expect(p.ok && p.canonical).toBe(c.canonical);
        expect(bound(c.input)?.bare).toBe(c.bare);
      }
    });
  }
});

const key = (k: string, m: Partial<KeyLike> = {}): KeyLike => ({ key: k, code: /^[a-z]$/i.test(k) ? `Key${k.toUpperCase()}` : /^\d$/.test(k) ? `Digit${k}` : k, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...m });
const step = (s: string) => bound(s)!.steps[0]!;

describe("matching a keydown", () => {
  it("mod is ⌘ on a Mac and Control elsewhere, ctrl is Control on both, modifiers must be exact", () => {
    expect(stepMatches(step("mod+k"), key("k", { metaKey: true }), true)).toBe(true);
    expect(stepMatches(step("mod+k"), key("k", { ctrlKey: true }), true)).toBe(false);
    expect(stepMatches(step("mod+k"), key("k", { ctrlKey: true }), false)).toBe(true);
    expect(stepMatches(step("mod+k"), key("k", { metaKey: true }), false)).toBe(false);
    expect(stepMatches(step("ctrl+k"), key("k", { ctrlKey: true }), true)).toBe(true);
    expect(stepMatches(step("mod+k"), key("k", { ctrlKey: true, shiftKey: true }), false)).toBe(false);
    expect(stepMatches(step("k"), key("k"), false)).toBe(true);
    expect(stepMatches(step("k"), key("k", { altKey: true }), false)).toBe(false);
  });
  it("shift changes the typed character: letters and digits match by their key too", () => {
    expect(stepMatches(step("mod+shift+i"), key("I", { ctrlKey: true, shiftKey: true }), false)).toBe(true);
    expect(stepMatches(step("shift+1"), key("!", { shiftKey: true, code: "Digit1" }), false)).toBe(true);
    expect(stepMatches(step("alt+k"), key("˚", { altKey: true, code: "KeyK" }), true)).toBe(true);
  });
  it("names the arrows, enter, space, slash, period, comma and f-keys", () => {
    expect(stepMatches(step("enter"), key("Enter"), false)).toBe(true);
    expect(stepMatches(step("up"), key("ArrowUp"), false)).toBe(true);
    expect(stepMatches(step("space"), key(" ", { code: "Space" }), false)).toBe(true);
    expect(stepMatches(step("slash"), key("/", { code: "Slash" }), false)).toBe(true);
    expect(stepMatches(step("f3"), key("F3", { code: "F3" }), false)).toBe(true);
    expect(stepMatches(step("backspace"), key("Backspace"), false)).toBe(true);
  });
});

describe("chords", () => {
  const gi = { bound: bound("g i")!, id: "gi" };
  const k = { bound: bound("k")!, id: "k" };
  const cmd = { bound: bound("mod+k")!, id: "cmd" };
  it("the second step within 1.5 s runs it; later it doesn't", () => {
    const c = new Chords();
    expect(c.feed([gi, k], key("g"), false, 0, false)).toMatchObject({ hit: null, consumed: true });
    expect(c.feed([gi, k], key("i"), false, 1000, false).hit).toBe(gi);
    const d = new Chords();
    d.feed([gi], key("g"), false, 0, false);
    expect(d.feed([gi], key("i"), false, CHORD_MS + 1, false)).toMatchObject({ hit: null, consumed: false });
  });
  it("another key breaks the chord", () => {
    const c = new Chords();
    c.feed([gi, k], key("g"), false, 0, false);
    expect(c.feed([gi, k], key("x"), false, 10, false).hit).toBeNull();
    expect(c.feed([gi, k], key("i"), false, 20, false).hit).toBeNull();
  });
  it("a bare step doesn't fire while typing, one with mod does", () => {
    const c = new Chords();
    expect(c.feed([k], key("k"), false, 0, true)).toMatchObject({ hit: null, consumed: false });
    expect(c.feed([cmd], key("k", { ctrlKey: true }), false, 0, true).hit).toBe(cmd);
    expect(c.feed([gi], key("g"), false, 0, true).consumed).toBe(false);
  });
});

describe("how the keys read", () => {
  it("⌘ ⌥ ⇧ glyphs on a Mac, words elsewhere", () => {
    expect(glyphs("mod+shift+k", true)).toBe("⇧⌘K");
    expect(glyphs("mod+shift+k", false)).toBe("Ctrl+Shift+K");
    expect(glyphs("ctrl+alt+enter", true)).toBe("⌃⌥↩");
    expect(glyphs("g i", false)).toBe("G I");
    expect(glyphs("mod+e", true)).toBe("⌘E");
    expect(glyphs("f5", false)).toBe("F5");
  });
  it("aria-keyshortcuts uses the DOM's names", () => {
    expect(ariaKeys("mod+shift+k", true)).toBe("Meta+Shift+K");
    expect(ariaKeys("mod+shift+k", false)).toBe("Control+Shift+K");
    expect(ariaKeys("g i", false)).toBe("G I");
    expect(ariaKeys("alt+up", false)).toBe("Alt+ArrowUp");
  });
});

describe("badges", () => {
  it("a number above 0, 99+ from 100, true a dot, text up to 3 characters, else none", () => {
    expect(badgeText(3)).toBe("3");
    expect(badgeText(99)).toBe("99");
    expect(badgeText(100)).toBe("99+");
    expect(badgeText(0)).toBeNull();
    expect(badgeText(-2)).toBeNull();
    expect(badgeText(true)).toBe("");
    expect(badgeText(false)).toBeNull();
    expect(badgeText(null)).toBeNull();
    expect(badgeText(undefined)).toBeNull();
    expect(badgeText("new")).toBe("new");
    expect(badgeText("fresh")).toBe("fre");
    expect(badgeText("")).toBeNull();
  });
});

function fakeStorage(): Storage {
  const m = new Map<string, string>();
  return { get length() { return m.size; }, key: (i) => [...m.keys()][i] ?? null, getItem: (k) => m.get(k) ?? null, setItem: (k, v) => void m.set(k, v), removeItem: (k) => void m.delete(k), clear: () => m.clear() };
}

describe("persisted state", () => {
  it("keeps values per person, by scope: a screen's path without its query, or the whole app", () => {
    const s = fakeStorage();
    const a = new PersistStore("alice", s);
    expect(a.write("screen", "/api/ui/x?tab=1", "tab", "paid")).toBe(true);
    expect(a.write("app", "/api/ui/x", "accent", "teal")).toBe(true);
    expect(a.read("screen", "/api/ui/x?tab=2", "tab")).toBe("paid");
    expect(a.read("screen", "/api/ui/y", "tab")).toBeUndefined();
    expect(a.read("app", "/api/ui/anything", "accent")).toBe("teal");
    expect(new PersistStore("bob", s).read("app", "/api/ui/x", "accent")).toBeUndefined();
    expect([...Array(s.length)].every((_, i) => s.key(i)!.startsWith("ow.persist.alice."))).toBe(true);
  });
  it("stops at 64 KiB per person: the write is dropped", () => {
    const s = fakeStorage();
    const a = new PersistStore("alice", s);
    expect(a.write("app", "/p", "big", "x".repeat(PERSIST_LIMIT - 200))).toBe(true);
    expect(a.write("app", "/p", "more", "y".repeat(500))).toBe(false);
    expect(a.read("app", "/p", "more")).toBeUndefined();
    expect(a.write("app", "/p", "big", "z".repeat(1000))).toBe(true); // replacing counts the new size only
    expect(new PersistStore("bob", s).write("app", "/p", "k", "y".repeat(5000))).toBe(true);
  });
  it("is wiped on sign-out, for this person or for everyone", () => {
    const s = fakeStorage();
    s.setItem("other", "keep");
    const a = new PersistStore("alice", s);
    const b = new PersistStore("bob", s);
    a.write("app", "/p", "k", 1);
    b.write("app", "/p", "k", 2);
    a.clear();
    expect(a.read("app", "/p", "k")).toBeUndefined();
    expect(b.read("app", "/p", "k")).toBe(2);
    clearAllPersisted(s);
    expect(b.read("app", "/p", "k")).toBeUndefined();
    expect(s.getItem("other")).toBe("keep");
  });
  it("works without storage", () => {
    const a = new PersistStore("alice", null);
    expect(a.write("app", "/p", "k", 1)).toBe(false);
    expect(a.read("app", "/p", "k")).toBeUndefined();
    a.clear();
  });
});

describe("a screen's persist", () => {
  const doc = { state: { accent: "blue", tab: "all", plain: 1 }, persist: { accent: "app", tab: "screen" } } as Partial<ScreenDocument>;
  const make = (store: PersistStore) => {
    const w = world(() => ({ body: null }), doc);
    return new ScreenController({ doc: w.ctrl.doc, path: "/api/ui/x?a=1", client: w.client, cache: w.cache, env: w.env, connectivity: w.connectivity, persist: store });
  };
  it("replaces the first value before the first evaluation, and writes 500 ms after the last change", async () => {
    vi.useFakeTimers();
    const s = fakeStorage();
    const store = new PersistStore("u", s);
    store.write("app", "/api/ui/x", "accent", "pink");
    const c = make(store);
    expect(c.getSnapshot().state).toEqual({ accent: "pink", tab: "all", plain: 1 });
    c.setState("tab", "paid");
    c.setState("plain", 2);
    vi.advanceTimersByTime(499);
    expect(store.read("screen", "/api/ui/x", "tab")).toBeUndefined();
    vi.advanceTimersByTime(2);
    expect(store.read("screen", "/api/ui/x", "tab")).toBe("paid");
    expect(store.read("app", "/x", "plain")).toBeUndefined();
    c.setState("accent", "green");
    c.stop(); // leaving flushes
    expect(store.read("app", "/y", "accent")).toBe("green");
    vi.useRealTimers();
  });
  it("persists nothing without a store", async () => {
    const w = world(() => ({ body: null }), doc);
    w.ctrl.setState("tab", "x");
    await tick(5);
    expect(w.ctrl.getSnapshot().state.tab).toBe("x");
  });
});

describe("env.decimal", () => {
  it("is the locale's separator", () => {
    expect(decimalOf("en-US")).toBe(".");
    expect(decimalOf("fr-FR")).toBe(",");
    expect(decimalOf("de")).toBe(",");
    expect(decimalOf("ar-EG-u-nu-latn")).toBe(".");
    expect(decimalOf("not a locale!!")).toBe(".");
    const e = new EnvStore({ locale: "fr-FR", timeZone: "UTC", app: { id: "a", name: "A", color: "#000000" }, person: { sub: "", name: "", username: "" } });
    expect(e.get().decimal).toBe(",");
  });
});

describe("the accent", () => {
  it("sets the room of the colour: the fill, its words, its soft, the ink a fill asks for; nothing for what isn't a colour", () => {
    const v = accentVars("#FF0000", "light")!;
    expect(v).toEqual(roomVars("#FF0000"));
    expect(v["--accent-ink"]).toBe("light-dark(#14183D, #FFFFFF)");
    expect(accentVars("blue", "light")).toEqual(roomVars(PIECES.blue));
    expect(accentVars(null, "light")).toBeNull();
    expect(accentVars("nope", "light")).toBeNull();
    expect(accentVars({ gradient: {} }, "light")).toBeNull();
    expect(accentVars(5, "dark")).toBeNull();
  });
});

describe("the accessory's document", () => {
  it("keeps only what the contract allows it", () => {
    const doc = JSON.parse(JSON.stringify(accessoryDocument({ version: 1, title: "T", toolbar: [{ label: "x", action: { do: "back" } }], search: { bind: "q" }, persist: { a: "app" }, shortcuts: [], accent: "red", state: { a: 1 }, data: {}, cache: false, body: { type: "spacer" } } as unknown as ScreenDocument))) as Record<string, unknown>;
    expect(Object.keys(JSON.parse(JSON.stringify(doc))).sort()).toEqual(["body", "cache", "data", "state", "version"]);
    expect(doc.title).toBeUndefined();
    expect(doc.toolbar).toBeUndefined();
    expect(doc.persist).toBeUndefined();
  });
});
