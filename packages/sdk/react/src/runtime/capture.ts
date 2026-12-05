// The `capture` action (README § 4.5): a `photo` field registers how to open its camera or scanner under
// its two names (`<form id>.<name>` and its `bind` path); the action looks the field up and opens it.
const openers = new Map<string, () => void>();

/** A photo field's way to open itself; give every name the field answers to. Returns the unregister function. */
export function registerCapture(keys: string[], open: () => void): () => void {
  for (const k of keys) openers.set(k, open);
  return () => {
    for (const k of keys) if (openers.get(k) === open) openers.delete(k);
  };
}

/** Opens the field named `key`; false when no such field is on screen. */
export function runCapture(key: string): boolean {
  const open = openers.get(key);
  if (!open) return false;
  open();
  return true;
}
