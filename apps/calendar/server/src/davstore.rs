//! The calendars as CalDAV sees them (`packages/crates/dav`): a person's home holds their own collections
//! (`<slug>`), the family's (`_family~<slug>`) and those shared with them (`<owner>~<slug>`). The
//! same files and index as the JSON API.
use std::sync::Arc;

use dav::{CalendarQuery, Changes, Collection, CollectionProps, Condition, Error, Meta, Object, Principal, store::Result};

use crate::model;
use crate::store::{self, Coll, Refusal, Store, Who};

pub struct DavStore(pub Arc<Store>);

/// A DAV principal as a person: an app password for Calendar or Reminders lets them have their own.
pub fn who_of(p: &Principal) -> Who {
    Who { sub: p.sub.clone(), username: p.username.clone(), name: String::new(), own: p.can_read(), write: p.can_write() }
}

fn split(id: &str, me: &str) -> (String, String) {
    match id.split_once('~') {
        Some((o, s)) => (o.to_string(), s.to_string()),
        None => (me.to_string(), id.to_string()),
    }
}

fn dav_id(c: &Coll, me: &str) -> String {
    if c.owner == me { c.slug.clone() } else { format!("{}~{}", c.owner, c.slug) }
}

fn err(e: anyhow::Error) -> Error {
    match e.downcast_ref::<Refusal>() {
        Some(Refusal(404, _)) => Error::NotFound,
        Some(Refusal(403, _)) => Error::Forbidden,
        Some(Refusal(409, _)) => Error::PreconditionFailed,
        Some(Refusal(_, m)) => Error::Invalid(m.clone()),
        None => Error::Internal(format!("{e:#}")),
    }
}

fn stem(name: &str) -> Option<&str> {
    name.strip_suffix(".ics").filter(|s| store::safe_name(s))
}

impl DavStore {
    fn coll(&self, p: &Principal, id: &str) -> Result<Coll> {
        let w = who_of(p);
        let (o, s) = split(id, &w.username);
        self.0.coll(&w, &o, &s).map_err(err)
    }

    fn collection(&self, c: &Coll, me: &str) -> Collection {
        Collection {
            id: dav_id(c, me),
            display_name: c.meta.name.clone(),
            color: Some(c.meta.color.clone()),
            description: c.meta.description.clone(),
            components: c.components(),
            ctag: c.rev.to_string(),
            sync_token: c.rev.to_string(),
            writable: c.writable(),
            order: c.meta.order,
        }
    }
}

impl dav::Store for DavStore {
    fn collections(&self, p: &Principal) -> Result<Vec<Collection>> {
        let w = who_of(p);
        let _ = self.0.ensure_defaults(&w);
        let hidden = self.0.hidden(&w).unwrap_or_default();
        Ok(self.0.colls(&w).map_err(err)?.iter().filter(|c| !hidden.contains(&c.id()) || c.owner == w.username).map(|c| self.collection(c, &w.username)).collect())
    }

