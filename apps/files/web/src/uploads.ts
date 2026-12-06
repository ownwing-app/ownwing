// Uploads, resumable: each file is announced (POST /api/uploads), then sent in chunks (three at a
// time, each with its SHA-256 in Content-Digest), retried on its own when one fails, and resumed
// from the chunks the server still misses. Folders keep their shape: a dropped folder is made
// first ("keep both" when its name is taken), then each file names the folders it sits in.
import { useSyncExternalStore } from "react";
import { toast } from "sonner";
import { api, ApiError, type Node } from "./api";
import { loadFolder, staleLists } from "./store";
import { t } from "./i18n";

export type State = "queued" | "sending" | "done" | "failed" | "cancelled";

export interface Task {
  key: number;
  file: File;
  name: string;
  parent: number;
  dirs: string[];
  size: number;
  sent: number;
  state: State;
  error?: string;
  upload?: string;
  node?: Node;
  /** shown as "in Folder" */
  where: string;
}

let tasks: Task[] = [];
let seq = 0;
const listeners = new Set<() => void>();
let version = 0;
const emit = () => {
  version++;
  listeners.forEach((l) => l());
};

export function useUploads() {
  useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => version,
  );
  return tasks;
}

const FILES_AT_ONCE = 2;
/** marks an empty folder found in a drop (never a real file: it has no bytes and no type) */
const EMPTY = "\u0000files-empty-folder";
const CHUNKS_AT_ONCE = 3;

/** A file with the folders it sits in (relative to what was dropped). */
export interface Picked {
  file: File;
  path: string[];
}

/** Files from an <input>: plain files, or a whole folder (webkitdirectory). */
export function fromInput(list: FileList): Picked[] {
  return [...list].map((f) => {
    const rel = (f as File & { webkitRelativePath?: string }).webkitRelativePath;
    const parts = rel ? rel.split("/").filter(Boolean) : [f.name];
    return { file: f, path: parts.slice(0, -1) };
  });
}

/** Files and folders dropped on the page, folders walked to the end. */
export async function fromDrop(dt: DataTransfer): Promise<Picked[]> {
  const entries = [...dt.items].map((i) => (i.kind === "file" ? i.webkitGetAsEntry?.() : null));
  if (!entries.some(Boolean)) return [...dt.files].map((f) => ({ file: f, path: [] }));
  const out: Picked[] = [];
  const walk = async (e: FileSystemEntry, path: string[]): Promise<void> => {
    if (e.isFile) {
      const f = await new Promise<File>((res, rej) => (e as FileSystemFileEntry).file(res, rej));
      out.push({ file: f, path });
    } else if (e.isDirectory) {
      const reader = (e as FileSystemDirectoryEntry).createReader();
      // readEntries answers in batches until it returns none
      for (;;) {
        const batch = await new Promise<FileSystemEntry[]>((res, rej) => reader.readEntries(res, rej));
        if (!batch.length) break;
        for (const c of batch) await walk(c, [...path, e.name]);
      }
      // an empty folder still comes along
      const mine = [...path, e.name];
      if (!out.some((p) => mine.every((seg, i) => p.path[i] === seg))) out.push({ file: new File([], EMPTY), path: mine });
    }
  };
  for (const e of entries) if (e) await walk(e, []);
  return out;
}

/** Queues files into a folder. Top-level folders are made first, keeping both names when taken. */
export async function enqueue(picked: Picked[], parent: number, where: string) {
  if (!picked.length) return;
  const tops = new Map<string, number>();
  for (const p of picked) {
    if (!p.path.length || tops.has(p.path[0])) continue;
    try {
      const r = await api.post<{ node: Node }>("/api/nodes", { parent, name: p.path[0], keep: true });
      tops.set(p.path[0], r.node.id);
    } catch (e) {
      toast.error(t("files.upload.folder_failed", 'Couldn\'\'t make the folder "{name}": {reason}', { name: p.path[0], reason: (e as Error).message }));
      return;
    }
  }
  if (tops.size) void loadFolder(parent);
  for (const p of picked) {
    const inTop = p.path.length ? tops.get(p.path[0])! : parent;
    const dirs = p.path.slice(1);
    if (p.file.name === EMPTY && p.file.size === 0 && p.file.type === "") {
      // an empty folder inside a dropped folder: made with the folders above it
      if (dirs.length) await api.post("/api/nodes", { parent: inTop, dirs }).catch(() => {});
      continue;
    }
    tasks.push({ key: ++seq, file: p.file, name: p.file.name, parent: inTop, dirs, size: p.file.size, sent: 0, state: "queued", where });
  }
  emit();
  pump();
}

