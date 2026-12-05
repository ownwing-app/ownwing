// Every change people make, done at once on screen (optimistic) and confirmed by the NAS, with an
// Undo in the toast like Photos'. A refusal puts the screen back and says why.
import { toast } from "sonner";
import { api, download, fileUrl, zipCheck, zipUrl, type Node } from "./api";
import { t } from "./i18n";
import { navigate } from "./router";
import { dropNodes, loadFolder, patchNode, peekFolder, refreshFolders, staleLists } from "./store";
import { clipboard, dialog, here, openViewer } from "./ui";

const fail = (e: unknown) => toast.error((e as Error).message);
/** What a message about these items needs: one name, or how many. */
const nv = (nodes: Node[]) => ({ single: nodes.length === 1 ? "yes" : "no", count: nodes.length, name: nodes[0]?.name ?? "" });
const folderName = (id: number) => (id === 1 ? t("files.my_drive", "My Drive") : (peekFolder(id)?.folder.name ?? t("files.the_folder", "the folder")));
const undo = () => t("files.undo", "Undo");
const show = () => t("files.show", "Show");

// ---------- what Files may change: a read-only app folder is read-only, app folders stay where they are ----------

export const locked = () => t("files.locked_by_its_app", "This folder is managed by its app. You can open and download its files here; change them in the app.");

/** Read-only (a read-only app folder), or an app's own top folder (Photos', an extension's), which keeps its name and place. */
export const fixed = (n: Node) => !!n.readonly || (n.parent === 1 && n.folder && !!n.app);
export const canChange = (nodes: Node[]) => !nodes.some(fixed);

function refuseFixed(nodes: Node[]) {
  const f = nodes.find(fixed);
  if (!f) return false;
  toast(
    f.readonly
      ? locked()
      : f.app === "photos"
        ? t("files.locked.photos", "{name} is the Photos library: what''s inside can change, the folder keeps its name and place.", { name: f.name })
        : t("files.locked.app", "{name} belongs to its app: what''s inside can change, the folder keeps its name and place.", { name: f.name }),
  );
  return true;
}

/** A folder new things can't go into (it, or the folder on screen, is read-only). */
function refuseInto(folder: number) {
  const h = here.get();
  if (peekFolder(folder)?.folder.readonly || (h?.id === folder && h.readonly)) {
    toast(locked());
    return true;
  }
  return false;
}

/** Uploads and pastes into the folder on screen. */
export const lockedHere = () => refuseInto(here.get()?.id ?? 1);

export function open(node: Node, list: Node[]) {
  if (node.vault) navigate("/vault");
  else if (node.folder) navigate(`/drive/${node.id}`);
  else {
    openViewer(list, node);
    void api.post(`/api/nodes/${node.id}/opened`).catch(() => {});
  }
}

/** The New folder dialog; it picks the place, starting from `parent` (or the folder on screen). */
export function newFolder(parent?: number) {
  dialog.set({ kind: "new-folder", parent });
}

export async function createFolder(parent: number, name: string) {
  try {
    const r = await api.post<{ node: Node }>("/api/nodes", { parent, name });
    await loadFolder(parent);
    return r.node;
  } catch (e) {
    fail(e);
    return null;
  }
}

export async function rename(node: Node, name: string) {
  const old = node.name;
  if (name === old) return true;
  if (refuseFixed([node])) return false;
  patchNode(node.id, { name });
  try {
    const r = await api.patch<{ node: Node }>(`/api/nodes/${node.id}`, { name });
    patchNode(node.id, r.node);
    toast(t("files.toast.renamed", 'Renamed to "{name}"', { name: r.node.name }), {
      action: { label: undo(), onClick: () => void api.patch(`/api/nodes/${node.id}`, { name: old }).then(() => patchNode(node.id, { name: old }), fail) },
    });
    return true;
  } catch (e) {
    patchNode(node.id, { name: old });
    fail(e);
    return false;
  }
}

