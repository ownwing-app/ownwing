//! The adaptive UI's screens as data (packages/contracts/ui/README.md): the screen document type, builders
//! for every block and action, and the validator. Feature `ui`; the TypeScript twin is
//! `@ownwing/sdk/ui` (`packages/sdk/typescript/src/ui/`), and both pass the same examples.
//!
//! An extension's server answers `GET <screen path>` with [`ScreenDocument::to_json`] (media type
//! [`MEDIA_TYPE`]); its tests call [`validate_document`] on every screen it serves.
//! The revision of version 1 of the specification this crate implements is [`SPEC_REVISION`].
mod builders;
mod expr_parse;
mod fill;
mod pathdata;
mod regex;
mod richtext;
mod shortcut;
mod validate;

pub use builders::*;
pub use richtext::{decode_entities, html_to_richtext, markdown_to_richtext, safe_color, safe_href, RichTextOptions};
pub use expr_parse::{helper_names, parse as parse_expression, ParseError};
pub use fill::{check_fill, color_luminance, fill_luminance, ink_on, is_color_value, parse_hex, relative_luminance, Rgba, COLOR_TOKENS, INK_THRESHOLD};
pub use pathdata::path_problem;
pub use shortcut::{normalize_shortcut, parse_shortcut, Shortcut, ShortcutRefusal, ShortcutStep, REFUSED_SHORTCUTS};
pub use validate::{schema, validate_accessory, validate_document, validate_live, MAX_LIVE_ACTIONS, MAX_LIVE_ACTIVITY_BYTES, MAX_LIVE_ALERTS, Problem, Validation, MAX_BLOCKS, MAX_BYTES, MAX_DEPTH, ROOTS};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The media type a screen document is served with.
pub const MEDIA_TYPE: &str = "application/vnd.ownwing.ui+json";

/// The revision of version 1 of the specification this crate implements (README § 17).
pub const SPEC_REVISION: u32 = 4;

/// A screen document: what `GET <screen path>` answers (README § 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenDocument {
    pub version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub large_title: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub toolbar: Vec<Value>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub state: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub data: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_appear: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<bool>,
    /// replaces the accent token on this screen (revision 3)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<Value>,
    /// state kept on this device between visits: key to `"screen"` or `"app"` (revision 3)
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub persist: Map<String, Value>,
    /// keyboard shortcuts with no control of their own (revision 3), see [`doc_shortcut`]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shortcuts: Vec<Value>,
    /// an ambient screen (revision 4, README § 2.3), see [`ScreenDocument::ambient`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient: Option<Value>,
    pub body: Value,
}

impl ScreenDocument {
    /// A version 1 screen drawing `body`.
    pub fn new(body: Block) -> Self {
        Self {
            version: 1,
            title: None,
            subtitle: None,
            large_title: None,
            toolbar: Vec::new(),
            state: Map::new(),
            data: Map::new(),
            events: None,
            search: None,
            on_appear: None,
            cache: None,
            accent: None,
            persist: Map::new(),
            shortcuts: Vec::new(),
            ambient: None,
            body: body.into(),
        }
    }
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.into());
        self
    }
    #[must_use]
    pub fn subtitle(mut self, subtitle: &str) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }
    #[must_use]
    pub fn large_title(mut self, on: bool) -> Self {
        self.large_title = Some(on);
        self
    }
    /// Adds a toolbar item ([`toolbar_item`]).
    #[must_use]
    pub fn toolbar_item(mut self, item: Value) -> Self {
        self.toolbar.push(item);
        self
    }
    /// Declares a state variable and its first value.
    #[must_use]
    pub fn state(mut self, name: &str, first: impl Into<Value>) -> Self {
        self.state.insert(name.into(), first.into());
        self
    }
    /// Declares a data source ([`source`], [`source_value`]).
    #[must_use]
    pub fn data(mut self, name: &str, source: Value) -> Self {
        self.data.insert(name.into(), source);
        self
    }
    /// The screen's event stream (README § 6.4).
    #[must_use]
    pub fn events(mut self, url: &str) -> Self {
        self.events = Some(serde_json::json!({ "url": url }));
        self
    }
    /// The screen's search field, bound to a state path.
    #[must_use]
    pub fn search(mut self, bind: &str, placeholder: &str) -> Self {
        self.search = Some(serde_json::json!({ "bind": bind, "placeholder": placeholder }));
        self
    }
    #[must_use]
    pub fn on_appear(mut self, actions: impl Into<Value>) -> Self {
        self.on_appear = Some(actions.into());
        self
    }
    #[must_use]
    pub fn cache(mut self, on: bool) -> Self {
        self.cache = Some(on);
        self
    }
    /// The screen's accent colour (revision 3): a colour or an expression (`"=state.accent"`).
    #[must_use]
    pub fn accent(mut self, color: impl Into<Value>) -> Self {
        self.accent = Some(color.into());
        self
    }
    /// Keeps a state key on this device (revision 3): `"screen"` or `"app"` (README § 7).
    #[must_use]
    pub fn persist(mut self, key: &str, scope: &str) -> Self {
        self.persist.insert(key.into(), scope.into());
        self
    }
    /// Adds a keyboard shortcut with no control of its own ([`doc_shortcut`], revision 3).
    #[must_use]
    pub fn shortcut(mut self, shortcut: Value) -> Self {
        self.shortcuts.push(shortcut);
        self
    }
    /// Makes it an ambient screen (revision 4, README § 2.3): full screen, no chrome, kept awake. `keep_awake` and `shift`
    /// default to true when `None`; `dim` is seconds without a touch before the body fades (0 never, else 10 to 3600).
    #[must_use]
    pub fn ambient(mut self, keep_awake: Option<bool>, dim: Option<f64>, shift: Option<bool>) -> Self {
        let mut a = Map::new();
        if let Some(k) = keep_awake {
            a.insert("keepAwake".into(), k.into());
        }
        if let Some(d) = dim {
            a.insert("dim".into(), d.into());
        }
        if let Some(s) = shift {
            a.insert("shift".into(), s.into());
        }
        self.ambient = Some(Value::Object(a));
        self
    }
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("a screen document is JSON")
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a screen document is JSON")
    }
    /// [`validate_document`] on this screen.
    pub fn validate(&self) -> Validation {
        validate_document(&self.to_value())
    }
}

