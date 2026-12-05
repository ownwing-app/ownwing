//! `.ics` files from outside: an import (Google Takeout, an iCloud export) and subscriptions to
//! any `.ics` address, fetched again by the server. Both are split into one object per UID, the
//! way CalDAV keeps them, each with the time zones the file carried.
use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Result, anyhow};
use sha2::Digest;

use crate::ical::{self, Comp, Prop};
use crate::model;
use crate::store::{self, Coll, Store};

/// The objects of one VCALENDAR file: (uid, its own VCALENDAR), in the file's order.
pub fn split(text: &str) -> Result<Vec<(String, Vec<Comp>)>> {
    let cals = ical::parse(text).map_err(|e| anyhow!(e))?;
    if !cals.iter().any(|c| c.name == "VCALENDAR") {
        return Err(anyhow!("no VCALENDAR"));
    }
    let tzs: Vec<Comp> = cals.iter().flat_map(|c| c.comps.iter()).filter(|c| c.name == "VTIMEZONE").cloned().collect();
    let mut order: Vec<String> = Vec::new();
    let mut groups: BTreeMap<String, Vec<Comp>> = BTreeMap::new();
    for item in model::items(&cals) {
        let uid = item.text("UID").filter(|u| !u.is_empty()).unwrap_or_else(|| {
            // no UID (some exports): one from its content, the same every time
            let h = sha2::Sha256::digest(ical::write(std::slice::from_ref(item)).as_bytes());
            h.iter().take(12).map(|b| format!("{b:02x}")).collect()
        });
        let mut item = item.clone();
        if item.prop("UID").is_none() {
            item.props.insert(0, Prop::new("UID", &uid));
        }
        if !groups.contains_key(&uid) {
            order.push(uid.clone());
        }
        groups.entry(uid).or_default().push(item);
    }
    Ok(order
        .into_iter()
        .map(|uid| {
            let items = groups.remove(&uid).unwrap_or_default();
            let mut cal = Comp::new("VCALENDAR");
            cal.props.push(Prop::new("VERSION", "2.0"));
            cal.props.push(Prop::new("PRODID", model::PRODID));
            let used: Vec<String> = items.iter().flat_map(|i| i.props.iter()).filter_map(|p| p.param("TZID").map(str::to_string)).collect();
            cal.comps.extend(tzs.iter().filter(|t| t.text("TZID").is_some_and(|id| used.contains(&id))).cloned());
            cal.comps.extend(items);
            (uid, vec![cal])
        })
        .collect())
}

/// A file name for a UID: the UID itself when it is a safe name, else a digest of it.
pub fn name_for(uid: &str) -> String {
    if store::safe_name(uid) && uid.len() <= 120 {
        return uid.to_string();
    }
    let h = sha2::Sha256::digest(uid.as_bytes());
    h.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// The calendar's own name (`X-WR-CALNAME`).
pub fn cal_name(text: &str) -> Option<String> {
    ical::parse(text).ok()?.iter().find_map(|c| c.text("X-WR-CALNAME")).filter(|n| !n.trim().is_empty())
}

/// Fetches a calendar address (redirects followed, 20 MB at most).
pub fn fetch(url: &str) -> Result<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(5)
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent("OwnWing-Calendar")
        .build()
        .into();
    let mut res = agent.get(url).header("accept", "text/calendar, */*").call().map_err(|e| anyhow!("{e}"))?;
    let s = res.status().as_u16();
    if s != 200 {
        return Err(anyhow!("HTTP {s}"));
    }
    Ok(res.body_mut().with_config().limit(20 << 20).read_to_string()?)
}

/// Puts a subscription's objects in place of what it held.
pub fn replace(st: &Store, c: &Coll, groups: Vec<(String, Vec<Comp>)>) -> Result<()> {
    let mut keep = Vec::new();
    for (uid, cal) in groups {
        let name = name_for(&uid);
        let data = ical::write(&cal);
        if st.read(&c.owner, &c.slug, &name)?.is_none_or(|(d, _)| d != data.as_bytes()) {
            st.write_as_server(c, &name, data.as_bytes())?;
        }
        keep.push(name);
    }
    let mut server = c.clone();
    server.meta.source = "local".into();
    for r in st.rows(&c.owner, &c.slug, None)? {
        if !keep.contains(&r.name) {
            st.remove(&server, &r.name, None)?;
        }
    }
    Ok(())
}

pub fn refresh_one(st: &Store, c: &Coll) -> Result<()> {
    let url = c.meta.url.clone().ok_or_else(|| anyhow!("no address"))?;
    let text = fetch(&url)?;
    replace(st, c, split(&text)?)?;
    st.update_meta(c, |m| m.fetched = Some(store::now_ms()))?;
    Ok(())
}

/// Every subscription whose last fetch is older than `every`.
pub fn refresh_due(st: &Store, every: Duration) {
    for c in st.subscriptions() {
        if c.meta.fetched.is_some_and(|f| store::now_ms() - f < every.as_millis() as i64) {
            continue;
        }
        if let Err(e) = refresh_one(st, &c) {
            tracing::warn!("subscription {}/{}: {e:#}", c.owner, c.slug);
            // try again at the next period, not every minute
            let _ = st.update_meta(&c, |m| m.fetched = Some(store::now_ms()));
        }
    }
}
