//! A store in memory: for tests (this crate's and the apps'), and the reference for what a
//! [`Store`] must do (ETags, ctags, sync tokens with tombstones).
use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::auth::Principal;
use crate::store::{Changes, Collection, CollectionProps, Condition, Error, Meta, Object, Result, Store};

#[derive(Clone, Debug, Default)]
struct Coll {
    meta: Collection,
    objects: BTreeMap<String, (String, Vec<u8>, u64)>,
    /// name → revision it was deleted at
    tombstones: BTreeMap<String, u64>,
    rev: u64,
}

/// Every person's collections, keyed by username.
#[derive(Default)]
pub struct MemStore {
    homes: Mutex<BTreeMap<String, BTreeMap<String, Coll>>>,
}

fn etag(data: &[u8], rev: u64) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in data {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("\"{h:016x}-{rev}\"")
}

impl MemStore {
    /// A collection for `username`, made directly (a test's starting point).
    pub fn add_collection(&self, username: &str, id: &str, name: &str, components: &[&str]) {
        let meta = Collection { id: id.into(), display_name: name.into(), components: components.iter().map(|s| s.to_string()).collect(), ctag: "0".into(), sync_token: "0".into(), writable: true, ..Default::default() };
        self.homes.lock().unwrap().entry(username.into()).or_default().insert(id.into(), Coll { meta, ..Default::default() });
    }

    fn with<T>(&self, p: &Principal, coll: &str, f: impl FnOnce(&mut Coll) -> Result<T>) -> Result<T> {
        let mut homes = self.homes.lock().unwrap();
        let c = homes.get_mut(&p.username).and_then(|h| h.get_mut(coll)).ok_or(Error::NotFound)?;
        f(c)
    }
}

fn bump(c: &mut Coll) -> u64 {
    c.rev += 1;
    c.meta.ctag = c.rev.to_string();
    c.meta.sync_token = c.rev.to_string();
    c.rev
}

impl Store for MemStore {
    fn collections(&self, p: &Principal) -> Result<Vec<Collection>> {
        Ok(self.homes.lock().unwrap().get(&p.username).map(|h| h.values().map(|c| c.meta.clone()).collect()).unwrap_or_default())
    }
    fn list(&self, p: &Principal, coll: &str) -> Result<Vec<Meta>> {
        self.with(p, coll, |c| Ok(c.objects.iter().map(|(n, (e, _, _))| Meta { name: n.clone(), etag: e.clone() }).collect()))
    }
    fn get(&self, p: &Principal, coll: &str, name: &str) -> Result<Option<Object>> {
        self.with(p, coll, |c| Ok(c.objects.get(name).map(|(e, d, _)| Object { name: name.into(), etag: e.clone(), data: d.clone() })))
    }
    fn put(&self, p: &Principal, coll: &str, name: &str, data: &[u8], cond: &Condition) -> Result<(String, bool)> {
        self.with(p, coll, |c| {
            if !c.meta.writable {
                return Err(Error::Forbidden);
            }
            if !cond.passes(c.objects.get(name).map(|o| o.0.as_str())) {
                return Err(Error::PreconditionFailed);
            }
            if std::str::from_utf8(data).map(|s| !s.contains("BEGIN:")).unwrap_or(true) {
                return Err(Error::Invalid("not iCalendar or vCard".into()));
            }
            let rev = bump(c);
            let e = etag(data, rev);
            let created = c.objects.insert(name.into(), (e.clone(), data.to_vec(), rev)).is_none();
            c.tombstones.remove(name);
            Ok((e, created))
        })
    }
    fn delete(&self, p: &Principal, coll: &str, name: &str, cond: &Condition) -> Result<()> {
        self.with(p, coll, |c| {
            if !c.meta.writable {
                return Err(Error::Forbidden);
            }
            let cur = c.objects.get(name).map(|o| o.0.clone()).ok_or(Error::NotFound)?;
            if !cond.passes(Some(&cur)) {
                return Err(Error::PreconditionFailed);
            }
            c.objects.remove(name);
            let rev = bump(c);
            c.tombstones.insert(name.into(), rev);
            Ok(())
        })
    }
    fn create_collection(&self, p: &Principal, id: &str, props: &CollectionProps) -> Result<()> {
        let mut homes = self.homes.lock().unwrap();
        let home = homes.entry(p.username.clone()).or_default();
        if home.contains_key(id) {
            return Err(Error::Exists);
        }
        let meta = Collection {
            id: id.into(),
            display_name: props.display_name.clone().unwrap_or_else(|| id.into()),
            color: props.color.clone(),
            description: props.description.clone(),
            components: props.components.clone().unwrap_or_default(),
            ctag: "0".into(),
            sync_token: "0".into(),
            writable: true,
            order: props.order,
        };
        home.insert(id.into(), Coll { meta, ..Default::default() });
        Ok(())
    }
    fn update_collection(&self, p: &Principal, id: &str, props: &CollectionProps) -> Result<()> {
        self.with(p, id, |c| {
            if let Some(v) = &props.display_name {
                c.meta.display_name = v.clone();
            }
            if let Some(v) = &props.color {
                c.meta.color = Some(v.clone());
            }
            if let Some(v) = &props.description {
                c.meta.description = Some(v.clone());
            }
            if props.order.is_some() {
                c.meta.order = props.order;
            }
            bump(c);
            Ok(())
        })
    }
    fn delete_collection(&self, p: &Principal, id: &str) -> Result<()> {
        let mut homes = self.homes.lock().unwrap();
        homes.get_mut(&p.username).and_then(|h| h.remove(id)).map(|_| ()).ok_or(Error::NotFound)
    }
    fn changes(&self, p: &Principal, coll: &str, token: Option<&str>) -> Result<Changes> {
        self.with(p, coll, |c| {
            let since = match token {
                None => 0,
                Some(t) => t.parse::<u64>().ok().filter(|t| *t <= c.rev).ok_or(Error::InvalidSyncToken)?,
            };
            Ok(Changes {
                token: c.rev.to_string(),
                changed: c.objects.iter().filter(|(_, o)| o.2 > since).map(|(n, _)| n.clone()).collect(),
                deleted: if since == 0 { vec![] } else { c.tombstones.iter().filter(|(_, r)| **r > since).map(|(n, _)| n.clone()).collect() },
            })
        })
    }
}
