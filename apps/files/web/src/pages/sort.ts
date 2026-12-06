// The sort order, kept per browser (like Finder's): name ascending by default.
import { useSyncExternalStore } from "react";
import type { SortKey } from "../format";

const read = () => {
  try {
    const v = JSON.parse(localStorage.getItem("files-sort") ?? "{}");
    if (["name", "mtime", "size", "kind"].includes(v.sort)) return { sort: v.sort as SortKey, desc: !!v.desc };
  } catch {
    /* default */
  }
  return { sort: "name" as SortKey, desc: false };
};

let value = read();
const ls = new Set<() => void>();

export function useSort() {
  const v = useSyncExternalStore(
    (l) => {
      ls.add(l);
      return () => ls.delete(l);
    },
    () => value,
  );
  return {
    ...v,
    setSort: (sort: SortKey, desc: boolean) => {
      value = { sort, desc };
      try {
        localStorage.setItem("files-sort", JSON.stringify(value));
      } catch {
        /* this visit only */
      }
      ls.forEach((l) => l());
    },
  };
}
