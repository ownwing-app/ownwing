//! Builders for blocks, primitives, actions and the small objects around them (README § 4): code
//! that reads like the screen. Everything ends as JSON (`serde_json::Value`); the validator checks
//! the result, so a property a block doesn't have is caught there, not hidden by the types.
//!
//! ```
//! use ownwing::ui::*;
//! let screen = ScreenDocument::new(
//!     vstack([text("Hello").style("title"), button("Go", navigate("/api/ui/next"))]).padding("lg"),
//! )
//! .title("Home");
//! assert!(screen.validate().ok);
//! ```
use serde::Serialize;
use serde_json::{Map, Value};

/// An expression: a string starting with `=` (README § 8). Writes the `=` for you.
pub fn expr(src: &str) -> String {
    if src.starts_with('=') { src.to_string() } else { format!("={src}") }
}

macro_rules! object {
    ($(#[$m:meta])* $name:ident, $kind_key:literal) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Serialize)]
        #[serde(transparent)]
        pub struct $name(pub Map<String, Value>);

        impl $name {
            fn kind(kind: &str) -> Self {
                let mut m = Map::new();
                m.insert($kind_key.into(), kind.into());
                Self(m)
            }
            /// Sets any property by name (the schema's name, e.g. `"cornerRadius"`).
            #[must_use]
            pub fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
                self.0.insert(key.into(), value.into());
                self
            }
            /// Only when `if` (an expression) is true.
            #[must_use]
            pub fn when(self, cond: &str) -> Self {
                self.with("if", expr(cond))
            }
            pub fn to_value(&self) -> Value {
                Value::Object(self.0.clone())
            }
        }
        impl From<$name> for Value {
            fn from(b: $name) -> Value {
                Value::Object(b.0)
            }
        }
    };
}

object!(
    /// One block: `{ "type": …, … }` (README § 4).
    Block, "type"
);
object!(
    /// One action: `{ "do": …, … }` (README § 4.5).
    Action, "do"
);

macro_rules! setters {
    ($($fn:ident => $key:literal),* $(,)?) => {
        impl Block {
            $(
                #[doc = concat!("Sets `", $key, "`.")]
                #[must_use]
                pub fn $fn(self, value: impl Into<Value>) -> Self {
                    self.with($key, value)
                }
            )*
        }
    };
}