export async function star(nodes: Node[], value: boolean) {
  nodes.forEach((n) => patchNode(n.id, { starred: value }));
  try {
    await Promise.all(nodes.map((n) => api.patch(`/api/nodes/${n.id}`, { starred: value })));
    staleLists();
    const m = nv(nodes);
    toast(
      value
        ? t("files.toast.starred", 'Starred {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}}', m)
        : t("files.toast.unstarred", 'Removed {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}} from Starred', m),
      {
        action: { label: undo(), onClick: () => void star(nodes, !value) },
      },
    );
  } catch (e) {
    nodes.forEach((n) => patchNode(n.id, { starred: n.starred }));
    fail(e);
  }
}

export async function decorate(node: Node, change: { color?: string | null; emoji?: string | null }) {
  patchNode(node.id, { ...("color" in change ? { color: change.color ?? undefined } : {}), ...("emoji" in change ? { emoji: change.emoji ?? undefined } : {}) });
  try {
    const r = await api.patch<{ node: Node }>(`/api/nodes/${node.id}`, change);
    patchNode(node.id, r.node);
  } catch (e) {
    patchNode(node.id, { color: node.color, emoji: node.emoji });
    fail(e);
  }
}

export async function trash(nodes: Node[]) {
  if (!nodes.length || refuseFixed(nodes)) return;
  const ids = nodes.map((n) => n.id);
  dropNodes(ids);
  try {
    await api.post("/api/nodes/trash", { ids });
    staleLists();
    toast(t("files.toast.trashed", 'Moved {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}} to the trash', nv(nodes)), {
      action: { label: undo(), onClick: () => void restore(nodes, true) },
      duration: 7000,
    });
  } catch (e) {
    refreshFolders([...new Set(nodes.map((n) => n.parent ?? 1))]);
    staleLists();
    fail(e);
  }
}

export async function restore(nodes: Node[], quiet = false) {
  const ids = nodes.map((n) => n.id);
  dropNodes(ids);
  try {
    const r = await api.post<{ items: Node[] }>("/api/trash/restore", { ids });
    refreshFolders([...new Set(r.items.map((n) => n.parent ?? 1))]);
    staleLists();
    if (!quiet) {
      const to = r.items[0]?.parent ?? 1;
      toast(
        t("files.toast.restored", 'Restored {single, select, yes {"{name}" to {folder}} other {{count, plural, one {# item} other {# items}}}}', {
          single: r.items.length === 1 ? "yes" : "no",
          name: r.items[0]?.name ?? "",
          folder: folderName(to),
          count: r.items.length,
        }),
        { action: r.items.length === 1 ? { label: show(), onClick: () => navigate(`/drive/${to}`) } : undefined },
      );
    } else toast(t("files.toast.undone", "Undone"));
  } catch (e) {
    staleLists();
    fail(e);
  }
}

export function deleteForever(nodes: Node[]) {
  dialog.set({
    kind: "confirm",
    title: t("files.delete.title", 'Delete {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}} for good?', nv(nodes)),
    body: t("files.delete.body", "They leave your server now. This can't be undone."),
    action: t("files.delete_for_good", "Delete for good"),
    danger: true,
    run: async () => {
      dropNodes(nodes.map((n) => n.id));
      try {
        for (const n of nodes) await api.del(`/api/trash/${n.id}`);
        toast(t("files.toast.deleted", 'Deleted {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}}', nv(nodes)));
      } catch (e) {
        fail(e);
      }
      staleLists();
    },
  });
}

export function emptyTrash(count: number) {
  dialog.set({
    kind: "confirm",
    title: t("files.empty_trash.title", "Empty the trash?"),
    body: t("files.empty_trash.body", "{count, plural, one {# item leaves your server for good. This can't be undone.} other {# items leave your server for good. This can't be undone.}}", { count }),
    action: t("files.empty_trash", "Empty trash"),
    danger: true,
    run: async () => {
      try {
        const r = await api.del<{ deleted: number }>("/api/trash");
        toast(t("files.toast.emptied", "Deleted {count, plural, one {# item} other {# items}} for good", { count: r.deleted }));
      } catch (e) {
        fail(e);
      }
      staleLists();
    },
  });
}

