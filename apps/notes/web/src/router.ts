// A tiny history router: paths are the app's own (no framework needed for a dozen routes).
// It keeps each page's scroll position, so Back returns to the same spot in the library, and tells
// the app which way a page change goes (deeper pages arrive from the right, shallower from the left).
import { useSyncExternalStore } from "react";

const listeners = new Set<() => void>();
const notify = () => listeners.forEach((l) => l());
if ("scrollRestoration" in history) history.scrollRestoration = "manual";

const depth = (p: string) => p.split("?")[0].split("/").filter(Boolean).length;
const here = () => location.pathname + location.search;
// scroll positions by page (path + query, without the open photo)
const scrolls = new Map<string, number>();
const pageKey = (url: string) => {
  const u = new URL(url, location.origin);
  u.searchParams.delete("view");
  return u.pathname + u.search;
};
let lastKey = pageKey(here());
let restoreRun = 0;

/** Scroll back to where this page was left, waiting for the page to grow tall enough first. */
function restore(key: string) {
  const want = scrolls.get(key) ?? 0;
  const run = ++restoreRun;
  const t0 = performance.now();
  const step = () => {
    if (run !== restoreRun) return;
    const max = document.documentElement.scrollHeight - innerHeight;
    if (max >= want - 2 || performance.now() - t0 > 2500) {
      window.scrollTo({ top: Math.min(want, Math.max(0, max)), behavior: "instant" as ScrollBehavior });
      return;
    }
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

window.addEventListener("popstate", () => {
  const key = pageKey(here());
  const changed = key !== lastKey;
  if (changed) {
    scrolls.set(lastKey, window.scrollY);
    const d = depth(key) - depth(lastKey);
    document.documentElement.dataset.nav = d > 0 ? "forward" : d < 0 ? "back" : "swap";
  }
  lastKey = key;
  notify();
  if (changed) restore(key);
});

// Search results are one stop in the history: a new query replaces the results instead of piling up,
// and the entry remembers how many steps it is from the page the search started on, so clearing the
// search goes straight back there. (From Photos' router.)
const searchOf = (url: string) => {
  const u = new URL(url, location.origin);
  return u.pathname === "/search" ? `${u.searchParams.get("q") ?? ""}|${u.searchParams.get("type") ?? ""}|${u.searchParams.get("when") ?? ""}` : null;
};
const searchSteps = () => (history.state as { search?: number } | null)?.search ?? 0;

export function navigate(to: string, opts: { replace?: boolean; state?: unknown } = {}) {
  const from = searchOf(here()), into = searchOf(to);
  if (into !== null && opts.state === undefined) {
    if (from === null) opts = { ...opts, state: { search: opts.replace ? searchSteps() : 1 } };
    else if (into !== from) opts = { ...opts, replace: true, state: { search: searchSteps() || 1 } };
    else opts = { ...opts, state: { search: opts.replace ? searchSteps() : searchSteps() + 1 } };
  }
  if (to === here()) {
    // asking for the page you are on takes you back to its top
    restoreRun++;
    window.scrollTo({ top: 0, behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
    return;
  }
  const key = pageKey(to);
  const changed = key !== lastKey;
  if (changed) {
    scrolls.set(lastKey, window.scrollY);
    const d = depth(key) - depth(lastKey);
    document.documentElement.dataset.nav = d > 0 ? "forward" : d < 0 ? "back" : "swap";
  }
  if (opts.replace) history.replaceState(opts.state ?? null, "", to);
  else history.pushState(opts.state ?? null, "", to);
  lastKey = key;
  // a page reached by a link starts at the top (and stops any restore still waiting); only Back
  // and Forward return to a saved spot
  if (changed) {
    restoreRun++;
    window.scrollTo(0, 0);
  }
  notify();
}

export function useLocation() {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    here,
  );
}

export function link(e: React.MouseEvent, to: string) {
  if (e.metaKey || e.ctrlKey || e.shiftKey || e.button !== 0) return;
  e.preventDefault();
  navigate(to);
}

/** Clearing a search: back to the page it started from (with its scroll), or Home if it was opened directly. */
export function leaveSearch() {
  if (searchOf(here()) === null) return;
  const n = searchSteps();
  if (n > 0) history.go(-n);
  else navigate("/", { replace: true });
}