// the common properties (README § 4.1) and each block's own, under their schema names
setters! {
    id => "id", key => "key", padding => "padding", width => "width", height => "height",
    min_width => "minWidth", max_width => "maxWidth", min_height => "minHeight", max_height => "maxHeight",
    aspect_ratio => "aspectRatio", grow => "grow", align_self => "alignSelf", background => "background",
    corner_radius => "cornerRadius", border => "border", opacity => "opacity", offset => "offset",
    rotation => "rotation", scale => "scale", clip => "clip", shadow => "shadow", z_index => "zIndex",
    frame => "frame", span => "span", on_tap => "onTap", on_long_press => "onLongPress", on_drag => "onDrag",
    on_pinch => "onPinch", menu => "menu", animate => "animate", transition => "transition",
    fallback => "fallback", disabled => "disabled", a11y => "a11y",
    spacing => "spacing", align => "align", lazy => "lazy", style => "style", weight => "weight",
    color => "color", lines => "lines", truncate => "truncate", italic => "italic", strike => "strike",
    monospaced_digits => "monospacedDigits", selectable => "selectable", icon_color => "iconColor",
    subtitle => "subtitle", value => "value", icon => "icon", image => "image", badge => "badge",
    accessory => "accessory", role => "role", content => "content", trailing => "trailing",
    swipe => "swipe", leading_swipe => "leadingSwipe", on_refresh => "onRefresh", on_end => "onEnd",
    header => "header", footer => "footer", submit => "submit", name => "name", bind => "bind",
    placeholder => "placeholder", help => "help", options => "options", picker_style => "pickerStyle",
    required => "required", min => "min", max => "max", step => "step", validate => "validate",
    on_change => "onChange", icon_only => "iconOnly", size => "size", series => "series", x => "x",
    x_type => "xType", y_format => "yFormat", stacked => "stacked", colors => "colors", legend => "legend",
    y_min => "yMin", y_max => "yMax", message => "message", button => "button", detents => "detents",
    toolbar => "toolbar", buttons => "buttons", label => "label", fields => "fields", children => "children",
    columns => "columns", min_column_width => "minColumnWidth", row_spacing => "rowSpacing", axis => "axis",
    paged => "paged", indicators => "indicators", start => "start", decorative => "decorative", fit => "fit",
    alt => "alt", poster => "poster", autoplay => "autoplay", loop_ => "loop", controls => "controls",
    pins => "pins", lat => "lat", lon => "lon", center => "center", zoom => "zoom", on_pin => "onPin",
    else_ => "else", default => "default", as_ => "as", index_as => "indexAs", stroke => "stroke",
    stroke_width => "strokeWidth", fill => "fill", radius => "radius", dash => "dash", inset => "inset",
    detail_title => "title",
    since => "since", until => "until", running => "running", base => "base", format => "format", page => "page",
    rows => "rows", sort => "sort", sticky_header => "stickyHeader", resizable => "resizable", density => "density",
    on_row_tap => "onRowTap", selection => "selection", selected => "selected", row_actions => "rowActions",
    empty_state => "empty", compact => "compact", content_of => "content", selectable_text => "selectable",
    // revision 3
    leading => "leading", shortcut => "shortcut", count => "count", autocomplete => "autocomplete", token_kind => "tokenKind",
    suggestions => "suggestions", max_items => "maxItems", searchable => "searchable", options_from => "optionsFrom",
    search => "search", source_of => "source", scan => "scan", scan_format => "scanFormat", inner_radius => "innerRadius",
    center_text => "centerText", arc => "arc", line_width => "lineWidth", step_up => "stepUp", reason => "reason",
    // revision 4: a timer's `size` is `size` above; its ring is `ring` (see [`timer_ring`])
    ring => "ring",
    // revision 5: a scanner's `bind` is `bind` above
    formats => "formats", on_scan => "onScan", paused => "paused", torch => "torch", hint => "hint",
}

impl Block {
    /// `a11y: { label }`: what a screen reader says (README § 9).
    #[must_use]
    pub fn a11y_label(self, label: &str) -> Self {
        let mut a = match self.0.get("a11y") {
            Some(Value::Object(m)) => m.clone(),
            _ => Map::new(),
        };
        a.insert("label".into(), label.into());
        self.with("a11y", Value::Object(a))
    }
}

impl Action {
    /// Skipped when `cond` (an expression) is false.
    #[must_use]
    pub fn only_if(self, cond: &str) -> Self {
        self.with("if", expr(cond))
    }
}

fn kids(children: impl IntoIterator<Item = Block>) -> Value {
    Value::Array(children.into_iter().map(Value::from).collect())
}

// --- primitives (README § 4.2) ------------------------------------------------------------------------

