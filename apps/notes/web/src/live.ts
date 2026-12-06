// Live editing (packages/contracts/notes/README.md § Live editing): one WebSocket per open note, JSON frames
// carrying base64 Yjs updates and y-protocols awareness updates. The Y.Doc is the note: TipTap edits
// it, this sends what changed and applies what others changed. After `hello`, the whole local state
// goes back once, so edits made while offline merge (Yjs merges; sending what the server already has
// changes nothing). It reconnects by itself, waiting longer each time.
import * as Y from "yjs";
import { Awareness, applyAwarenessUpdate, encodeAwarenessUpdate, removeAwarenessStates } from "y-protocols/awareness";
import { fromB64, toB64, type Role } from "./api";

export interface Peer {
  id: string;
  sub: string;
  name: string;
  color: string;
  client?: number;
}

export type Status = "connecting" | "live" | "offline";

export interface LiveState {
  status: Status;
  /** everyone here, you included */
  peers: Peer[];
  you: string | null;
  role: Role | null;
  /** the last time the server said a change of ours is on disk */
  savedAt: number | null;
  /** changes of ours the server hasn't confirmed yet */
  pending: boolean;
  error: string | null;
}

const REMOTE = Symbol("remote");

export class LiveNote {
  readonly awareness: Awareness;
  state: LiveState = { status: "connecting", peers: [], you: null, role: null, savedAt: null, pending: false, error: null };
  private ws: WebSocket | null = null;
  private listeners = new Set<() => void>();
  private retry = 0;
  private timer = 0;
  private closed = false;
  private started = false;
  private onDoc: (u: Uint8Array, origin: unknown) => void;
  private onAwareness: (c: { added: number[]; updated: number[]; removed: number[] }, origin: unknown) => void;

  constructor(
    private readonly noteId: string,
    readonly doc: Y.Doc,
  ) {
    this.awareness = new Awareness(doc);
    this.onDoc = (u, origin) => {
      if (origin === REMOTE) return;
      this.send({ type: "update", update: toB64(u) });
      this.set({ pending: true });
    };
    this.onAwareness = ({ added, updated, removed }, origin) => {
      if (origin === REMOTE) return;
      const changed = [...added, ...updated, ...removed].filter((c) => c === doc.clientID);
      if (changed.length) this.send({ type: "awareness", update: toB64(encodeAwarenessUpdate(this.awareness, changed)) });
    };
  }

  /** Listens to the document and opens the socket (again after `stop`). */
  start() {
    if (!this.closed && this.started) return;
    this.closed = false;
    this.started = true;
    this.doc.on("update", this.onDoc);
    this.awareness.on("update", this.onAwareness);
    this.connect();
  }

  subscribe = (f: () => void) => {
    this.listeners.add(f);
    return () => {
      this.listeners.delete(f);
    };
  };

  getState = () => this.state;

  private set(p: Partial<LiveState>) {
    this.state = { ...this.state, ...p };
    this.listeners.forEach((l) => l());
  }

  private send(m: unknown) {
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify(m));
  }

  private connect() {
    if (this.closed) return;
    const proto = location.protocol === "https:" ? "wss:" : "ws:";
    const ws = new WebSocket(`${proto}//${location.host}/api/notes/${encodeURIComponent(this.noteId)}/live`);
    this.ws = ws;
    this.set({ status: "connecting" });
    ws.onmessage = (e) => {
      let m: Record<string, unknown>;
      try {
        m = JSON.parse(String(e.data));
      } catch {
        return;
      }
      this.receive(m);
    };
    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.ws = null;
      // others' cursors fade: they come back with the next hello
      const others = [...this.awareness.getStates().keys()].filter((c) => c !== this.doc.clientID);
      removeAwarenessStates(this.awareness, others, REMOTE);
      this.set({ status: "offline", peers: [] });
      if (this.closed) return;
      const wait = Math.min(30_000, 500 * 2 ** this.retry++) * (0.75 + Math.random() * 0.5);
      this.timer = window.setTimeout(() => this.connect(), wait);
    };
  }

  private receive(m: Record<string, unknown>) {
    switch (m.type) {
      case "hello": {
        this.retry = 0;
        if (typeof m.doc === "string" && m.doc) Y.applyUpdate(this.doc, fromB64(m.doc), REMOTE);
        this.set({ status: "live", you: String(m.you ?? ""), role: (m.role as Role) ?? null, peers: (m.peers as Peer[]) ?? [], error: null });
        // what we wrote while away (or before the socket opened) goes back in one update
        this.send({ type: "update", update: toB64(Y.encodeStateAsUpdate(this.doc)) });
        const mine = this.awareness.getLocalState();
        if (mine) this.send({ type: "awareness", update: toB64(encodeAwarenessUpdate(this.awareness, [this.doc.clientID])) });
        break;
      }
      case "update":
        if (typeof m.update === "string") Y.applyUpdate(this.doc, fromB64(m.update), REMOTE);
        break;
      case "saved":
        this.set({ savedAt: Number(m.at) || Date.now(), pending: false });
        break;
      case "awareness":
        if (typeof m.update === "string") applyAwarenessUpdate(this.awareness, fromB64(m.update), REMOTE);
        break;
      case "peers": {
        const peers = (m.peers as Peer[]) ?? [];
        // a client that left takes its cursor with it
        const here = new Set(peers.map((p) => p.client).filter((c): c is number => typeof c === "number"));
        const gone = [...this.awareness.getStates().keys()].filter((c) => c !== this.doc.clientID && !here.has(c));
        if (gone.length) removeAwarenessStates(this.awareness, gone, REMOTE);
        this.set({ peers });
        break;
      }
      case "error":
        this.set({ error: String(m.error ?? "") });
        break;
    }
  }

  /** Closes the socket and stops listening; `start` opens it again. */
  stop() {
    this.closed = true;
    this.started = false;
    clearTimeout(this.timer);
    this.doc.off("update", this.onDoc);
    this.awareness.off("update", this.onAwareness);
    const ws = this.ws;
    this.ws = null;
    ws?.close();
    this.set({ status: "offline", peers: [] });
  }
}
