// The block mapping: every block of the schema is drawn, children expand (repeat, if, switch),
// the placeholder and fallback for the unknown, and a document's limits.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Block } from "@ownwing/sdk/ui";
import { expand, KNOWN_BLOCKS, LIMIT_ITEMS } from "../src/runtime/expand.ts";
import { bodyNeedsScroll, countBlocks, judge } from "../src/runtime/document.ts";
import { registered } from "../src/ui/block.tsx";
import "../src/ui/register.ts";
import { EnvStore } from "../src/runtime/env.ts";

const schema = JSON.parse(readFileSync(join(import.meta.dirname, "../../../contracts/ui/schema.json"), "utf8"));
const types: string[] = schema.$defs.node.properties.type.enum;
const env = new EnvStore({ locale: "en-US", timeZone: "UTC", app: { id: "a", name: "A", color: "#000" }, person: { sub: "s", name: "N", username: "n" } }, () => new Date("2026-03-11T10:00:00Z")).get();
const blocks = (list: unknown[]) => list as Block[];

describe("the block mapping", () => {
  it("draws every block type of the schema (and no other), revision 2's included", () => {
    expect([...KNOWN_BLOCKS].sort()).toEqual([...types].sort());
    for (const t of ["timer", "document", "table", "richtext"]) expect(KNOWN_BLOCKS.has(t), t).toBe(true);
  });
  it("has a component registered for every type that draws (repeat, if and switch expand into their parent)", () => {
    const expanding = new Set(["repeat", "if", "switch"]);
    for (const t of types) if (!expanding.has(t)) expect(registered(t), t).toBe(true);
  });
});

describe("expand", () => {
  it("replaces a repeat by its items, in order, with item and index in scope", () => {
    const out = expand(blocks([{ type: "repeat", items: "=[10, 20, 30]", key: "=n", as: "n", template: { type: "text", text: "=n" } }]), {}, env);
    expect(out.map((e) => e.scope.n)).toEqual([10, 20, 30]);
    expect(out.map((e) => e.scope.index)).toEqual([0, 1, 2]);
    expect(new Set(out.map((e) => e.key)).size).toBe(3);
  });
  it("names the repeat's variables with as and indexAs", () => {
    const out = expand(blocks([{ type: "repeat", items: "=['a']", key: "=x", as: "x", indexAs: "i", template: { type: "text", text: "" } }]), {}, env);
    expect(out[0]!.scope).toMatchObject({ x: "a", i: 0 });
  });
  it("drops the second of two equal keys and warns", () => {
    const log: string[] = [];
    const out = expand(blocks([{ type: "repeat", items: "=[1, 1, 2]", key: "=item", template: { type: "text", text: "" } }]), {}, env, (m) => log.push(m));
    expect(out).toHaveLength(2);
    expect(log[0]).toMatch(/two items with the key 1/);
  });
  it(`draws at most ${LIMIT_ITEMS} items`, () => {
    const out = expand(blocks([{ type: "repeat", items: "=range(6000)", key: "=item", template: { type: "text", text: "" } }]), {}, env, () => {});
    expect(out).toHaveLength(LIMIT_ITEMS);
  });
  it("expands repeats inside repeats with both names in scope", () => {
    const inner = { type: "repeat", items: "=g.items", key: "=x", as: "x", template: { type: "text", text: "=x" } };
    const out = expand(blocks([{ type: "repeat", items: "=[{items: [1, 2]}, {items: [3]}]", key: "=index", as: "g", template: { type: "vstack", children: [inner] } }]), {}, env);
    expect(out).toHaveLength(2);
    const nested = expand(out[0]!.block.children as Block[], out[0]!.scope, env);
    expect(nested.map((e) => e.scope.x)).toEqual([1, 2]);
  });
  it("leaves out a block whose own if is falsy", () => {
    const out = expand(blocks([{ type: "text", text: "a", if: "=false" }, { type: "text", text: "b", if: "=1 == 1" }, { type: "text", text: "c" }]), {}, env);
    expect(out.map((e) => e.block.text)).toEqual(["b", "c"]);
  });
  it("replaces if by its chosen branch and switch by its case or default", () => {
    const yes = { type: "text", text: "yes" };
    const no = { type: "text", text: "no" };
    expect(expand(blocks([{ type: "if", cond: "=true", then: yes, else: no }]), {}, env)[0]!.block).toBe(yes);
    expect(expand(blocks([{ type: "if", cond: "=false", then: yes, else: no }]), {}, env)[0]!.block).toBe(no);
    expect(expand(blocks([{ type: "if", cond: "=false", then: yes }]), {}, env)).toEqual([]);
    const sw = (v: string) => expand(blocks([{ type: "switch", value: v, cases: { a: yes }, default: no }]), {}, env)[0]!.block;
    expect(sw("='a'")).toBe(yes);
    expect(sw("='z'")).toBe(no);
  });
  it("gives a failing repeat expression no items, never an error", () => {
    expect(expand(blocks([{ type: "repeat", items: "=nope.x", key: "=item", template: { type: "text", text: "" } }]), {}, env, () => {})).toEqual([]);
  });
});

describe("documents", () => {
  const ok = { version: 1, body: { type: "text", text: "hi" } };
  it("accepts a plain document", () => expect(judge(ok, 100)).toEqual({ ok: true }));
  it("shows a newer version as the placeholder alone", () => expect(judge({ ...ok, version: 2 }, 100)).toEqual({ ok: false, why: "version" }));
  it("refuses a document over 512 KiB", () => expect(judge(ok, 512 * 1024 + 1)).toEqual({ ok: false, why: "size" }));
  it("refuses more than 5,000 blocks and more than 48 levels", () => {
    expect(judge({ version: 1, body: { type: "vstack", children: Array.from({ length: 5001 }, () => ({ type: "spacer" })) } }, 100)).toEqual({ ok: false, why: "size" });
    let deep: Record<string, unknown> = { type: "spacer" };
    for (let i = 0; i < 48; i++) deep = { type: "vstack", children: [deep] };
    expect(judge({ version: 1, body: deep }, 100)).toEqual({ ok: false, why: "size" });
  });
  it("counts the blocks inside templates, branches and tabs", () => {
    expect(countBlocks({ type: "repeat", template: { type: "text" } }).count).toBe(2);
    expect(countBlocks({ type: "if", then: { type: "text" }, else: { type: "text" } }).count).toBe(3);
    expect(countBlocks({ type: "tabs", tabs: [{ body: { type: "text" } }, { body: { type: "text" } }] }).count).toBe(3);
  });
  it("scrolls a body that isn't a list, settings, form, tabs or scroll — unless a stack carries a scroll of its own", () => {
    expect(bodyNeedsScroll({ type: "vstack", children: [] } as unknown as Block)).toBe(true);
    for (const t of ["list", "settings", "form", "tabs", "scroll"]) expect(bodyNeedsScroll({ type: t } as unknown as Block)).toBe(false);
    expect(bodyNeedsScroll({ type: "vstack", children: [{ type: "text" }, { type: "scroll", grow: 1 }] } as unknown as Block)).toBe(false);
  });
  it("accepts every example of packages/contracts/ui/examples", () => {
    for (const f of ["tasks", "task", "task-new", "settings", "overview", "planner-month", "planner-week"]) {
      const d = JSON.parse(readFileSync(join(import.meta.dirname, `../../../contracts/ui/examples/${f}.json`), "utf8"));
      expect(judge(d, JSON.stringify(d).length), f).toEqual({ ok: true });
    }
  });
});
