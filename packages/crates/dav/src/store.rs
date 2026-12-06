//! What a DAV server stores, as the app sees it: a person's collections (calendars, reminders
//! lists, address books) of objects (one `.ics` or `.vcf` each). The app implements [`Store`] on
//! its own files and index, with its own sharing rules; the protocol is this crate's.
use crate::auth::Principal;

/// A collection in a person's home.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Collection {
    /// its path segment in the home (`home`, `_family~family`): `[A-Za-z0-9._@+=~-]`
    pub id: String,
    pub display_name: String,
    /// `#rrggbb` (Apple's `calendar-color` adds `ff`)
    pub color: Option<String>,
    pub description: Option<String>,
    /// CalDAV: `VEVENT`, `VTODO`; empty for an address book
    pub components: Vec<String>,
    /// changes with every change inside (`getctag`)
    pub ctag: String,
    /// the current sync token (an opaque string the store understands)
    pub sync_token: String,
    /// may this person change what is inside?
    pub writable: bool,
    /// Apple's `calendar-order`
    pub order: Option<i64>,
}

/// An object's name and version.
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    /// its file name (`<uuid>.ics`)
    pub name: String,
    /// a strong ETag, quoted: `"…"`
    pub etag: String,
}

/// An object and its content.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub name: String,
    pub etag: String,
    pub data: Vec<u8>,
}

/// What a sync-collection report gets: the token now, and what changed since the one asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub token: String,
    pub changed: Vec<String>,
    pub deleted: Vec<String>,
}

/// A calendar-query's filter, as far as a store needs it: the component asked and, for
/// `time-range`, its bounds in iCalendar UTC form (`20261201T000000Z`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalendarQuery {
    pub component: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
}

/// A new or changed collection's properties (MKCALENDAR, extended MKCOL, PROPPATCH); `None`
/// leaves one as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CollectionProps {
    pub display_name: Option<String>,
    pub color: Option<String>,
    pub description: Option<String>,
    pub components: Option<Vec<String>>,
    pub order: Option<i64>,
}

/// Why a store refused.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    NotFound,
    /// not this person's to change: 403
    Forbidden,
    /// the object changed (an If-Match that doesn't match): 412
    PreconditionFailed,
    /// it exists already (MKCALENDAR on a taken name): 405
    Exists,
    /// a body the store can't take (not iCalendar, no UID, a UID used by another object): 400/403
    Invalid(String),
    /// the sync token is unknown or too old: 403 valid-sync-token
    InvalidSyncToken,
    /// the disk, the index: 500
    Internal(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Conditions on a write, from `If-Match` and `If-None-Match: *`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Condition {
    pub if_match: Option<String>,
    pub if_none_match_any: bool,
}

impl Condition {
    /// Does the current ETag (if any) pass?
    pub fn passes(&self, current: Option<&str>) -> bool {
        if self.if_none_match_any && current.is_some() {
            return false;
        }
        match (&self.if_match, current) {
            (Some(m), Some(c)) => m == "*" || m.split(',').any(|e| e.trim() == c),
            (Some(_), None) => false,
            (None, _) => true,
        }
    }
}

/// A person's DAV storage. Every call names the person; the store decides what they may see and
/// change (their own, the family's, what is shared with them).
pub trait Store: Send + Sync {
    /// The collections in this person's home.
    fn collections(&self, p: &Principal) -> Result<Vec<Collection>>;
    fn collection(&self, p: &Principal, id: &str) -> Result<Option<Collection>> {
        Ok(self.collections(p)?.into_iter().find(|c| c.id == id))
    }
    /// Every object in a collection.
    fn list(&self, p: &Principal, coll: &str) -> Result<Vec<Meta>>;
    fn get(&self, p: &Principal, coll: &str, name: &str) -> Result<Option<Object>>;
    /// Writes an object (the condition is checked again under the store's own lock). Returns its
    /// new ETag and whether it is new.
    fn put(&self, p: &Principal, coll: &str, name: &str, data: &[u8], cond: &Condition) -> Result<(String, bool)>;
    fn delete(&self, p: &Principal, coll: &str, name: &str, cond: &Condition) -> Result<()>;
    fn create_collection(&self, p: &Principal, id: &str, props: &CollectionProps) -> Result<()>;
    fn update_collection(&self, p: &Principal, id: &str, props: &CollectionProps) -> Result<()>;
    fn delete_collection(&self, p: &Principal, id: &str) -> Result<()>;
    /// What changed since `token` (`None`: everything, a first sync).
    fn changes(&self, p: &Principal, coll: &str, token: Option<&str>) -> Result<Changes>;
    /// The names a calendar-query matches; `None` lets this crate filter by component only.
    fn query(&self, _p: &Principal, _coll: &str, _q: &CalendarQuery) -> Result<Option<Vec<String>>> {
        Ok(None)
    }
}
