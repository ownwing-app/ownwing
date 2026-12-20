import { readdirSync, readFileSync } from "node:fs";
import { Ajv2020 } from "ajv/dist/2020.js";
import { describe, expect, it } from "vitest";
import { evaluate, validateDocument, type Env, type Json } from "../src/ui/index.js";

const read = (rel: string) => readFileSync(new URL(`../../../contracts/ui/${rel}`, import.meta.url), "utf8");
const schemaText = read("schema.json");
const ajv = new Ajv2020({ strict: false, allErrors: true, unicodeRegExp: true });
const ajvValidate = ajv.compile(JSON.parse(schemaText));
const examples = readdirSync(new URL("../../../contracts/ui/examples/", import.meta.url)).filter((f) => f.endsWith(".json"));
const example = (f: string) => JSON.parse(read(`examples/${f}`)) as Record<string, unknown>;

function doc(body: unknown, extra: Record<string, unknown> = {}) {
  return { version: 1, body, ...extra };
}

describe("the schema", () => {
  it("is the SDK's copy (cp packages/contracts/ui/schema.json packages/sdk/typescript/src/ui/schema.json)", () => {
    expect(readFileSync(new URL("../src/ui/schema.json", import.meta.url), "utf8")).toBe(schemaText);
  });
  it("names only icons of icons.json", () => {
    const icons = Object.keys((JSON.parse(read("icons.json")) as { icons: object }).icons).sort();
    expect((JSON.parse(schemaText).$defs.icon.anyOf[0].enum as string[]).slice().sort()).toEqual(icons);
  });
});

describe("the examples", () => {
  it("are all here", () => {
    expect(examples.sort()).toEqual(["accessory.json", "actions.json", "ambient.json", "charts.json", "document.json", "fitness-plan.json", "fitness-progress.json", "fitness-today.json", "gradients.json", "inputs.json", "overview.json", "planner-month.json", "planner-week.json", "richtext.json", "scanner.json", "settings.json", "table.json", "task-new.json", "task.json", "tasks.json", "timer.json"]);
  });
  for (const f of examples) {
    // accessory.json is an accessory document (README § 2.1): validated as one, against the schema's accessory
    const accessory = f === "accessory.json";
    it(`${f} validates, with this validator and with Ajv`, () => {
      const d = example(f);
      const v = validateDocument(d, { accessory });
      expect(v.errors).toEqual([]);
      expect(v.warnings).toEqual([]);
      const check = accessory ? ajv.getSchema(`${JSON.parse(schemaText).$id}#/$defs/accessory`)! : ajvValidate;
      expect(check(d), JSON.stringify(check.errors?.slice(0, 3))).toBe(true);
    });
  }
});

describe("what the validator warns about", () => {
  it("a table nobody gave an id, a document asked to be tapped, undeclared bindings", () => {
    const table = (extra: Record<string, unknown> = {}) => ({ type: "table", rows: "=[]", key: "=item", columns: [{ id: "a", title: "A", value: "=1" }], ...extra });
    expect(validateDocument(doc(table())).warnings.map((w) => w.message).join()).toContain("give the table an id");
    expect(validateDocument(doc(table({ id: "t", sort: "order" }))).warnings.map((w) => w.message).join()).toContain("doesn't declare");
    expect(validateDocument(doc(table({ id: "t" }))).warnings).toEqual([]);
    expect(validateDocument(doc(table({ resizable: false }))).warnings).toEqual([]);
    const gestures = validateDocument(doc({ type: "document", src: "/a.pdf", kind: "pdf", title: "A", onTap: { do: "back" } }));
    expect(gestures.ok).toBe(true);
    expect(gestures.warnings.map((w) => w.message).join()).toContain("handles its own gestures");
  });
  it("a repeat whose key ignores the repeat's own name", () => {
    const rep = (key: string) => doc({ type: "list", children: [{ type: "repeat", items: "=state.xs", as: "link", key, template: { type: "row", title: "=link.t" } }] }, { state: { xs: [] } });
    expect(validateDocument(rep("=item.id")).warnings).toEqual([{ path: "/body/children/0/key", message: expect.stringContaining("every item gets the same key") }]);
    expect(validateDocument(rep("=link.id")).warnings).toEqual([]);
  });
});

