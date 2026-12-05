// Small shared states: the open viewer, the details pane, the dialog, the clipboard (cut / copy).
import { useSyncExternalStore } from "react";
import type { Node } from "./api";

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

/** The viewer: the files of the list it was opened from, and which one is shown. */
export const viewer = store<{ items: Node[]; index: number } | null>(null);
export const openViewer = (items: Node[], node: Node) => {
  const files = items.filter((n) => !n.folder);
  viewer.set({ items: files, index: Math.max(0, files.findIndex((n) => n.id === node.id)) });
};

/** The details pane on the right (desktop) or a sheet (phone). */
export const details = store<number | null>(null);

/** Cut or copied items, pasted into another folder with ⌘V. */
export const clipboard = store<{ ids: number[]; names: string[]; parents: (number | null)[]; cut: boolean } | null>(null);

export type Dialog =
  /** parent: where the picker starts (the folder on screen when left out) */
  | { kind: "new-folder"; parent?: number }
  | { kind: "rename"; node: Node }
  | { kind: "move"; nodes: Node[]; copy: boolean }
  | { kind: "confirm"; title: string; body: string; action: string; danger?: boolean; run: () => void }
  | { kind: "shortcuts" }
  | { kind: "decorate"; node: Node };

export const dialog = store<Dialog | null>(null);

/** The folder on screen (uploads and pastes go there). */
export const here = store<{ id: number; name: string; readonly?: boolean } | null>(null);

/** The browser tab's title. */
export const setTitle = (s: string) => {
  document.title = s;
};
