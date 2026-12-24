/** Appearance: follow the system, or always light or dark (kept in this
 * browser). Applied before the first render, so the page never flashes the other theme. */
export type Theme = "system" | "light" | "dark";
const KEY = "ownwing-theme";

export function getTheme(): Theme {
  try {
    const v = localStorage.getItem(KEY);
    return v === "light" || v === "dark" ? v : "system";
  } catch {
    return "system";
  }
}

export function setTheme(t: Theme) {
  try {
    if (t === "system") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, t);
  } catch {
    /* private browsing: this page only */
  }
  applyTheme(t);
}

export function applyTheme(t: Theme = getTheme()) {
  const root = document.documentElement;
  if (t === "system") root.removeAttribute("data-theme");
  else root.setAttribute("data-theme", t);
}
