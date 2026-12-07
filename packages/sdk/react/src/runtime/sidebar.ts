// Whether the shell's sidebar is open (ownwing-design references/app-shell.md § Open and close): this browser's
// choice, `localStorage["ownwing-sidebar"]` = `open` | `closed` (the same key in every OwnWing web app), written to
// <html data-sidebar> before the shell's first paint (`initSidebar`, from main.tsx); with no choice yet, open from
// 1100 px wide and closed below, following the window.
import { useSyncExternalStore } from "react";

export type Side = "open" | "closed";
const KEY = "ownwing-sidebar";

const read = (): Side | null => {
  try {
    const v = localStorage.getItem(KEY);
    return v === "open" || v === "closed" ? v : null;
  } catch {
    return null;
  }
};

let side: Side = "open";
let started = false;
const listeners = new Set<() => void>();

function set(next: Side) {
  side = next;
  if (typeof document !== "undefined") document.documentElement.dataset.sidebar = next;
  listeners.forEach((l) => l());
}

/** Before the shell draws: the stored choice, else the window's width. Safe to call more than once. */
export function initSidebar() {
  if (started || typeof window === "undefined") return;
  started = true;
  const wide = matchMedia("(min-width: 1100px)");
  set(read() ?? (wide.matches ? "open" : "closed"));
  wide.addEventListener("change", (e) => read() || set(e.matches ? "open" : "closed"));
}

/** The brand pill's toggle and ⌘\ / Ctrl+\: this browser's choice from now on. */
export function toggleSidebar() {
  initSidebar();
  const next: Side = side === "open" ? "closed" : "open";
  try {
    localStorage.setItem(KEY, next);
  } catch {
    /* private mode: this visit only */
  }
  set(next);
}

export function useSidebar(): Side {
  initSidebar();
  return useSyncExternalStore(
    (f) => {
      listeners.add(f);
      return () => void listeners.delete(f);
    },
    () => side,
    () => side,
  );
}
