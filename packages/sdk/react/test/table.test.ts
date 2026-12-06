// The table's logic: rows and keys, cells through the helpers, the stable sort (nulls last), the sort cycle,
// widths and where they are remembered.
import { describe, expect, it } from "vitest";
import type { Block, Env, Json } from "@ownwing/sdk/ui";
import { EnvStore } from "../src/runtime/env.ts";
import { MAX_REMEMBERED, WidthStore, buildRows, cellText, clampWidth, compareKeys, nextSort, readSort, sortRows, widthKey, type Column } from "../src/runtime/table.ts";

const env: Env = new EnvStore({ locale: "en-US", timeZone: "UTC", app: { id: "a", name: "A", color: "#000" }, person: { sub: "s", name: "N", username: "n" } }, () => new Date("2026-03-11T10:00:00Z")).get();
const col = (c: Partial<Column> & { id: string }): Column => ({ title: c.id, value: "=item", ...c });
const rows = (keys: Json[]) => keys.map((k, index) => ({ k, index, name: `r${index}` }));
const order = (keys: Json[], dir: "asc" | "desc") => sortRows(rows(keys), (r) => r.k, dir).map((r) => r.name);

describe("sorting", () => {
  it("orders numbers, then strings (by code point), then booleans (false first), then other values (in order)", () => {
    const keys: Json[] = [[1], "b", true, 2, "a", false, { x: 1 }, 1, "B"];
    expect(order(keys, "asc")).toEqual(["r7", "r3", "r8", "r4", "r1", "r5", "r2", "r0", "r6"]);
  });
  it("compares strings by code point, not by UTF-16 unit or locale", () => {
    expect(compareKeys("Z", "a")).toBeLessThan(0);
    expect(compareKeys("\u{1F600}", "～")).toBeGreaterThan(0); // astral after a BMP char above the surrogates
    expect(compareKeys("ab", "abc")).toBeLessThan(0);
    expect(compareKeys("", "a")).toBeLessThan(0);
    expect(compareKeys("a", "a")).toBe(0);
  });
  it("is stable: equal keys keep source order, in desc too", () => {
    const keys: Json[] = [2, 1, 2, 1, 2];
    expect(order(keys, "asc")).toEqual(["r1", "r3", "r0", "r2", "r4"]);
    expect(order(keys, "desc")).toEqual(["r0", "r2", "r4", "r1", "r3"]);
  });
  it("puts null last in both directions (and nulls keep source order)", () => {
    const keys: Json[] = [null, 3, null, 1, 2];
    expect(order(keys, "asc")).toEqual(["r3", "r4", "r1", "r0", "r2"]);
    expect(order(keys, "desc")).toEqual(["r1", "r4", "r3", "r0", "r2"]);
  });
  it("does not move rows whose keys are all 'other' values", () => {
    expect(order([{ a: 1 }, [2], { b: 3 }], "desc")).toEqual(["r0", "r1", "r2"]);
  });
  it("sorts a thousand rows without changing the input", () => {
    const input = rows(Array.from({ length: 1000 }, (_, i) => (i * 7919) % 101));
    const copy = [...input];
    const out = sortRows(input, (r) => r.k, "asc");
    expect(input).toEqual(copy);
    for (let i = 1; i < out.length; i++) {
      expect(out[i - 1]!.k as number).toBeLessThanOrEqual(out[i]!.k as number);
      if (out[i - 1]!.k === out[i]!.k) expect(out[i - 1]!.index).toBeLessThan(out[i]!.index);
    }
  });
  it("cycles asc, desc, source order on a header tap", () => {
    let s = nextSort({ by: null, dir: "asc" }, "date");
    expect(s).toEqual({ by: "date", dir: "asc" });
    s = nextSort(s, "date");
    expect(s).toEqual({ by: "date", dir: "desc" });
    s = nextSort(s, "date");
    expect(s).toEqual({ by: null, dir: "asc" });
    expect(nextSort({ by: "a", dir: "desc" }, "b")).toEqual({ by: "b", dir: "asc" });
  });
  it("reads the state's {by, dir}: only a sortable column counts", () => {
    const cols = [col({ id: "a", sortable: true }), col({ id: "b" })];
    expect(readSort({ by: "a", dir: "desc" }, cols)).toEqual({ by: "a", dir: "desc" });
    expect(readSort({ by: "b", dir: "desc" }, cols).by).toBeNull();
    expect(readSort({ by: "zz" }, cols).by).toBeNull();
    expect(readSort(null, cols)).toEqual({ by: null, dir: "asc" });
    expect(readSort("a", cols).by).toBeNull();
  });
});

