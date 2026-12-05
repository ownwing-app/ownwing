// Small shared states: what is on the server (asked again after every change: `changed()`), the
// open dialog, and the page's title.
import { useEffect, useState, useSyncExternalStore } from "react";
import { api, type Folder, type Me } from "./api";

export function store<T>(initial: T) {
  let value = initial;
  const ls = new Set<() => void>();
  return {
    get: () => value,
    set: (v: T) => {
      value = v;
      ls.forEach((l) => l());
    },
    use: () =>
      useSyncExternalStore(
        (l) => {
          ls.add(l);
          return () => ls.delete(l);
        },
        () => value,
      ),
  };
}

/** Bumped after every change: lists and folders ask the server again. */
const version = store(0);
export const changed = () => version.set(version.get() + 1);
export const useVersion = () => version.use();

/** Who is signed in (set by App). */
export const me = store<Me | null>(null);

/** An answer from the server for `url`, asked again whenever something changed. */
export function useResource<T>(url: string | null): { data: T | null; error: Error | null; loading: boolean } {
  const v = useVersion();
  const [state, setState] = useState<{ url: string | null; data: T | null; error: Error | null }>({ url: null, data: null, error: null });
  useEffect(() => {
    if (!url) return;
    const ctl = new AbortController();
    api.get<T>(url, { signal: ctl.signal }).then(
      (data) => setState({ url, data, error: null }),
      (error: Error) => {
        if (error.name !== "AbortError") setState({ url, data: null, error });
      },
    );
    return () => ctl.abort();
  }, [url, v]);
  const fresh = state.url === url;
  return { data: fresh ? state.data : null, error: fresh ? state.error : null, loading: !fresh };
}

/** The folders, yours and those shared with you, for the sidebar and the pickers. */
export const useFolders = () => useResource<{ folders: Folder[] }>("/api/folders").data?.folders ?? null;

export type Dialog =
  | { kind: "new-folder"; parent?: string | null }
  | { kind: "rename-folder"; folder: Folder }
  | { kind: "move"; noteId: string; folder: string | null }
  | { kind: "move-folder"; folder: Folder }
  | { kind: "confirm"; title: string; body: string; action: string; danger?: boolean; run: () => void }
  | { kind: "share"; target: "note" | "folder"; id: string; name: string }
  | { kind: "import"; folder?: string | null };

export const dialog = store<Dialog | null>(null);

/** The folder on screen: new notes go there. */
export const here = store<string | null>(null);

export const setTitle = (s: string) => {
  document.title = s;
};
