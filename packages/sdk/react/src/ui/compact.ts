// The shell's two layouts (ownwing-design references/app-shell.md): the phone's (a header and a tab bar) below 768 px
// wide or below 500 px tall (a phone on its side), the desktop's (the framed shell, the top bar, the side list) from
// 768 × 500. The CSS uses the same query: `@media (max-width: 767px), (max-height: 499px)`.
import { useEffect, useState } from "react";

export const COMPACT_QUERY = "(max-width: 767px), (max-height: 499px)";

/** Is the window in the phone's layout. */
export function useCompact(): boolean {
  const [compact, setCompact] = useState(() => typeof matchMedia !== "undefined" && matchMedia(COMPACT_QUERY).matches);
  useEffect(() => {
    if (typeof matchMedia === "undefined") return;
    const q = matchMedia(COMPACT_QUERY);
    const f = () => setCompact(q.matches);
    q.addEventListener("change", f);
    f();
    return () => q.removeEventListener("change", f);
  }, []);
  return compact;
}
