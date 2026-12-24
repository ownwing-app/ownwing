// Light or dark is the suite's, set once in OwnWing (packages/contracts/auth § Light or dark): Notes has no
// switch of its own. The page paints first from this browser's copy (`ownwing-theme`, public/theme.js),
// then takes the value the server keeps for the person (`theme` in /api/me). List or grid stays
// Notes' own, per browser; so does whether the sidebar is open (`ownwing-sidebar`, the same key in
// every OwnWing app, written to <html data-sidebar> before first paint by public/theme.js).
import { useSyncExternalStore } from "react";
import { transition } from "./motion";

export type Mode = "system" | "light" | "dark";
export type View = "list" | "grid";

const read = (k: string) => {
  try {
    return localStorage.getItem(k);
  } catch {
    return null;
  }
};
const write = (k: string, v: string) => {
  try {
    localStorage.setItem(k, v);
  } catch {
    /* private mode: this visit only */
  }
};

const asMode = (t: unknown): Mode => (t === "light" || t === "dark" ? t : "system");

let mode: Mode = asMode(read("ownwing-theme"));

/** The browser's own bar takes the colour of the room's paint. */
export function paintBar() {
  const paint = getComputedStyle(document.documentElement).backgroundColor;
  document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]').forEach((el) => {
    el.media = "all";
    el.content = paint;
  });
}
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", paintBar);

function apply(m: Mode) {
  const root = document.documentElement;
  if (m === "system") delete root.dataset.theme;
  else root.dataset.theme = m;
  paintBar();
}
apply(mode);

/** The person's light or dark from the server: kept for the next first paint, applied with a fade. */
export function applyTheme(t: unknown) {
  const next = asMode(t);
  if (next === mode) return;
  mode = next;
  write("ownwing-theme", next);
  transition(() => apply(next));
}

const listeners = new Set<() => void>();
let view: View = read("notes-view") === "list" ? "list" : "grid";

export function useLook() {
  const v = useSyncExternalStore(
    (fn) => {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    () => view,
  );
  return {
    view: v,
    setView: (next: View) => {
      if (next === view) return;
      view = next;
      write("notes-view", next);
      listeners.forEach((l) => l());
    },
  };
}

export type Sidebar = "open" | "closed";
const wide = matchMedia("(min-width: 1100px)");
const chosen = () => {
  const v = read("ownwing-sidebar");
  return v === "open" || v === "closed" ? v : null;
};
let sidebar: Sidebar = chosen() ?? (wide.matches ? "open" : "closed");
const sideListeners = new Set<() => void>();
const setSidebar = (next: Sidebar) => {
  sidebar = next;
  document.documentElement.dataset.sidebar = next;
  sideListeners.forEach((l) => l());
};
setSidebar(sidebar);
// with no choice yet, the window's width decides: open from 1100px, closed below
wide.addEventListener("change", (e) => chosen() || setSidebar(e.matches ? "open" : "closed"));

/** Open or close the sidebar (the brand pill's button, ⌘\ / Ctrl+\): this browser's choice from now on. */
export function toggleSidebar() {
  const next = sidebar === "open" ? "closed" : "open";
  write("ownwing-sidebar", next);
  setSidebar(next);
}

export function useSidebar() {
  return useSyncExternalStore(
    (fn) => {
      sideListeners.add(fn);
      return () => sideListeners.delete(fn);
    },
    () => sidebar,
  );
}