/// The accessory document (README § 2.1, revision 3): a screen document without title, toolbar, search, persist,
/// shortcuts or accent. Answer the manifest's `ui.accessory` path with [`AccessoryDocument::to_json`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessoryDocument {
    pub version: u8,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub state: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub data: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_appear: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<bool>,
    pub body: Value,
}

impl AccessoryDocument {
    /// A version 1 accessory drawing `body`.
    pub fn new(body: Block) -> Self {
        Self { version: 1, state: Map::new(), data: Map::new(), events: None, on_appear: None, cache: None, body: body.into() }
    }
    /// Declares a state variable and its first value.
    #[must_use]
    pub fn state(mut self, name: &str, first: impl Into<Value>) -> Self {
        self.state.insert(name.into(), first.into());
        self
    }
    /// Declares a data source ([`source`], [`source_value`]).
    #[must_use]
    pub fn data(mut self, name: &str, source: Value) -> Self {
        self.data.insert(name.into(), source);
        self
    }
    /// The event stream (README § 6.4).
    #[must_use]
    pub fn events(mut self, url: &str) -> Self {
        self.events = Some(serde_json::json!({ "url": url }));
        self
    }
    #[must_use]
    pub fn on_appear(mut self, actions: impl Into<Value>) -> Self {
        self.on_appear = Some(actions.into());
        self
    }
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("an accessory document is JSON")
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("an accessory document is JSON")
    }
    /// [`validate_accessory`] on this document.
    pub fn validate(&self) -> Validation {
        validate_accessory(&self.to_value())
    }
}

/// The live document (README § 2.2, revision 4): what the manifest's `ui.live` path answers, with the activity the
/// platforms show outside the app and its alerts. Plain data: no expressions, instants in epoch milliseconds. Build the
/// parts with [`live_activity`], [`live_timer_until`], [`live_timer_since`], [`live_control`] and [`live_alert`];
/// answer with [`LiveDocument::to_json`] after [`LiveDocument::validate`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveDocument {
    pub version: u8,
    /// what runs now; `null` when nothing does (the platforms end what they show)
    pub activity: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alerts: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_at: Option<f64>,
}

impl LiveDocument {
    /// A version 1 live document running `activity` ([`live_activity`]).
    pub fn new(activity: Value) -> Self {
        Self { version: 1, activity, alerts: Vec::new(), refresh_at: None }
    }
    /// Nothing runs.
    pub fn idle() -> Self {
        Self::new(Value::Null)
    }
    /// Adds an alert ([`live_alert`]).
    #[must_use]
    pub fn alert(mut self, alert: Value) -> Self {
        self.alerts.push(alert);
        self
    }
    /// Fetch it again at this instant (epoch milliseconds).
    #[must_use]
    pub fn refresh_at(mut self, at: f64) -> Self {
        self.refresh_at = Some(at);
        self
    }
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("a live document is JSON")
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a live document is JSON")
    }
    /// [`validate_live`] on this document.
    pub fn validate(&self) -> Validation {
        validate_live(&self.to_value())
    }
}

/// An activity: `{ id, title }`; add `subtitle`, `icon`, `color` (`#RRGGBB`), `timer` ([`live_timer_until`]), `actions`
/// (up to three [`live_control`]s), `open`, `sound` and `volume` with [`with_key`].
pub fn live_activity(id: &str, title: &str) -> Value {
    serde_json::json!({ "id": id, "title": title })
}
/// A countdown for an activity: ends at `until` (epoch ms) while `running`; `total` is a full round in ms.
pub fn live_timer_until(until: f64, running: bool, total: f64) -> Value {
    serde_json::json!({ "until": until, "running": running, "total": total })
}
/// A count up for an activity: counting since `since` (epoch ms) while `running`.
pub fn live_timer_since(since: f64, running: bool) -> Value {
    serde_json::json!({ "since": since, "running": running })
}
/// A control the platform runs without opening the app: it calls `path` (`POST` unless you add `"method"`).
pub fn live_control(id: &str, label: &str, path: &str) -> Value {
    serde_json::json!({ "id": id, "label": label, "path": path })
}
/// A local notification at `at` (epoch ms); add `body`, `sound` and `actions` with [`with_key`].
pub fn live_alert(id: &str, at: f64, title: &str) -> Value {
    serde_json::json!({ "id": id, "at": at, "title": title })
}
