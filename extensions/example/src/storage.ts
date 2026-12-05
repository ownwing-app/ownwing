import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { randomBytes } from "node:crypto";
import { join } from "node:path";

/**
 * Where links live. Two lists, both plain JSON files a person can read, back up or move:
 *   shared:   <dataDir>/links.json                  (the app's own data: OWNWING_DATA/links)
 *   private:  <usersDir>/<username>/Links/links.json (their own folder: manifest `storage.perPerson`)
 * One process writes them, synchronously, so two requests never interleave a write.
 */

export type Link = { id: string; title: string; url: string; addedBy: string; addedAt: string };

/** OwnWing usernames: a lowercase letter, then letters, digits or dashes (2–24 in all). */
const USERNAME = /^[a-z][a-z0-9-]{1,23}$/;

export type Change = { list: "shared" | { usr: string }; id: string; op: "add" | "update" | "delete" };

export class Storage {
  constructor(
    private dataDir: string,
    private usersDir: string,
    /** told after every change (the MCP server tells the agents watching that link) */
    public onChange: (change: Change) => void = () => undefined,
  ) {}

  /** The file of a list: "shared", or a username for their private list. */
  file(list: "shared" | { usr: string }): string {
    if (list === "shared") return join(this.dataDir, "links.json");
    // the username comes from a verified token, but a path is a path: check it anyway
    if (!USERNAME.test(list.usr)) throw new Error("not an OwnWing username");
    return join(this.usersDir, list.usr, "Links", "links.json");
  }

  read(list: "shared" | { usr: string }): Link[] {
    try {
      const value: unknown = JSON.parse(readFileSync(this.file(list), "utf8"));
      return Array.isArray(value) ? (value as Link[]) : [];
    } catch {
      return []; // no file yet: an empty list
    }
  }

  private write(list: "shared" | { usr: string }, links: Link[]) {
    const file = this.file(list);
    mkdirSync(join(file, ".."), { recursive: true });
    // write a temporary file, then rename it over: a crash never leaves half a list
    writeFileSync(`${file}.tmp`, JSON.stringify(links, null, 2) + "\n");
    renameSync(`${file}.tmp`, file);
  }

  add(list: "shared" | { usr: string }, link: { title: string; url: string; addedBy: string }): Link {
    const created: Link = { id: randomBytes(9).toString("base64url"), ...link, addedAt: new Date().toISOString() };
    this.write(list, [created, ...this.read(list)]);
    this.onChange({ list, id: created.id, op: "add" });
    return created;
  }

  /** The link changed, or null when there is no such link. */
  update(list: "shared" | { usr: string }, id: string, patch: { title?: string; url?: string }): Link | null {
    const links = this.read(list);
    const i = links.findIndex((l) => l.id === id);
    if (i < 0) return null;
    const next: Link = { ...links[i]!, ...(patch.title !== undefined ? { title: patch.title } : {}), ...(patch.url !== undefined ? { url: patch.url } : {}) };
    links[i] = next;
    this.write(list, links);
    this.onChange({ list, id, op: "update" });
    return next;
  }

  /** false when there was no such link */
  remove(list: "shared" | { usr: string }, id: string): boolean {
    const links = this.read(list);
    const kept = links.filter((l) => l.id !== id);
    if (kept.length === links.length) return false;
    this.write(list, kept);
    this.onChange({ list, id, op: "delete" });
    return true;
  }
}

/** A link worth keeping: http(s) only (no javascript: or data: links), at most 2000 characters. */
export function cleanUrl(input: unknown): string | null {
  if (typeof input !== "string" || input.length > 2000) return null;
  try {
    const u = new URL(input.trim());
    return u.protocol === "http:" || u.protocol === "https:" ? u.toString() : null;
  } catch {
    return null;
  }
}