macro_rules! containers {
    ($($(#[$m:meta])* $fn:ident => $ty:literal),* $(,)?) => {
        $(
            $(#[$m])*
            pub fn $fn(children: impl IntoIterator<Item = Block>) -> Block {
                Block::kind($ty).with("children", kids(children))
            }
        )*
    };
}

containers! {
    /// Children top to bottom.
    vstack => "vstack",
    /// Children side by side.
    hstack => "hstack",
    /// Children on top of each other.
    zstack => "zstack",
    /// The first child sizes it; the rest are laid over it.
    overlay => "overlay",
    /// Children placed by `frame` (README § 5.3).
    absolute => "absolute",
    /// A grid (`columns`, `span`).
    grid => "grid",
    /// A scrolling stack (`axis`).
    scroll => "scroll",
    /// A `list` of `section`s and `row`s.
    list => "list",
    /// A list in Apple Settings' structure.
    settings => "settings",
    /// A titled group of rows.
    section => "section",
}

/// Flexible space.
pub fn spacer() -> Block {
    Block::kind("spacer")
}
/// A hairline.
pub fn divider() -> Block {
    Block::kind("divider")
}
/// Text; a string starting with `=` is an expression.
pub fn text(text: &str) -> Block {
    Block::kind("text").with("text", text)
}
/// An image; `alt` is what a screen reader says (use `.decorative(true)` and `""` for none).
pub fn image(src: &str, alt: &str) -> Block {
    let b = Block::kind("image").with("src", src);
    if alt.is_empty() { b.with("decorative", true) } else { b.with("alt", alt) }
}
/// A glyph from `packages/contracts/ui/icons.json`.
pub fn icon(name: &str) -> Block {
    Block::kind("icon").with("name", name)
}
/// `rect`, `rounded`, `circle` or `capsule`.
pub fn shape(shape: &str) -> Block {
    Block::kind("shape").with("shape", shape)
}
/// An SVG path (`M L H V C Q Z`) in a `viewBox` of `width × height`.
pub fn path(d: &str, view_width: f64, view_height: f64) -> Block {
    Block::kind("path").with("d", d).with("viewBox", Value::from(vec![view_width, view_height]))
}
/// One `template` per item of `items` (an expression giving a list); `key` an expression unique per item.
pub fn repeat(items: &str, key: &str, template: Block) -> Block {
    Block::kind("repeat").with("items", expr(items)).with("key", expr(key)).with("template", template)
}
/// `then` when `cond` is truthy, else the optional `.else_(…)`.
pub fn if_then(cond: &str, then: Block) -> Block {
    Block::kind("if").with("cond", expr(cond)).with("then", then)
}
/// The case named by `value`'s result, else the optional `.default(…)`.
pub fn switch(value: &str, cases: impl IntoIterator<Item = (&'static str, Block)>) -> Block {
    let m: Map<String, Value> = cases.into_iter().map(|(k, b)| (k.to_string(), b.into())).collect();
    Block::kind("switch").with("value", expr(value)).with("cases", Value::Object(m))
}

// --- ready-made blocks (README § 4.3) -----------------------------------------------------------------

/// A row: a title, with `.subtitle`, `.value`, `.icon`, `.swipe`, `.on_tap` …
pub fn row(title: &str) -> Block {
    Block::kind("row").with("title", title)
}
/// A header with label and value rows (`.fields([...])`, see [`field_row`]).
pub fn detail() -> Block {
    Block::kind("detail")
}
/// One entry of a `detail`'s `fields`.
pub fn field_row(label: &str, value: &str) -> Value {
    serde_json::json!({ "label": label, "value": value })
}
/// A form named `id`; its fields write `form.<name>`; `.submit(submit(…))`.
pub fn form(id: &str, children: impl IntoIterator<Item = Block>) -> Block {
    Block::kind("form").with("id", id).with("children", kids(children))
}
/// `{ label, action }` for a form's submit button.
pub fn submit(label: &str, action: impl Into<Value>) -> Value {
    serde_json::json!({ "label": label, "action": action.into() })
}
/// A form field: `kind` is `text`, `multiline`, `number`, `email`, `url`, `phone`, `toggle`, `picker`,
/// `date`, `time`, `datetime`, `color`, `file`, `photo`, `stepper` or `slider`.
pub fn field(kind: &str, label: &str) -> Block {
    Block::kind("field").with("kind", kind).with("label", label)
}
/// A button; `.style("primary" | "secondary" | "plain" | "destructive" | "link")`.
pub fn button(label: &str, action: impl Into<Value>) -> Block {
    Block::kind("button").with("label", label).with("action", action)
}
/// A tab bar of [`tab`]s.
pub fn tabs(tabs: impl IntoIterator<Item = Value>) -> Block {
    Block::kind("tabs").with("tabs", Value::Array(tabs.into_iter().collect()))
}
/// One tab: `id`, `label`, `icon`, `body`.
pub fn tab(id: &str, label: &str, icon: &str, body: Block) -> Value {
    serde_json::json!({ "id": id, "label": label, "icon": icon, "body": Value::from(body) })
}
/// A segmented picker bound to a state path.
pub fn segmented(bind: &str, options: impl IntoIterator<Item = Value>) -> Block {
    Block::kind("segmented").with("bind", bind).with("options", Value::Array(options.into_iter().collect()))
}
/// One option of a picker or segmented control.
pub fn option(value: impl Into<Value>, label: &str) -> Value {
    serde_json::json!({ "value": value.into(), "label": label })
}
/// `line`, `bar`, `area` or `pie` over `data` (an expression), `y` (an expression on `item`).
pub fn chart(kind: &str, data: &str, y: &str) -> Block {
    Block::kind("chart").with("kind", kind).with("data", expr(data)).with("y", expr(y))
}
/// A map; `.pins("=data.places")`, `.lat`, `.lon`.
pub fn map() -> Block {
    Block::kind("map")
}
/// `image`, `video`, `audio` or `file`.
pub fn media(kind: &str, src: &str) -> Block {
    Block::kind("media").with("kind", kind).with("src", src)
}
/// An empty state.
pub fn empty(title: &str) -> Block {
    Block::kind("empty").with("title", title)
}
/// A sheet shown while `presented` (an expression) is true; `on_dismiss` must make it false.
pub fn sheet(presented: &str, body: Block, on_dismiss: impl Into<Value>) -> Block {
    Block::kind("sheet").with("presented", expr(presented)).with("body", body).with("onDismiss", on_dismiss)
}
/// A dialog shown while `presented` is true.
pub fn alert(presented: &str, title: &str, on_dismiss: impl Into<Value>) -> Block {
    Block::kind("alert").with("presented", expr(presented)).with("title", title).with("onDismiss", on_dismiss)
}
/// A button that opens a menu of [`menu_item`]s.
pub fn menu_button(label: &str, items: impl IntoIterator<Item = Value>) -> Block {
    Block::kind("menuButton").with("label", label).with("items", Value::Array(items.into_iter().collect()))
}
/// One value on an arc (README § 4.12.4, revision 3): `.min(…)`, `.max(…)`, `.arc(180 | 270 | 360)`, `.color(…)`,
/// `.label(…)`, `.center_text(…)`, `.line_width(…)`, `.height(…)`; give it `.a11y_label(…)`.
pub fn gauge(value: &str) -> Block {
    Block::kind("chart").with("kind", "gauge").with("value", expr(value))
}
/// A progress spinner, or a bar with `.value(0.4).style("bar")`.
pub fn progress() -> Block {
    Block::kind("progress")
}

// --- revision 2 blocks (README § 4.7–4.10) -------------------------------------------------------------

/// A live counter counting up from `since` (epoch milliseconds, an ISO instant or an expression):
/// `.running("=item.running")`, `.base(…)`, `.format("hms")`, `.style("title")`; README § 4.7.
pub fn timer_since(since: impl Into<Value>) -> Block {
    Block::kind("timer").with("since", since)
}
/// A countdown to `until`; while not running it shows `.base(ms left)`.
pub fn timer_until(until: impl Into<Value>) -> Block {
    Block::kind("timer").with("until", until)
}
/// A timer's ring (README § 4.7, revision 4), for `.ring(…)`: `total` is a full round in ms (a number or an expression);
/// add `width` (1 to 40), `color`, `track` and `show` (`"remaining"` or `"elapsed"`) with [`with_key`].
pub fn timer_ring(total: impl Into<Value>) -> Value {
    serde_json::json!({ "total": total.into() })
}
/// An embedded document viewer (README § 4.8): `src` a path on the extension, `kind` `pdf` or `image`;
/// `.height("fit")`, `.page("page")`, `.with("toolbar", …)`.
pub fn document(src: &str, kind: &str, title: &str) -> Block {
    Block::kind("document").with("src", src).with("kind", kind).with("title", title)
}
/// A dense table (README § 4.9): `rows` and `key` are expressions (`key` reads `item`), `columns` are [`column`]s.
pub fn table(rows: &str, key: &str, columns: impl IntoIterator<Item = Value>) -> Block {
    Block::kind("table").with("rows", expr(rows)).with("key", expr(key)).with("columns", Value::Array(columns.into_iter().collect()))
}
/// One column of a [`table`]: `value` is an expression on `item`; add `format`, `width`, `sortable`, … with [`with_key`].
pub fn column(id: &str, title: &str, value: &str) -> Value {
    serde_json::json!({ "id": id, "title": title, "value": expr(value) })
}
/// A rich text preview (README § 4.10): `content` is a document built by [`html_to_richtext`] or
/// [`markdown_to_richtext`], or an expression (a string starting with `=`) giving one.
pub fn richtext(content: impl Into<Value>) -> Block {
    Block::kind("richtext").with("content", content)
}

// --- revision 5 blocks (README § 4.13) -------------------------------------------------------------------

/// A live barcode scanner: the camera drawn in the screen, reading the retail product codes unless
/// `.with("formats", json!(["ean13", "qr"]))` says others. `.bind("code")` puts the code read in state, `.with("onScan", …)`
/// runs actions with `event.code` and `event.format`, `.with("paused", "=…")`, `.with("hint", …)`, `.with("torch", false)`.
/// Give it `.fallback(…)` (a text field for the code): an app before revision 5, or a device without a camera, draws it.
pub fn scanner() -> Block {
    Block::kind("scanner")
}

// --- fills (README § 3) -------------------------------------------------------------------------------

/// A colour at a position from 0 to 1, for a gradient's stops.
pub fn gradient_stop(color: &str, at: f64) -> Value {
    serde_json::json!({ "color": color, "at": at })
}
/// A linear gradient fill: `angle` in degrees clockwise from "toward the top" (180: top to bottom, 90: toward the end).
pub fn linear_gradient(angle: f64, stops: impl IntoIterator<Item = Value>) -> Value {
    serde_json::json!({ "gradient": { "kind": "linear", "angle": angle, "stops": stops.into_iter().collect::<Vec<_>>() } })
}
/// A radial gradient fill from the middle (set `center` and `radius` with [`with_gradient`]).
pub fn radial_gradient(stops: impl IntoIterator<Item = Value>) -> Value {
    serde_json::json!({ "gradient": { "kind": "radial", "stops": stops.into_iter().collect::<Vec<_>>() } })
}
/// Sets a key of a gradient built above (`center`, `radius`).
pub fn with_gradient(mut fill: Value, key: &str, value: impl Into<Value>) -> Value {
    if let Some(Value::Object(g)) = fill.get_mut("gradient") {
        g.insert(key.into(), value.into());
    }
    fill
}

/// A pattern fill (README § 3, revision 3): `kind` is `stripes`, `dots` or `grid`; add `angle`, `gap`, `width`,
/// `background` with [`with_pattern`].
pub fn pattern_fill(kind: &str, color: &str) -> Value {
    serde_json::json!({ "pattern": { "kind": kind, "color": color } })
}
/// Sets a key of a pattern built above (`background`, `angle`, `gap`, `width`).
pub fn with_pattern(mut fill: Value, key: &str, value: impl Into<Value>) -> Value {
    if let Some(Value::Object(p)) = fill.get_mut("pattern") {
        p.insert(key.into(), value.into());
    }
    fill
}

// --- small objects ------------------------------------------------------------------------------------

/// A menu item (also a toolbar menu's): `{ label, action }`.
pub fn menu_item(label: &str, action: impl Into<Value>) -> Value {
    serde_json::json!({ "label": label, "action": action.into() })
}
/// A swipe action of a row: `{ label, action }` (add `"icon"`, `"role"`, `"tint"` with [`with_key`]).
pub fn swipe_action(label: &str, action: impl Into<Value>) -> Value {
    serde_json::json!({ "label": label, "action": action.into() })
}
/// A toolbar item: `{ id, label, icon, action }`.
pub fn toolbar_item(id: &str, label: &str, icon: &str, action: impl Into<Value>) -> Value {
    serde_json::json!({ "id": id, "label": label, "icon": icon, "placement": "primary", "action": action.into() })
}
/// Adds a property to an object built by one of the functions above (a tab, an option, a menu item …).
pub fn with_key(mut obj: Value, key: &str, value: impl Into<Value>) -> Value {
    if let Value::Object(m) = &mut obj {
        m.insert(key.into(), value.into());
    }
    obj
}
/// A data source read with `GET` (`url` a path or an expression).
pub fn source(url: &str) -> Value {
    serde_json::json!({ "url": url })
}
/// A data source with a fixed value.
pub fn source_value(value: impl Into<Value>) -> Value {
    serde_json::json!({ "value": value.into() })
}

// --- actions (README § 4.5) ---------------------------------------------------------------------------

/// Calls the extension: `.with("method", "DELETE")`, `.with("body", …)`, `.with("refresh", true)`.
pub fn http(path: &str) -> Action {
    Action::kind("http").with("path", path)
}
/// Pushes the screen at `to`; `.with("present", "sheet")`.
pub fn navigate(to: &str) -> Action {
    Action::kind("navigate").with("to", to)
}
/// Closes the sheet or pops the screen.
pub fn back() -> Action {
    Action::kind("back")
}
/// Sets one state path.
pub fn set_state(state: &str, value: impl Into<Value>) -> Action {
    Action::kind("set").with("state", state).with("value", value)
}
/// Sets several state paths together.
pub fn set_values(values: impl IntoIterator<Item = (&'static str, Value)>) -> Action {
    let m: Map<String, Value> = values.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    Action::kind("set").with("values", Value::Object(m))
}
/// Fetches these sources again (none: all).
pub fn refresh(sources: impl IntoIterator<Item = &'static str>) -> Action {
    let a = Action::kind("refresh");
    let s: Vec<Value> = sources.into_iter().map(Value::from).collect();
    if s.is_empty() { a } else { a.with("sources", Value::Array(s)) }
}
/// The next page of a paged source.
pub fn more(source: &str) -> Action {
    Action::kind("more").with("source", source)
}
/// A `https://` address in the browser.
pub fn open(url: &str) -> Action {
    Action::kind("open").with("url", url)
}
/// The share sheet.
pub fn share() -> Action {
    Action::kind("share")
}
/// The clipboard.
pub fn copy(text: &str) -> Action {
    Action::kind("copy").with("text", text)
}
/// Haptic feedback: `selection`, `success`, `warning`, `error`, `light`, `medium`, `heavy`.
pub fn haptic(style: &str) -> Action {
    Action::kind("haptic").with("style", style)
}
/// Asks first, then runs `then`.
pub fn confirm(title: &str, then: impl Into<Value>) -> Action {
    Action::kind("confirm").with("title", title).with("then", then)
}
/// A short message: `info`, `success`, `error`.
pub fn toast(message: &str) -> Action {
    Action::kind("toast").with("message", message)
}
/// A toast with one button, "Undo" or any `label` (README § 4.5, revision 3): tapping it runs `action`.
pub fn toast_with_action(message: &str, label: &str, action: impl Into<Value>) -> Action {
    toast(message).with("action", serde_json::json!({ "label": label, "action": action.into() }))
}
/// Fetches a file and hands it to the person (README § 4.5, revision 3): `.with("mode", "share")`, `.with("stepUp", true)`,
/// `.with("progress", "pct")`, `.with("filename", …)`.
pub fn download(path: &str) -> Action {
    Action::kind("download").with("path", path)
}
/// Opens a `photo` field's camera or scanner (revision 3): `field` is `"<form id>.<name>"` or the field's `bind`.
pub fn capture(field: &str) -> Action {
    Action::kind("capture").with("field", field)
}
/// Asks the platform's permission to show notifications (README § 4.5, revision 4): `.with("then", …)`, `.with("catch", …)`.
/// Run it from a button or a toggle, never `onAppear` (the validator warns).
pub fn allow_notifications() -> Action {
    Action::kind("allowNotifications")
}
/// A document-level keyboard shortcut (README § 4.4, revision 3): `keys` like `"mod+k"` or `"g i"`.
pub fn doc_shortcut(keys: &str, label: &str, action: impl Into<Value>) -> Value {
    serde_json::json!({ "keys": keys, "label": label, "action": action.into() })
}
/// Scrolls to the block with this `id`.
pub fn scroll_to(id: &str) -> Action {
    Action::kind("scroll").with("to", id)
}
