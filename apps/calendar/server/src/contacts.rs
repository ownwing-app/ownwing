//! Birthdays from Contacts (`tools/agent/design/workspace.md` § 5): Calendar asks the Contacts server, on
//! the stack's network, for the birthdays of a person's contacts (`GET /internal/birthdays`, with the
//! key to Contacts' internal routes, `/run/service/contacts`; Contacts refuses anyone without it).
//! Calendar never reads another app's files. The answer is kept a minute; no Contacts (not in the
//! stack, not answering) is no birthdays.
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::NaiveDate;

use crate::api::Birthdays;
use crate::store::Who;

pub struct ContactsBirthdays {
    base: String,
    key: stack::ServiceKey,
    cache: Mutex<HashMap<String, (Instant, Vec<(String, NaiveDate)>)>>,
}

impl ContactsBirthdays {
    pub fn new(base: &str, key: stack::ServiceKey) -> Self {
        ContactsBirthdays { base: base.trim_end_matches('/').to_string(), key, cache: Mutex::new(HashMap::new()) }
    }

    fn fetch(&self, who: &Who) -> Option<Vec<(String, NaiveDate)>> {
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(3))).http_status_as_error(false).build().into();
        let enc = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
        let url = format!("{}/internal/birthdays?sub={}&username={}", self.base, enc(&who.sub), enc(&who.username));
        let mut req = agent.get(&url);
        if let Some((name, value)) = self.key.header() {
            req = req.header(name, value);
        }
        let mut r = req.call().ok()?;
        if r.status() != 200 {
            tracing::warn!("Contacts' birthdays: {}", r.status());
            return None;
        }
        let v: serde_json::Value = r.body_mut().read_json().ok()?;
        Some(v["birthdays"].as_array()?.iter().filter_map(|b| Some((b["name"].as_str()?.to_string(), parse(b["date"].as_str()?)?))).collect())
    }
}

/// `1990-05-17`, or `--05-17` (no year: 1604, as iOS writes it).
fn parse(d: &str) -> Option<NaiveDate> {
    match d.strip_prefix("--") {
        Some(r) => NaiveDate::parse_from_str(&format!("1604-{r}"), "%Y-%m-%d").ok(),
        None => NaiveDate::parse_from_str(d, "%Y-%m-%d").ok(),
    }
}

impl Birthdays for ContactsBirthdays {
    fn birthdays(&self, who: &Who) -> Vec<(String, NaiveDate)> {
        if self.base.is_empty() {
            return vec![];
        }
        if let Some((at, v)) = self.cache.lock().unwrap().get(&who.sub)
            && at.elapsed() < Duration::from_secs(60)
        {
            return v.clone();
        }
        // not answering: nothing for half a minute, then ask again
        let got = self.fetch(who);
        let (v, keep) = match got {
            Some(v) => (v, Duration::ZERO),
            None => (vec![], Duration::from_secs(30)),
        };
        self.cache.lock().unwrap().insert(who.sub.clone(), (Instant::now() - keep, v.clone()));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_with_and_without_a_year() {
        assert_eq!(parse("1990-05-17"), NaiveDate::from_ymd_opt(1990, 5, 17));
        assert_eq!(parse("--09-02"), NaiveDate::from_ymd_opt(1604, 9, 2));
        assert_eq!(parse("nope"), None);
    }
}
