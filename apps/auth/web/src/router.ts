import { useSyncExternalStore } from "react";

/** A tiny client router for the settings: pages change without a reload, Back and Forward work,
 * and every page still has its own address (a reload or a shared link lands on the same page). */
const listeners = new Set<() => void>();
function subscribe(l: () => void) {
  listeners.add(l);
  window.addEventListener("popstate", l);
  return () => {
    listeners.delete(l);
    window.removeEventListener("popstate", l);
  };
}
const snapshot = () => location.pathname.replace(/\/+$/, "") + location.search || "/";

/** The current path and query ("/people/u_x", "/activity?sub=…"). */
export function useLocation(): { path: string; query: URLSearchParams } {
  const s = useSyncExternalStore(subscribe, snapshot);
  const [path, q = ""] = s.split("?");
  return { path: path || "/", query: new URLSearchParams(q) };
}

export function navigate(href: string, replace = false) {
  if (replace) history.replaceState(null, "", href);
  else history.pushState(null, "", href);
  window.scrollTo(0, 0);
  for (const l of listeners) l();
}

/** A click on a same-site link: the router's, unless a modifier asks for a new tab. */
export function follow(e: React.MouseEvent<HTMLAnchorElement>) {
  const a = e.currentTarget;
  if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || a.target === "_blank") return;
  if (a.origin !== location.origin) return;
  e.preventDefault();
  navigate(a.pathname + a.search);
}