describe("rows and cells", () => {
  const block = (extra: Record<string, unknown>) => ({ type: "table", rows: "=data.r", key: "=item.id", columns: [], ...extra }) as unknown as Block;
  it("gives each row its key, item and index, and drops the second of two equal keys", () => {
    const log: string[] = [];
    const out = buildRows(block({}), { data: { r: [{ id: "a" }, { id: "b" }, { id: "a" }] } }, env, (m) => log.push(m));
    expect(out.map((r) => [r.key, r.index])).toEqual([["a", 0], ["b", 1]]);
    expect(log[0]).toMatch(/two rows with the key a/);
    expect(out[1]!.scope).toMatchObject({ index: 1, item: { id: "b" } });
  });
  it("is empty when rows isn't a list", () => {
    expect(buildRows(block({}), { data: { r: null } }, env)).toEqual([]);
  });
  it("formats through the helpers: number, currency (an expression allowed), percent, date, duration", () => {
    const scope = { item: { c: "EUR" } };
    expect(cellText(col({ id: "n", format: "number", decimals: 1 }), 1234.56, scope, env)).toBe("1,234.6");
    expect(cellText(col({ id: "n", format: "number", sign: "always" }), 5, scope, env)).toBe("+5");
    expect(cellText(col({ id: "c", format: "currency", currency: "=item.c" }), 540, scope, env)).toBe("€540.00");
    expect(cellText(col({ id: "p", format: "percent", decimals: 1 }), 0.256, scope, env)).toBe("25.6%");
    expect(cellText(col({ id: "d", format: "date" }), "2026-12-03", scope, env)).toBe("Dec 3, 2026");
    expect(cellText(col({ id: "d", format: "date", dateStyle: "dayMonth" }), "2026-12-03", scope, env)).toBe("Dec 3");
    expect(cellText(col({ id: "t", format: "duration", durationFormat: "hm" }), 21600000, scope, env)).toBe("6:00");
    expect(cellText(col({ id: "t", format: "duration" }), 52200000, scope, env)).toBe("14:30:00");
  });
  it("shows an empty cell for null and the raw value when a format fails (and logs)", () => {
    const log: string[] = [];
    expect(cellText(col({ id: "n", format: "number" }), null, {}, env)).toBe("");
    expect(cellText(col({ id: "n", format: "number" }), "abc", {}, env, (m) => log.push(m))).toBe("abc");
    expect(cellText(col({ id: "c", format: "currency" }), 5, {}, env, (m) => log.push(m))).toBe("5"); // currency is required
    expect(log).toHaveLength(2);
    expect(cellText(col({ id: "t" }), 12, {}, env)).toBe("12");
    expect(cellText(col({ id: "t" }), true, {}, env)).toBe("true");
  });
});

class MemoryStorage {
  data = new Map<string, string>();
  getItem = (k: string) => this.data.get(k) ?? null;
  setItem = (k: string, v: string) => void this.data.set(k, v);
  removeItem = (k: string) => void this.data.delete(k);
}

describe("widths", () => {
  it("clamp between the column's minimum and 2,000", () => {
    expect(clampWidth(10, 80)).toBe(80);
    expect(clampWidth(500.4, 80)).toBe(500);
    expect(clampWidth(99999, 80)).toBe(2000);
  });
  it("are keyed by extension, screen path without its query, table and column", () => {
    expect(widthKey("tasks", "/api/ui/entries?x=1#top", "t", "date")).toBe(widthKey("tasks", "/api/ui/entries", "t", "date"));
    expect(widthKey("tasks", "/api/ui/a", "t", "date")).not.toBe(widthKey("tasks", "/api/ui/b", "t", "date"));
    expect(widthKey("a", "/p", "t", "c")).not.toBe(widthKey("b", "/p", "t", "c"));
  });
  it("are remembered per key and forgotten on delete or sign-out", () => {
    const st = new WidthStore(() => new MemoryStorage());
    const mem = new MemoryStorage();
    const s = new WidthStore(() => mem);
    s.set("k1", 240);
    s.set("k2", 300);
    expect(s.get("k1")).toBe(240);
    s.delete("k1");
    expect(s.get("k1")).toBeUndefined();
    expect(s.get("k2")).toBe(300);
    s.clear();
    expect(s.get("k2")).toBeUndefined();
    expect(st.get("nothing")).toBeUndefined();
  });
  it("keep the newest 200 and drop the oldest", () => {
    const mem = new MemoryStorage();
    let t = 0;
    const s = new WidthStore(() => mem, () => ++t);
    for (let i = 0; i < MAX_REMEMBERED + 5; i++) s.set(`k${i}`, 100 + i);
    expect(s.get("k0")).toBeUndefined();
    expect(s.get("k4")).toBeUndefined();
    expect(s.get("k5")).toBe(105);
    expect(s.get(`k${MAX_REMEMBERED + 4}`)).toBe(100 + MAX_REMEMBERED + 4);
    expect(Object.keys(JSON.parse(mem.getItem("ownwing-ui:table-widths")!)).length).toBe(MAX_REMEMBERED);
  });
  it("never throw when storage is blocked, full or corrupt", () => {
    const blocked = new WidthStore(() => { throw new Error("SecurityError"); });
    expect(() => blocked.set("k", 100)).not.toThrow();
    expect(blocked.get("k")).toBeUndefined();
    expect(() => blocked.clear()).not.toThrow();
    const full = new WidthStore(() => ({ getItem: () => null, setItem: () => { throw new Error("QuotaExceededError"); }, removeItem: () => undefined }));
    expect(() => full.set("k", 100)).not.toThrow();
    const mem = new MemoryStorage();
    mem.setItem("ownwing-ui:table-widths", "{not json");
    expect(new WidthStore(() => mem).get("k")).toBeUndefined();
    mem.setItem("ownwing-ui:table-widths", JSON.stringify({ k: { w: "wide", t: 1 }, j: { w: 5, t: 1 }, ok: { w: 120, t: 1 } }));
    const s = new WidthStore(() => mem);
    expect(s.get("k")).toBeUndefined();
    expect(s.get("j")).toBeUndefined(); // under 20 points: ignored
    expect(s.get("ok")).toBe(120);
    expect(new WidthStore(() => null).get("k")).toBeUndefined();
  });
});
