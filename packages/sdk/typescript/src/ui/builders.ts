// Builders for screen documents (packages/contracts/ui/README.md): one function per block and per action, typed by
// blocks.generated.ts (made from the schema's own tables), so a wrong property or value is a type error
// in your editor and `validate()` says the rest. Plain objects in, plain objects out: what they return is
// the JSON the renderers read, so nothing here is needed at run time beyond what you call.
//
//   import { screen, list, section, row, act, expr, serve } from "@ownwing/sdk/ui";
//   const doc = screen({ title: "Notes", body: list([section({ children: [row({ title: "Hello", onTap: act.back() })] })]) });
import { parse, ParseError } from "./expr.js";
import type { ActionProps, BlockProps, IconName } from "./blocks.generated.js";
import type { AccessoryDocument, LiveDocument, Action, Actions, Block, Color, Expr, Gradient, GradientStop, PatternFill, ScreenDocument } from "./types.js";
import { SCREEN_MEDIA_TYPE } from "./types.js";
import { assertValid, assertValidAccessory, formatProblems, validateLive } from "./validate.js";

export * from "./blocks.generated.js";

/** An expression: `expr("state.done and not item.hidden")` is `"=state.done and not item.hidden"`. A source that
 * doesn't parse throws at once, with where, instead of showing up as a null on someone's phone. */
export function expr(src: string): Expr {
  const body = src.startsWith("=") ? src.slice(1) : src;
  try {
    parse(body);
  } catch (e) {
    const at = e instanceof ParseError ? ` at ${e.at + 1}` : "";
    throw new Error(`the expression ${JSON.stringify(body)} doesn't parse${at}: ${(e as Error).message}`);
  }
  return `=${body}`;
}

const make =
  <K extends keyof BlockProps>(type: K) =>
  (props: BlockProps[K]): Block =>
    ({ type, ...props }) as unknown as Block;

type Rest<K extends keyof BlockProps> = Omit<BlockProps[K], "children">;
const container =
  <K extends "vstack" | "hstack" | "zstack" | "overlay" | "absolute" | "grid" | "scroll" | "list" | "settings" | "section">(type: K) =>
  (children: Block[], props: Rest<K> = {} as Rest<K>): Block =>
    ({ type, ...props, children }) as unknown as Block;

// --- primitives ---------------------------------------------------------------------------------------

/** `vstack(children, {spacing: "md", align: "stretch"})`: a column. */
export const vstack = container("vstack");
export const hstack = container("hstack");
export const zstack = container("zstack");
/** The first child sizes the block, the rest are laid over it. */
export const overlay = container("overlay");
/** Children placed by their `frame`; inside, `box.width` and `box.height` are its size. */
export const absolute = container("absolute");
export const grid = container("grid");
export const scroll = container("scroll");
export const spacer = (props: BlockProps["spacer"] = {}): Block => make("spacer")(props);
export const divider = (props: BlockProps["divider"] = {}): Block => make("divider")(props);
/** `text("Hello", {style: "title"})`; a string starting with "=" is an expression. */
export const text = (text: string, props: Omit<BlockProps["text"], "text"> = {}): Block => make("text")({ ...props, text });
export const image = make("image");
/** `icon("calendar", {color: "accent"})`; a name from packages/contracts/ui/icons.json. */
export const icon = (name: IconName | Expr, props: Omit<BlockProps["icon"], "name"> = {}): Block => make("icon")({ ...props, name });
export const shape = make("shape");
export const path = make("path");
/** One block per item of a list: `repeat({items: expr("data.links"), key: expr("item.id"), template: row({title: "=item.title"})})`. */
export const repeat = make("repeat");
/** The block `then` when `cond` is truthy, else `else`. (`if` is a keyword in JavaScript.) */
export const when = (cond: Expr, then: Block, otherwise?: Block, props: Omit<BlockProps["if"], "cond" | "then" | "else"> = {}): Block =>
  make("if")({ ...props, cond, then, ...(otherwise ? { else: otherwise } : {}) });
/** The case named by `value`'s result (a string). */
export const switchOn = (value: Expr, cases: Record<string, Block>, props: Omit<BlockProps["switch"], "value" | "cases"> = {}): Block => make("switch")({ ...props, value, cases });

// --- ready-made blocks --------------------------------------------------------------------------------

