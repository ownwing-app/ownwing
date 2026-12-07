// Persisted state (packages/contracts/ui/README.md § 7, revision 3): the keys a screen's `persist` names are kept on this device,
// in `localStorage` of the extension's own origin, prefixed with the person's `sub`, at most 64 KiB per person (and
// extension: the origin is the extension's), and deleted when the person signs out.
import type { Json } from "@ownwing/sdk/ui";
import { warn } from "./values.ts";

export const PERSIST_LIMIT = 64 * 1024;
const ROOT = "ow.persist.";

export class PersistStore {
  private prefix: string;
  constructor(sub: string, private storage: Storage | null = safeStorage()) {
    this.prefix = `${ROOT}${sub}.`;
  }

  private name(scope: "screen" | "app", path: string, key: string): string {
    return `${this.prefix}${scope === "app" ? "app" : `screen:${path.split("?")[0]}`}|${key}`;
  }

  /** The stored value, or undefined when there is none (or it can't be read). */
  read(scope: "screen" | "app", path: string, key: string): Json | undefined {
    try {
      const raw = this.storage?.getItem(this.name(scope, path, key));
      return raw == null ? undefined : (JSON.parse(raw) as Json);
    } catch {
      return undefined;
    }
  }

  /** Stores a value; false when it would take this person's store beyond 64 KiB (it is dropped and logged). */
  write(scope: "screen" | "app", path: string, key: string, value: Json): boolean {
    if (!this.storage) return false;
    const name = this.name(scope, path, key);
    const text = JSON.stringify(value);
    if (text === undefined) return false;
    try {
      let others = 0;
      for (let i = 0; i < this.storage.length; i++) {
        const k = this.storage.key(i);
        if (k && k.startsWith(this.prefix) && k !== name) others += k.length + (this.storage.getItem(k)?.length ?? 0);
      }
      if (others + name.length + text.length > PERSIST_LIMIT) {
        warn(`persist: ${key} would take the saved state beyond ${PERSIST_LIMIT / 1024} KiB: not saved`);
        return false;
      }
      this.storage.setItem(name, text);
      return true;
    } catch {
      return false;
    }
  }

  /** Deletes everything this person persisted here (sign-out). */
  clear() {
    if (!this.storage) return;
    try {
      const gone: string[] = [];
      for (let i = 0; i < this.storage.length; i++) {
        const k = this.storage.key(i);
        if (k && k.startsWith(this.prefix)) gone.push(k);
      }
      for (const k of gone) this.storage.removeItem(k);
    } catch {
      /* nothing to do */
    }
  }
}

function safeStorage(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

/** Every person's persisted state on this origin (a sign-out that doesn't know the `sub`). */
export function clearAllPersisted(storage: Storage | null = safeStorage()) {
  if (!storage) return;
  try {
    const gone: string[] = [];
    for (let i = 0; i < storage.length; i++) {
      const k = storage.key(i);
      if (k && k.startsWith(ROOT)) gone.push(k);
    }
    for (const k of gone) storage.removeItem(k);
  } catch {
    /* nothing to do */
  }
}
