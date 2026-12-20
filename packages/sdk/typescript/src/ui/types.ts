// Types for adaptive screen documents (packages/contracts/ui/README.md, packages/contracts/ui/schema.json). Loose
// on purpose where the schema is exact: build documents with these, check them with validateDocument.
import type { Json } from "./expr.js";

/** An expression: a string starting with "=" (README § Expressions). */
export type Expr = `=${string}`;
export type Text = string;
export type Num = number | Expr;
export type Bool = boolean | Expr;
export type ColorToken =
  | "accent" | "accentSoft" | "ink" | "ink2" | "ink3" | "canvas" | "surface" | "surface2" | "surface3" | "line" | "lineStrong"
  | "primary" | "primaryInk" | "danger" | "success" | "warning" | "clear"
  | "red" | "orange" | "yellow" | "green" | "mint" | "teal" | "cyan" | "blue" | "indigo" | "purple" | "pink" | "brown" | "gray";
export type Color = ColorToken | `#${string}` | Expr;
/** One colour of a gradient at a position from 0 to 1 (README § 3, Fills). */
export interface GradientStop {
  color: Color;
  at: number;
}
/** A gradient fill (README § 3, Fills): `{ gradient: { kind: "linear", angle: 90, stops: [...] } }`. */
export interface Gradient {
  gradient: {
    kind: "linear" | "radial";
    angle?: number;
    center?: { x?: number; y?: number };
    radius?: number;
    stops: GradientStop[];
  };
}
/** A pattern fill (README § 3, Pattern fills; revision 3): lines, dots or a grid, anchored to the region's top-start corner. */
export interface PatternFill {
  pattern: {
    kind: "stripes" | "dots" | "grid";
    color: Color;
    background?: Color;
    angle?: number;
    gap?: number;
    width?: number;
  };
}
/** What a fill takes: a colour, a gradient (revision 2) or a pattern (revision 3). */
export type Fill = Color | Gradient | PatternFill;

/** The rich text format of the `richtext` block (README § 4.10): literal data, never HTML. */
export type RichAlign = "start" | "center" | "end" | "justify";
export interface RichTextRun {
  type: "text";
  text: string;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  strike?: boolean;
  code?: boolean;
  color?: ColorToken | `#${string}`;
}
export type RichInline = string | RichTextRun | { type: "link"; href: string; inline?: RichInline[] } | { type: "br" };
export interface RichCell {
  inline?: RichInline[];
  align?: RichAlign;
}
export type RichBlock =
  | { type: "paragraph"; inline?: RichInline[]; align?: RichAlign }
  | { type: "heading"; level: 1 | 2 | 3; inline?: RichInline[]; align?: RichAlign }
  | { type: "bulletList"; items: { blocks: RichBlock[] }[] }
  | { type: "numberedList"; items: { blocks: RichBlock[] }[]; start?: number }
  | { type: "quote"; blocks: RichBlock[] }
  | { type: "divider" }
  | { type: "image"; src: string; alt?: string; decorative?: boolean; width?: number; align?: "start" | "center" | "end" }
  | { type: "table"; header?: RichCell[]; rows: RichCell[][] }
  | { type: "spacer"; size: number };
export interface RichText {
  blocks: RichBlock[];
}

/** The revision of version 1 of the specification this SDK implements (README § 17). */
export const SPEC_REVISION = 5;
export type Space = "none" | "xxs" | "xs" | "sm" | "md" | "lg" | "xl" | "xxl" | number | Expr;
export type Radius = "none" | "small" | "control" | "card" | "sheet" | "pill" | number | Expr;
export type Size = "fill" | number | Expr;
export type TextStyle = "largeTitle" | "title" | "title2" | "title3" | "headline" | "body" | "callout" | "subheadline" | "footnote" | "caption" | "caption2";
export type Align9 = "topStart" | "top" | "topEnd" | "start" | "center" | "end" | "bottomStart" | "bottom" | "bottomEnd";

export interface Animation {
  type?: "spring" | "ease" | "linear" | "none";
  duration?: number;
  bounce?: number;
}

