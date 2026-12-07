// The shell's two layouts (ownwing-design references/brand.md § 7): the phone's (a header and a floating tab bar)
// below 768 px wide, the desktop's (the framed shell, the top bar, the sidebar) from 768, whatever the height, as in
// OwnWing and Files. The CSS uses the same query: `@media (max-width: 767px)`.
import { useEffect, useState } from "react";

export const COMPACT_QUERY = "(max-width: 767px)";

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
