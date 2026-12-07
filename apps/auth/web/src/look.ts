// Whether the sidebar is open: this browser's choice (`ownwing-sidebar`, the same key in every OwnWing
// app), written to <html data-sidebar> before first paint by public/theme.js; with no choice yet, the
// window's width decides (open from 1100px). Light or dark stays theme.ts's.
import { useSyncExternalStore } from "react";

export type Sidebar = "open" | "closed";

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

const wide = matchMedia("(min-width: 1100px)");
const chosen = () => {
  const v = read("ownwing-sidebar");
  return v === "open" || v === "closed" ? v : null;
};
let sidebar: Sidebar = chosen() ?? (wide.matches ? "open" : "closed");
const listeners = new Set<() => void>();
const setSidebar = (next: Sidebar) => {
  sidebar = next;
  document.documentElement.dataset.sidebar = next;
  listeners.forEach((l) => l());
};
setSidebar(sidebar);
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
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    () => sidebar,
  );
}