/** `list([section(...), ...])`: grouped rows (SwiftUI List, Compose lazy column). */
export const list = container("list");
export const settings = container("settings");
export const section = (children: Block[], props: Omit<BlockProps["section"], "children"> = {}): Block => make("section")({ ...props, children });
export const row = make("row");
export const detail = make("detail");
/** `form("add", [field(...)], {submit: {label: "Add", action: ...}})`: `id` is required. */
export const form = (id: string, children: Block[], props: Omit<BlockProps["form"], "id" | "children"> = {}): Block => make("form")({ ...props, id, children });
export const field = make("field");
/** `button("Delete", act.http({...}), {style: "destructive", icon: "trash"})`. */
export const button = (label: string, action: Actions, props: Omit<BlockProps["button"], "label" | "action"> = {}): Block => make("button")({ ...props, label, action });
export const menuButton = make("menuButton");
export const tabs = make("tabs");
export const segmented = make("segmented");
export const chart = make("chart");
export const map = make("map");
export const media = make("media");
export const empty = make("empty");
export const sheet = make("sheet");
export const alert = make("alert");
export const progress = (props: BlockProps["progress"] = {}): Block => make("progress")(props);

/** A live counter (README § 4.7): `timer({since: "=item.startedAt", running: "=item.running", format: "hms"})`; use `until` for a countdown. */
export const timer = make("timer");
/** An embedded document viewer (README § 4.8): `documentView({src: "/api/invoices/42/pdf", kind: "pdf", title: "Invoice 42"})`. */
export const documentView = make("document");
/** A dense table (README § 4.9): `table({rows: expr("data.entries"), key: expr("item.id"), columns: [{id: "amount", title: "Amount", value: "=item.amount", format: "currency", currency: "EUR"}]})`. */
export const table = make("table");
/** A rich text preview (README § 4.10): `richtext({content: htmlToRichText(html)})`, or an expression giving a document. */
export const richtext = make("richtext");

/** A live barcode scanner (README § 4.13, revision 5): the camera, drawn in the screen, reading `formats` (default the product codes).
 * `scanner({bind: "code", onScan: act.http({path: "=\"/api/products/\" + event.code", method: "GET"}), fallback: field({kind: "text", label: "Barcode", bind: "code"})})`:
 * give it a `fallback` for older apps and devices without a camera. */
export const scanner = (props: BlockProps["scanner"] = {}): Block => make("scanner")(props);

// --- fills ---------------------------------------------------------------------------------------------

/** A colour at a position: `stop("accent", 0)`. */
export const stop = (color: Color, at: number): GradientStop => ({ color, at });
/** A linear gradient fill (README § 3, Fills); `angle` is degrees clockwise from "toward the top" (180: top to bottom, 90: toward the end). */
export const linearGradient = (angle: number, stops: GradientStop[]): Gradient => ({ gradient: { kind: "linear", angle, stops } });
/** A radial gradient fill: from `center` (fractions of the box, default the middle) out to `radius` times the box's longer side (default 0.5). */
export const radialGradient = (stops: GradientStop[], opts: { center?: { x?: number; y?: number }; radius?: number } = {}): Gradient => ({ gradient: { kind: "radial", ...opts, stops } });

/** A pattern fill (README § 3, Pattern fills; revision 3): `patternFill("stripes", "accent", {angle: 45, gap: 6})`. */
export const patternFill = (kind: PatternFill["pattern"]["kind"], color: Color, opts: Omit<PatternFill["pattern"], "kind" | "color"> = {}): PatternFill => ({ pattern: { kind, color, ...opts } });

// --- actions --------------------------------------------------------------------------------------------

const a =
  <K extends keyof ActionProps>(kind: K) =>
  (props: ActionProps[K]): Action =>
    ({ do: kind, ...props }) as unknown as Action;