    fn collection(&self, p: &Principal, id: &str) -> Result<Option<Collection>> {
        match self.coll(p, id) {
            Ok(c) => Ok(Some(self.collection(&c, &p.username))),
            Err(Error::NotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn list(&self, p: &Principal, coll: &str) -> Result<Vec<Meta>> {
        let c = self.coll(p, coll)?;
        Ok(self.0.rows(&c.owner, &c.slug, None).map_err(err)?.into_iter().map(|r| Meta { name: format!("{}.ics", r.name), etag: r.etag }).collect())
    }

    fn get(&self, p: &Principal, coll: &str, name: &str) -> Result<Option<Object>> {
        let c = self.coll(p, coll)?;
        let Some(n) = stem(name) else { return Ok(None) };
        Ok(self.0.read(&c.owner, &c.slug, n).map_err(err)?.map(|(data, etag)| Object { name: name.into(), etag, data }))
    }

    fn put(&self, p: &Principal, coll: &str, name: &str, data: &[u8], cond: &Condition) -> Result<(String, bool)> {
        let c = self.coll(p, coll)?;
        if !c.writable() {
            return Err(Error::Forbidden);
        }
        let n = stem(name).ok_or_else(|| Error::Invalid("names are <uid>.ics".into()))?;
        let text = std::str::from_utf8(data).map_err(|_| Error::Invalid("not UTF-8".into()))?;
        let cal = crate::ical::parse(text).map_err(Error::Invalid)?;
        let uid = model::uid_of(&cal).map_err(Error::Invalid)?;
        // one UID per collection (RFC 4791 no-uid-conflict)
        if let Some(other) = self.0.row_by_uid(&c.owner, &c.slug, &uid).map_err(err)?
            && other != n
        {
            return Err(Error::Invalid("another object has this UID".into()));
        }
        let current = self.0.read(&c.owner, &c.slug, n).map_err(err)?.map(|x| x.1);
        if !cond.passes(current.as_deref()) {
            return Err(Error::PreconditionFailed);
        }
        let want = if cond.if_none_match_any { Some(None) } else { cond.if_match.as_deref().filter(|m| *m != "*").map(Some) };
        self.0.write(&c, n, data, want).map_err(err)
    }

    fn delete(&self, p: &Principal, coll: &str, name: &str, cond: &Condition) -> Result<()> {
        let c = self.coll(p, coll)?;
        if !c.writable() {
            return Err(Error::Forbidden);
        }
        let n = stem(name).ok_or(Error::NotFound)?;
        let m = cond.if_match.as_deref().filter(|m| *m != "*");
        if self.0.remove(&c, n, m).map_err(err)? { Ok(()) } else { Err(Error::NotFound) }
    }

    fn create_collection(&self, p: &Principal, id: &str, props: &CollectionProps) -> Result<()> {
        let w = who_of(p);
        if id.contains('~') {
            return Err(Error::Forbidden);
        }
        let comps = props.components.clone().unwrap_or_default();
        let kind = if comps.iter().any(|c| c == "VTODO") && !comps.iter().any(|c| c == "VEVENT") { "reminders" } else { "events" };
        let meta = store::Meta {
            name: props.display_name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_string()),
            color: props.color.clone().unwrap_or_else(|| "#0a84ff".into()),
            kind: kind.into(),
            source: "local".into(),
            description: props.description.clone(),
            order: props.order,
            icon: (kind == "reminders").then(|| "list".to_string()),
            ..Default::default()
        };
        match self.0.create_coll(&w, false, Some(id), meta) {
            Ok(_) => Ok(()),
            Err(e) => match e.downcast_ref::<Refusal>() {
                Some(Refusal(409, _)) => Err(Error::Exists),
                _ => Err(err(e)),
            },
        }
    }

    fn update_collection(&self, p: &Principal, id: &str, props: &CollectionProps) -> Result<()> {
        let c = self.coll(p, id)?;
        if c.role < store::Role::Editor {
            return Err(Error::Forbidden);
        }
        self.0
            .update_meta(&c, |m| {
                if let Some(n) = props.display_name.as_ref().filter(|n| !n.is_empty()) {
                    m.name = n.clone();
                }
                if let Some(col) = &props.color
                    && col.starts_with('#')
                    && col.len() == 7
                {
                    m.color = col.to_ascii_lowercase();
                }
                if props.description.is_some() {
                    m.description = props.description.clone().filter(|d| !d.is_empty());
                }
                if props.order.is_some() {
                    m.order = props.order;
                }
            })
            .map(|_| ())
            .map_err(err)
    }

    fn delete_collection(&self, p: &Principal, id: &str) -> Result<()> {
        let c = self.coll(p, id)?;
        let w = who_of(p);
        if c.role == store::Role::Owner {
            self.0.delete_coll(&c).map_err(err)
        } else {
            // a shared or family calendar removed from a phone: it leaves this person's list
            self.0.leave(&w, &c.owner, &c.slug).map_err(err)
        }
    }

    fn changes(&self, p: &Principal, coll: &str, token: Option<&str>) -> Result<Changes> {
        let c = self.coll(p, coll)?;
        let since = match token {
            None => 0,
            Some(t) => t.parse::<i64>().map_err(|_| Error::InvalidSyncToken)?,
        };
        let (rev, changed, deleted) = self.0.changes(&c.owner, &c.slug, since).map_err(err)?.ok_or(Error::InvalidSyncToken)?;
        Ok(Changes { token: rev.to_string(), changed: changed.into_iter().map(|n| format!("{n}.ics")).collect(), deleted: deleted.into_iter().map(|n| format!("{n}.ics")).collect() })
    }

    fn query(&self, p: &Principal, coll: &str, q: &CalendarQuery) -> Result<Option<Vec<String>>> {
        let c = self.coll(p, coll)?;
        let ms = |s: &Option<String>| s.as_deref().and_then(|v| crate::ical::parse_when(v, None, None, None)).map(|w| w.utc().timestamp_millis());
        let range = match (ms(&q.start), ms(&q.end)) {
            (None, None) => None,
            (a, b) => Some((a.unwrap_or(i64::MIN), b.unwrap_or(i64::MAX))),
        };
        let rows = self.0.rows(&c.owner, &c.slug, range).map_err(err)?;
        Ok(Some(rows.into_iter().filter(|r| q.component.as_deref().is_none_or(|k| r.comp == k)).map(|r| format!("{}.ics", r.name)).collect()))
    }
}