describe("what the validator refuses", () => {
  const bad: [string, unknown, string][] = [
    ["no version", { body: { type: "spacer" } }, "needs version"],
    ["an unknown block", doc({ type: "carousel" }), "must be one of"],
    ["a property a block doesn't have", doc({ type: "text", text: "x", colour: "red" }), "isn't a property here"],
    ["a missing required property", doc({ type: "text" }), "needs text"],
    ["a colour that isn't a token", doc({ type: "text", text: "x", color: "fuchsia" }), "isn't"],
    ["an unknown action", doc({ type: "button", label: "Go", action: { do: "eval" } }), "must be one of"],
    ["an action's unknown property", doc({ type: "button", label: "Go", action: { do: "back", to: "/" } }), "isn't a property here"],
    ["an expression that doesn't parse", doc({ type: "text", text: "=1 +" }), "doesn't parse"],
    ["an unknown helper", doc({ type: "text", text: "=shout('x')" }), "no helper named shout"],
    ["an image without alt", doc({ type: "image", src: "/a.png" }), "needs alt"],
    ["a tappable shape without a label", doc({ type: "shape", shape: "circle", onTap: { do: "back" } }), "a11y.label"],
    ["the same id twice", doc({ type: "vstack", children: [{ type: "spacer", id: "a" }, { type: "divider", id: "a" }] }), "also at"],
    ["refreshing a source that isn't there", doc({ type: "button", label: "Go", action: { do: "refresh", sources: ["nope"] } }), "no data source named nope"],
    ["a repeat without a key", doc({ type: "repeat", items: "=[1]", template: { type: "spacer" } }), "needs key"],
    ["a newer version", { version: 2, body: { type: "spacer" } }, "newer version"],
    ["a sheet nobody can close", doc({ type: "sheet", presented: "=true", body: { type: "spacer" } }), "needs onDismiss"],
    ["an http path that isn't one", doc({ type: "button", label: "Go", action: { do: "http", path: "https://elsewhere.example.com/x" } }), "matching ^/"],
    ["an open that isn't https", doc({ type: "button", label: "Go", action: { do: "open", url: "javascript:alert(1)" } }), "isn't"],
    ["a source with neither url nor value", doc({ type: "spacer" }, { data: { x: { select: "a" } } }), "needs url or value"],
    // revision 2: timer, document, table, richtext and gradients
    ["a timer with since and until", doc({ type: "timer", since: 1, until: 2 }), "not both"],
    ["a timer with neither", doc({ type: "timer", running: true }), "needs since or until"],
    ["a timer with an unknown format", doc({ type: "timer", since: 1, format: "days" }), "isn't"],
    ["a document without a title", doc({ type: "document", src: "/a.pdf", kind: "pdf" }), "needs title"],
    ["a document of an unknown kind", doc({ type: "document", src: "/a.doc", kind: "word", title: "A" }), "must be one of"],
    ["a document from another host", doc({ type: "document", src: "https://example.com/a.pdf", kind: "pdf", title: "A" }), "matching ^/"],
    ["a table with a column id twice", doc({ type: "table", id: "t", rows: "=[]", key: "=item", columns: [{ id: "a", title: "A", value: "=1" }, { id: "a", title: "B", value: "=2" }] }), "used twice"],
    ["a table with a selection and a row tap", doc({ type: "table", id: "t", rows: "=[]", key: "=item", columns: [{ id: "a", title: "A", value: "=1" }], selection: "multi", selected: "s", onRowTap: { do: "back" } }, { state: { s: [] } }), "uses a tap to select"],
    ["a selection without selected", doc({ type: "table", id: "t", rows: "=[]", key: "=item", columns: [{ id: "a", title: "A", value: "=1" }], selection: "single" }), "needs selected"],
    ["a footer for a column that isn't there", doc({ type: "table", id: "t", rows: "=[]", key: "=item", columns: [{ id: "a", title: "A", value: "=1" }], footer: { cells: { b: "=1" } } }), "no column with the id b"],
    ["a currency column without a currency", doc({ type: "table", id: "t", rows: "=[]", key: "=item", columns: [{ id: "a", title: "A", value: "=1", format: "currency" }] }), "needs currency"],
    ["a table without columns", doc({ type: "table", id: "t", rows: "=[]", key: "=item", columns: [] }), "fewer than 1"],
    ["a gradient whose stops go backwards", doc({ type: "spacer", background: { gradient: { kind: "linear", stops: [{ color: "red", at: 0.8 }, { color: "blue", at: 0.2 }] } } }), "in order of at"],
    ["a gradient of one stop", doc({ type: "spacer", background: { gradient: { kind: "linear", stops: [{ color: "red", at: 0 }] } } }), "fewer than 2"],
    ["a gradient of nine stops", doc({ type: "spacer", background: { gradient: { kind: "linear", stops: Array.from({ length: 9 }, (_, i) => ({ color: "red", at: i / 8 })) } } }), "more than 8"],
    ["a radial gradient with an angle", doc({ type: "spacer", background: { gradient: { kind: "radial", angle: 90, stops: [{ color: "red", at: 0 }, { color: "blue", at: 1 }] } } }), "isn't a property here"],
    ["a gradient stop with a short hex colour", doc({ type: "spacer", background: { gradient: { kind: "linear", stops: [{ color: "#FFF", at: 0 }, { color: "blue", at: 1 }] } } }), "isn't"],
    ["a gradient as text colour", doc({ type: "text", text: "x", color: { gradient: { kind: "linear", stops: [{ color: "red", at: 0 }, { color: "blue", at: 1 }] } } }), "isn't"],
    ["rich text with a javascript link", doc({ type: "richtext", content: { blocks: [{ type: "paragraph", inline: [{ type: "link", href: "javascript:alert(1)", inline: ["x"] }] }] } }), "matching"],
    ["rich text with a remote image", doc({ type: "richtext", content: { blocks: [{ type: "image", src: "https://example.com/a.png", alt: "a" }] } }), "isn't"],
    ["rich text with an image without alt", doc({ type: "richtext", content: { blocks: [{ type: "image", src: "/a.png" }] } }), "needs alt"],
    ["rich text with a block nobody knows", doc({ type: "richtext", content: { blocks: [{ type: "html", html: "<b>x</b>" }] } }), "must be one of"],
    ["rich text with an expression for a colour", doc({ type: "richtext", content: { blocks: [{ type: "paragraph", inline: [{ type: "text", text: "x", color: "=state.c" }] }] } }), "isn't"],
    ["rich text nested too deep", doc({ type: "richtext", content: { blocks: [Array.from({ length: 9 }).reduce<Record<string, unknown>>((b) => ({ type: "quote", blocks: [b] }), { type: "divider" })] } }), "nested deeper than 8"],
  ];
  for (const [what, d, message] of bad) {
    it(what, () => {
      const v = validateDocument(d);
      expect(v.ok).toBe(false);
      expect(v.errors.map((e) => e.message).join("\n")).toContain(message);
    });
  }
  it("puts each error where it is", () => {
    const v = validateDocument(doc({ type: "vstack", children: [{ type: "text", text: "ok" }, { type: "text", text: "x", weight: "heavy" }] }));
    expect(v.errors[0]!.path).toBe("/body/children/1/weight");
  });
  it("refuses a document larger than 512 KiB", () => {
    expect(validateDocument(doc({ type: "text", text: "x" }, { state: { big: "y".repeat(600 * 1024) } })).errors[0]!.message).toContain("larger than");
  });
  it("refuses blocks nested deeper than 48", () => {
    let n: Record<string, unknown> = { type: "spacer" };
    for (let i = 0; i < 50; i++) n = { type: "vstack", children: [n] };
    expect(validateDocument(doc(n)).errors.map((e) => e.message)).toContain("blocks nested deeper than 48");
  });
  it("warns about names nothing declares", () => {
    const v = validateDocument(doc({ type: "text", text: "=nobody.name" }));
    expect(v.ok).toBe(true);
    expect(v.warnings[0]!.message).toContain("reads nobody");
    const w = validateDocument(doc({ type: "button", label: "Go", action: { do: "set", state: "x", value: 1 } }));
    expect(w.warnings[0]!.message).toContain("doesn't declare");
  });
  it("knows a repeat's names inside it, not outside", () => {
    const inside = doc({ type: "repeat", items: "=[1]", as: "n", key: "=n", template: { type: "text", text: "=str(n)" } });
    expect(validateDocument(inside).warnings).toEqual([]);
    const outside = doc({ type: "vstack", children: [inside.body, { type: "text", text: "=str(n)" }] });
    expect(validateDocument(outside).warnings.map((w) => w.path)).toEqual(["/body/children/1/text"]);
  });
  it("agrees with Ajv on what the schema refuses", () => {
    for (const [, d] of bad.slice(0, 7)) expect(ajvValidate(d)).toBe(false);
  });
});