let running = 0;
function pump() {
  while (running < FILES_AT_ONCE) {
    const t = tasks.find((x) => x.state === "queued");
    if (!t) break;
    running++;
    t.state = "sending";
    emit();
    send(t)
      .catch((e) => {
        if (cancelled(t)) return;
        t.state = "failed";
        t.error = e instanceof ApiError ? e.message : (e as Error).message;
      })
      .finally(() => {
        running--;
        emit();
        pump();
        if (!tasks.some((x) => x.state === "queued" || x.state === "sending")) finished();
      });
  }
}

async function digest(buf: ArrayBuffer): Promise<string | undefined> {
  if (!crypto.subtle) return undefined; // http on a LAN address: no Web Crypto, the server's size check still holds
  const h = new Uint8Array(await crypto.subtle.digest("SHA-256", buf));
  let s = "";
  for (const b of h) s += String.fromCharCode(b);
  return btoa(s);
}

/** (a function, so TypeScript doesn't narrow the state across awaits: Cancel changes it meanwhile) */
const cancelled = (t: Task) => t.state === "cancelled";

async function send(task: Task) {
  if (!task.upload) {
    const r = await api.post<{ id: string; chunk: number; chunks: number; received: number[] }>("/api/uploads", {
      parent: task.parent,
      dirs: task.dirs,
      name: task.name,
      size: task.size,
      mtime: task.file.lastModified || undefined,
    });
    task.upload = r.id;
  }
  const st = await api.get<{ chunk: number; chunks: number; received: number[]; node?: Node }>(`/api/uploads/${task.upload}`);
  if (st.node) {
    task.node = st.node;
    task.state = "done";
    task.sent = task.size;
    return;
  }
  const have = new Set(st.received);
  const todo = [...Array(st.chunks).keys()].filter((n) => !have.has(n));
  task.sent = Math.min(task.size, have.size * st.chunk);
  emit();
  let next = 0;
  const worker = async () => {
    while (next < todo.length) {
      if (cancelled(task)) return;
      const n = todo[next++];
      const blob = task.file.slice(n * st.chunk, Math.min(task.size, (n + 1) * st.chunk));
      const buf = await blob.arrayBuffer();
      const d = await digest(buf);
      for (let attempt = 0; ; attempt++) {
        try {
          const r = await api.put<{ done: boolean; node?: Node }>(`/api/uploads/${task.upload}/${n}`, buf, { headers: d ? { "Content-Digest": `sha-256=:${d}:` } : {} });
          task.sent = Math.min(task.size, task.sent + buf.byteLength);
          if (r.done && r.node) task.node = r.node;
          emit();
          break;
        } catch (e) {
          // a full drive or a refusal won't get better by trying again
          if (e instanceof ApiError && e.status >= 400 && e.status < 500 && e.status !== 408 && e.status !== 429) throw e;
          if (e instanceof ApiError && e.status === 507) throw e;
          if (attempt >= 4 || cancelled(task)) throw e;
          await new Promise((r) => setTimeout(r, 800 * 2 ** attempt));
        }
      }
    }
  };
  await Promise.all(Array.from({ length: Math.min(CHUNKS_AT_ONCE, todo.length) }, worker));
  if (cancelled(task)) return;
  if (!task.node) {
    const end = await api.get<{ node?: Node }>(`/api/uploads/${task.upload}`);
    if (!end.node) throw new Error(t("files.upload.unconfirmed", "The server didn't confirm this file; retry."));
    task.node = end.node;
  }
  task.state = "done";
  task.sent = task.size;
  void loadFolder(task.node.parent ?? 1);
}

function finished() {
  staleLists();
  const done = tasks.filter((t) => t.state === "done");
  const renamed = done.filter((t) => t.node && t.node.name !== t.name);
  if (renamed.length === 1) toast(t("files.upload.renamed_one", '"{name}" was already there: kept both, the new one is "{kept}".', { name: renamed[0].name, kept: renamed[0].node!.name }));
  else if (renamed.length > 1) toast(t("files.upload.renamed_many", '{count, plural, one {# name was already taken: kept both, with "(2)" on the new one.} other {# names were already taken: kept both, with "(2)" on the new ones.}}', { count: renamed.length }));
}

export function retry(key: number) {
  const t = tasks.find((x) => x.key === key);
  if (!t || t.state !== "failed") return;
  t.state = "queued";
  t.error = undefined;
  emit();
  pump();
}

export function retryAll() {
  tasks.filter((t) => t.state === "failed").forEach((t) => retry(t.key));
}

export function cancel(key: number) {
  const t = tasks.find((x) => x.key === key);
  if (!t || t.state === "done") return;
  t.state = "cancelled";
  if (t.upload) void api.del(`/api/uploads/${t.upload}`).catch(() => {});
  emit();
}

export function clearFinished() {
  tasks = tasks.filter((t) => t.state === "queued" || t.state === "sending" || t.state === "failed");
  emit();
}

export const busy = () => tasks.some((t) => t.state === "queued" || t.state === "sending");

// leaving the page mid-upload asks first
addEventListener("beforeunload", (e) => {
  if (busy()) e.preventDefault();
});