/** Actions: the only side effects of a screen (README § 4.5). `act.http({method: "POST", path: "/api/x", refresh: true})`. */
export const act = {
  /** Calls the extension. */
  http: a("http"),
  /** `act.navigate("/api/ui/links/new", "sheet")`. */
  navigate: (to: string, present?: ActionProps["navigate"]["present"], props: Omit<ActionProps["navigate"], "to" | "present"> = {}): Action =>
    ({ do: "navigate", to, ...(present ? { present } : {}), ...props }) as Action,
  back: (props: ActionProps["back"] = {}): Action => ({ do: "back", ...props }),
  /** `act.set("query", "")` or `act.set({ a: 1, b: 2 })`. */
  set: (stateOrValues: string | Record<string, import("./expr.js").Json>, value?: import("./expr.js").Json, props: Omit<ActionProps["set"], "state" | "value" | "values"> = {}): Action =>
    (typeof stateOrValues === "string" ? { do: "set", state: stateOrValues, value: value ?? null, ...props } : { do: "set", values: stateOrValues, ...props }) as Action,
  refresh: (sources?: string[], props: Omit<ActionProps["refresh"], "sources"> = {}): Action => ({ do: "refresh", ...(sources ? { sources } : {}), ...props }),
  more: (source: string, props: Omit<ActionProps["more"], "source"> = {}): Action => ({ do: "more", source, ...props }),
  /** An https:// address in the browser. */
  open: (url: string, props: Omit<ActionProps["open"], "url"> = {}): Action => ({ do: "open", url, ...props }),
  share: a("share"),
  copy: (text: string, toast?: string): Action => ({ do: "copy", text, ...(toast ? { toast } : {}) }),
  haptic: (style?: ActionProps["haptic"]["style"]): Action => ({ do: "haptic", ...(style ? { style } : {}) }),
  /** Asks first; `then` runs on confirm. */
  confirm: a("confirm"),
  /** `act.toast("Deleted", "info", { action: { label: "Undo", action: act.http({...}) } })` (revision 3: `action`, `duration`). */
  toast: (message: string, style?: ActionProps["toast"]["style"], props: Omit<ActionProps["toast"], "message" | "style"> = {}): Action => ({ do: "toast", message, ...(style ? { style } : {}), ...props }),
  /** Fetches a file and hands it to the person (revision 3, README § 4.5): `act.download({path: "/api/export", mode: "save", stepUp: true})`. */
  download: a("download"),
  /** Opens a `photo` field's camera or scanner at once (revision 3): `act.capture("receipt.photo")`. */
  capture: (field: string, props: Omit<ActionProps["capture"], "field"> = {}): Action => ({ do: "capture", field, ...props }),
  scroll: a("scroll"),
  /** Asks for permission to show notifications (revision 4, README § 4.5): run it from a button, never `onAppear`. `act.allowNotifications({then: act.toast("Alerts on")})`. */
  allowNotifications: (props: ActionProps["allowNotifications"] = {}): Action => ({ do: "allowNotifications", ...props }) as Action,
};

// --- documents ------------------------------------------------------------------------------------------

export type ScreenProps = Omit<ScreenDocument, "version">;

/** A screen document: `screen({ title, body, data, state, toolbar, ... })`. */
export function screen(props: ScreenProps): ScreenDocument {
  return { version: 1, ...props };
}

/** The accessory document (revision 3, README § 2.1): `accessory({ data, body })`; no title, toolbar, search, persist, shortcuts or accent. */
export function accessory(props: Omit<AccessoryDocument, "version">): AccessoryDocument {
  return { version: 1, ...props };
}

/** A screen as a `Response`: the media type renderers expect, the document checked first
 * (`assertValid`: an invalid one is a bug of yours, and throws with every problem listed). */
export function serve(doc: ScreenDocument | AccessoryDocument, init: { status?: number; headers?: Record<string, string>; accessory?: boolean } = {}): Response {
  if (init.accessory) assertValidAccessory(doc);
  else assertValid(doc);
  return new Response(JSON.stringify(doc), { status: init.status ?? 200, headers: { "Content-Type": SCREEN_MEDIA_TYPE, "Cache-Control": "no-store", ...init.headers } });
}

/** The live document (revision 4, README § 2.2): `live({ activity: {...}, alerts: [...], refreshAt })`. */
export function live(props: Omit<LiveDocument, "version">): LiveDocument {
  return { version: 1, ...props };
}

/** A live document as a `Response` (media type `application/json`). An invalid one is a bug of yours: it is logged with
 * every problem and answered as a 500, so the platforms keep what they show (a failed fetch changes nothing). */
export function serveLive(doc: LiveDocument, init: { status?: number; headers?: Record<string, string> } = {}): Response {
  const v = validateLive(doc);
  if (!v.ok) {
    console.error(`the live document is invalid:\n${formatProblems(v)}`);
    return new Response(JSON.stringify({ error: "invalid live document" }), { status: 500, headers: { "Content-Type": "application/json", "Cache-Control": "no-store" } });
  }
  return new Response(JSON.stringify(doc), { status: init.status ?? 200, headers: { "Content-Type": "application/json", "Cache-Control": "no-store", ...init.headers } });
}