describe("the planner's week view, as a renderer evaluates it", () => {
  const week = example("planner-week.json") as Record<string, any>;
  const grid = week.body.children[2].children[0].children[1];
  const events = grid.children[4];
  const drop = events.template.onDrag.end[0].body as { start: string; end: string };
  const env: Env = { locale: "en-US", timeZone: "Europe/Paris", now: "2026-03-25T09:00:00Z", firstWeekday: 1 };
  const e = { id: "e1", title: "Standup", start: "2026-03-24T08:00:00Z", end: "2026-03-24T08:30:00Z" };
  const scope = (event: Json): Record<string, Json> => ({ state: { week: "2026-03-23", scale: 0.8, gutter: 44, drag: null }, e, box: { width: 700, height: 1152 }, event });
  const run = (src: string, event: Json = null) => {
    const r = evaluate(src.slice(1), scope(event), env);
    expect(r.warnings).toEqual([]);
    return r.value;
  };

  it("places an event by its day and minutes", () => {
    const f = events.template.frame as Record<string, string>;
    expect([run(f.x!), run(f.y!), run(f.width!), run(f.height!)]).toEqual([101, 432, 98, 23]); // Tuesday, 09:00 (Paris), 30 min
  });
  it("moves it on drop: a day right and 47 points down is Wednesday 10:00", () => {
    const ev = { dx: 110, dy: 47, x: 0, y: 0 };
    expect([run(drop.start, ev), run(drop.end, ev)]).toEqual(["2026-03-25T09:00:00Z", "2026-03-25T09:30:00Z"]);
  });
  it("keeps the wall clock across the DST change: Saturday 09:00 to Sunday 09:00 Paris", () => {
    const sat = { ...e, start: "2026-03-28T08:00:00Z", end: "2026-03-28T08:30:00Z" };
    const r = evaluate(drop.start.slice(1), { ...scope({ dx: 100, dy: 0, x: 0, y: 0 }), e: sat }, env);
    expect(r.value).toBe("2026-03-29T07:00:00Z");
  });
  it("never drops before midnight or outside the week", () => {
    expect(run(drop.start, { dx: -900, dy: -2000, x: 0, y: 0 })).toBe("2026-03-22T23:00:00Z"); // Monday 00:00 Paris
  });
  it("adds where the empty time was tapped", () => {
    const tap = grid.children[0].onTap.values.draft as string;
    expect(run(tap, { x: 350, y: 600 })).toEqual({ start: "2026-03-26T12:30:00", minutes: 60 }); // Thursday 12:30
  });
});