/** Moves items, and offers to move them back to where each one was. */
export async function moveTo(nodes: Node[], parent: number) {
  const moving = nodes.filter((n) => n.parent !== parent && n.id !== parent);
  if (!moving.length || refuseFixed(moving) || refuseInto(parent)) return;
  const from = new Map<number, Node[]>();
  for (const n of moving) from.set(n.parent ?? 1, [...(from.get(n.parent ?? 1) ?? []), n]);
  for (const [f, ns] of from)
    dropNodes(
      ns.map((n) => n.id),
      f,
    );
  try {
    const r = await api.post<{ items: Node[] }>("/api/nodes/move", { ids: moving.map((n) => n.id), parent });
    refreshFolders([parent, ...from.keys()]);
    staleLists();
    const renamed = r.items.filter((x, i) => x.name !== moving[i]?.name).length;
    toast(
      t(
        "files.toast.moved",
        'Moved {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}} to {folder}{renamed, plural, =0 {} one { (a name was taken: kept both)} other { (# names were taken: kept both)}}',
        { ...nv(moving), folder: folderName(parent), renamed },
      ),
      {
      action: {
        label: undo(),
        onClick: async () => {
          try {
            for (const [f, ns] of from) await api.post("/api/nodes/move", { ids: ns.map((n) => n.id), parent: f });
            refreshFolders([parent, ...from.keys()]);
            toast(t("files.toast.undone", "Undone"));
          } catch (e) {
            fail(e);
          }
        },
      },
      },
    );
  } catch (e) {
    refreshFolders([parent, ...from.keys()]);
    fail(e);
  }
}

export async function copyTo(nodes: Node[], parent: number) {
  if (refuseInto(parent)) return;
  const tid = toast.loading(t("files.toast.copying", 'Copying {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}}…', nv(nodes)));
  try {
    const r = await api.post<{ items: Node[] }>("/api/nodes/copy", { ids: nodes.map((n) => n.id), parent });
    await loadFolder(parent);
    toast.success(t("files.toast.copied", 'Copied {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}} to {folder}', { ...nv(nodes), folder: folderName(parent) }), {
      id: tid,
      action: r.items.length ? { label: show(), onClick: () => navigate(`/drive/${parent}`) } : undefined,
    });
  } catch (e) {
    toast.error((e as Error).message, { id: tid });
  }
}

export async function downloadNodes(nodes: Node[]) {
  if (nodes.length === 1 && !nodes[0].folder) return download(fileUrl(nodes[0], true));
  const ids = nodes.map((n) => n.id);
  const tid = toast.loading(t("files.toast.zip", 'Preparing a ZIP of {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}}…', nv(nodes)));
  try {
    // measured first: a ZIP over the limits is refused here, as a toast, not as a failed download
    await zipCheck(ids);
  } catch (e) {
    toast.error((e as Error).message, { id: tid });
    return;
  }
  download(zipUrl(ids));
  toast(t("files.toast.zip_started", 'Preparing a ZIP of {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}}: it starts in a moment', nv(nodes)), { id: tid });
}

const clip = (nodes: Node[], cut: boolean) => clipboard.set({ ids: nodes.map((n) => n.id), names: nodes.map((n) => n.name), parents: nodes.map((n) => n.parent), cut });

export function cut(nodes: Node[]) {
  clip(nodes, true);
  toast(t("files.toast.cut", 'Cut {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}}: open a folder and press ⌘V to move {single, select, yes {it} other {them}}', nv(nodes)));
}

export function copy(nodes: Node[]) {
  clip(nodes, false);
  toast(t("files.toast.clipped", 'Copied {single, select, yes {"{name}"} other {{count, plural, one {# item} other {# items}}}}: open a folder and press ⌘V to paste', nv(nodes)));
}

export async function paste(into: number) {
  const c = clipboard.get();
  if (!c || refuseInto(into)) return;
  const nodes = c.ids.map((id, i) => ({ id, name: c.names[i], parent: c.parents[i] }) as Node);
  if (c.cut) {
    clipboard.set(null);
    await moveTo(nodes, into);
  } else await copyTo(nodes, into);
}