export type Action =
  | { do: "http"; if?: Expr; method?: "GET" | "POST" | "PUT" | "PATCH" | "DELETE"; path: Text; body?: Json; encoding?: "json" | "multipart"; stepUp?: Bool; reason?: Text; then?: Actions; catch?: Actions; refresh?: boolean | string[]; busy?: string; replace?: boolean; progress?: string }
  | { do: "navigate"; if?: Expr; to: Text; present?: "push" | "sheet" | "fullScreen" | "replace" }
  | { do: "back"; if?: Expr }
  | { do: "set"; if?: Expr; state?: string; value?: Json; values?: Record<string, Json>; animate?: Animation }
  | { do: "refresh"; if?: Expr; sources?: string[] }
  | { do: "more"; if?: Expr; source: string }
  | { do: "open"; if?: Expr; url: Text }
  | { do: "share"; if?: Expr; text?: Text; url?: Text; title?: Text }
  | { do: "copy"; if?: Expr; text: Text; toast?: Text }
  | { do: "haptic"; if?: Expr; style?: "success" | "warning" | "error" | "selection" | "light" | "medium" | "heavy" }
  | { do: "confirm"; if?: Expr; title: Text; message?: Text; confirm?: Text; cancel?: Text; role?: "default" | "destructive"; stepUp?: Bool; reason?: Text; then: Actions }
  | { do: "toast"; if?: Expr; message: Text; style?: "info" | "success" | "error"; action?: { label: Text; action: Actions }; duration?: Num }
  | { do: "download"; if?: Expr; method?: "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | Expr; path: Text; body?: Json; stepUp?: Bool; reason?: Text; filename?: Text; mode?: "save" | "share"; progress?: string; then?: Actions; catch?: Actions }
  | { do: "capture"; if?: Expr; field: Text }
  | { do: "scroll"; if?: Expr; to: Text; anchor?: "start" | "center" | "end"; animate?: Bool }
  | { do: "allowNotifications"; if?: Expr; then?: Actions; catch?: Actions };
export type Actions = Action | Action[];

export interface MenuItem {
  label?: Text;
  icon?: string;
  role?: "default" | "destructive";
  action?: Actions;
  if?: Expr;
  disabled?: Bool;
  divider?: true;
  items?: MenuItem[];
  shortcut?: string;
}

/** What every block takes (README § Every block). */
export interface Common {
  id?: string;
  if?: Expr;
  key?: Json;
  a11y?: { label?: Text; hint?: Text; value?: Text; hidden?: Bool; role?: "button" | "header" | "link" | "image" | "toggle" | "adjustable" | "none" };
  padding?: Space | { all?: Space; horizontal?: Space; vertical?: Space; top?: Space; bottom?: Space; start?: Space; end?: Space };
  width?: Size;
  height?: Size;
  minWidth?: Num;
  maxWidth?: Size | "readable";
  minHeight?: Num;
  maxHeight?: Size;
  aspectRatio?: Num;
  grow?: Num;
  alignSelf?: "start" | "center" | "end" | "stretch";
  background?: Fill;
  cornerRadius?: Radius;
  border?: { color?: Color; width?: Num };
  opacity?: Num;
  offset?: { x?: Num; y?: Num };
  rotation?: Num;
  scale?: Num;
  clip?: Bool;
  shadow?: "none" | "sm" | "md" | "lg" | Expr;
  zIndex?: Num;
  frame?: { x?: Num; y?: Num; width?: Num; height?: Num };
  span?: number | Expr;
  onTap?: Actions;
  onLongPress?: Actions;
  onDrag?: { start?: Actions; change?: Actions; end?: Actions; cancel?: Actions; axis?: "x" | "y" | "both"; minDistance?: number; activation?: "immediate" | "longPress" };
  onPinch?: { change?: Actions; end?: Actions };
  menu?: MenuItem[];
  animate?: Animation;
  transition?: "opacity" | "scale" | "slide" | "none";
  fallback?: Block;
  disabled?: Bool;
}

/** One block; `type` names it and the rest are its properties (README § Blocks). */
export type Block = Common & { type: BlockType; [prop: string]: unknown };

export type BlockType =
  | "vstack" | "hstack" | "zstack" | "overlay" | "absolute" | "grid" | "scroll" | "spacer" | "divider" | "text" | "image" | "icon" | "shape" | "path"
  | "repeat" | "if" | "switch"
  | "list" | "settings" | "section" | "row" | "detail" | "form" | "field" | "button" | "tabs" | "segmented" | "chart" | "map" | "media" | "empty"
  | "sheet" | "alert" | "menuButton" | "progress"
  | "timer" | "document" | "table" | "richtext"
  | "scanner";

export interface Source {
  url?: Text;
  value?: Json;
  select?: string;
  page?: { items: string; next: string; param: string };
  interval?: number;
  on?: string[];
  cache?: boolean;
}

export interface ToolbarItem {
  id?: string;
  label: Text;
  icon?: string;
  placement?: "primary" | "secondary";
  role?: "default" | "destructive";
  action?: Actions;
  menu?: MenuItem[];
  if?: Expr;
  disabled?: Bool;
  /** a number (a dot above 0), true (a dot), or text of at most 3 characters; null or false: none (revision 3) */
  badge?: number | boolean | string | null | Expr;
  /** a keyboard shortcut, `"mod+k"` (revision 3, README § 4.4) */
  shortcut?: string;
}

/** A screen document: what GET <screen path> answers (README § The screen document). */
export interface ScreenDocument {
  $schema?: string;
  version: 1;
  title?: Text;
  subtitle?: Text;
  largeTitle?: boolean;
  toolbar?: ToolbarItem[];
  state?: Record<string, Json>;
  data?: Record<string, Source>;
  events?: { url: Text };
  search?: { bind: string; placeholder?: Text; onSubmit?: Actions };
  onAppear?: Actions;
  cache?: boolean;
  /** replaces the accent token on this screen (revision 3) */
  accent?: Color;
  /** state kept on this device between visits (revision 3, README § 7) */
  persist?: Record<string, "screen" | "app">;
  /** keyboard shortcuts with no control of their own (revision 3, README § 4.4) */
  shortcuts?: { keys: string; action: Actions; label: Text; if?: Expr }[];
  /** an ambient screen (revision 4, README § 2.3): full screen, no chrome, kept awake */
  ambient?: Ambient;
  body: Block;
}

/** `ambient` (revision 4, README § 2.3): `keepAwake` (default true), `dim` (seconds, 0 or 10 to 3600), `shift` (default true). */
export interface Ambient {
  keepAwake?: Bool;
  dim?: Num;
  shift?: Bool;
}

/** The accessory document (revision 3, README § 2.1): a screen document without title, toolbar, search, persist, shortcuts or accent. */
export type AccessoryDocument = Pick<ScreenDocument, "$schema" | "version" | "state" | "data" | "events" | "onAppear" | "cache" | "body">;

/** The live document (revision 4, README § 2.2): plain data, never expressions. Epoch milliseconds throughout. */
export interface LiveTimer {
  /** count up from this instant */
  since?: number;
  /** count down to this instant */
  until?: number;
  running?: boolean;
  base?: number;
  /** what a full round is, in ms: the platform draws how far along it is */
  total?: number;
}
export interface LiveAction {
  id: string;
  label: string;
  icon?: string;
  /** the path on the extension the platform calls, starting with "/" */
  path: string;
  method?: "POST" | "PUT" | "PATCH" | "DELETE";
  body?: Json;
}
export interface LiveActivity {
  id: string;
  title: string;
  subtitle?: string;
  icon?: string;
  color?: string;
  timer?: LiveTimer;
  actions?: LiveAction[];
  open?: string;
  sound?: "white" | "pink" | "brown" | "tick" | null;
  volume?: number;
}
export interface LiveAlert {
  id: string;
  at: number;
  title: string;
  body?: string;
  sound?: boolean;
  actions?: boolean;
}
export interface LiveDocument {
  $schema?: string;
  version: 1;
  /** what runs now; null: nothing */
  activity?: LiveActivity | null;
  alerts?: LiveAlert[];
  refreshAt?: number;
}

/** The media type a screen document is served with. */
export const SCREEN_MEDIA_TYPE = "application/vnd.ownwing.ui+json";
