//! What happened at OwnWing ID (ADR 0006): sign-ins (also refused ones), apps signed in to, setup
//! links, and every admin change. One append-only JSON line per event in `data/audit-YYYY-MM.jsonl`
//! (mode 600). Admins read everything; each person reads their own.
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::env::now_ms;

pub struct Audit {
    dir: PathBuf,
    lock: Mutex<()>,
}

/// (year, month) of a Unix time in ms, UTC (Howard Hinnant's civil_from_days).
fn year_month(ms: u64) -> (i64, u32) {
    let z = (ms / 86_400_000) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m)
}

/// One event. `actor` did it (None: someone not signed in), to `subject` (None: themselves).
pub struct Entry<'a> {
    pub event: &'a str,
    pub actor: Option<&'a str>,
    pub subject: Option<&'a str>,
    pub ip: Option<&'a str>,
    pub detail: Value,
}

impl Audit {
    pub fn new(dir: &str) -> Self {
        Audit { dir: PathBuf::from(dir), lock: Mutex::new(()) }
    }

    fn file_for(&self, ms: u64) -> PathBuf {
        let (y, m) = year_month(ms);
        self.dir.join(format!("audit-{y:04}-{m:02}.jsonl"))
    }

    pub fn log(&self, e: Entry) {
        let at = now_ms();
        let mut line = json!({ "at": at, "event": e.event });
        if let Some(a) = e.actor {
            line["actor"] = json!(a);
        }
        if let Some(s) = e.subject {
            line["subject"] = json!(s);
        }
        if let Some(ip) = e.ip {
            line["ip"] = json!(ip);
        }
        if !e.detail.is_null() {
            line["detail"] = e.detail;
        }
        let _g = self.lock.lock().unwrap();
        let res = (|| -> std::io::Result<()> {
            use std::os::unix::fs::OpenOptionsExt;
            std::fs::create_dir_all(&self.dir)?;
            let mut f = std::fs::OpenOptions::new().append(true).create(true).mode(0o600).open(self.file_for(at))?;
            writeln!(f, "{line}")
        })();
        if let Err(err) = res {
            tracing::warn!("audit: could not write: {err}");
        }
    }

    /// Newest first: everything, or only what `sub` did or had done to them; before `before` (ms).
    pub fn recent(&self, sub: Option<&str>, before: Option<u64>, limit: usize) -> Vec<Value> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("audit-") && n.ends_with(".jsonl"))).collect())
            .unwrap_or_default();
        files.sort();
        let mut out = vec![];
        for f in files.iter().rev() {
            let Ok(file) = std::fs::File::open(f) else { continue };
            let lines: Vec<Value> = std::io::BufReader::new(file).lines().map_while(Result::ok).filter_map(|l| serde_json::from_str(&l).ok()).collect();
            for v in lines.into_iter().rev() {
                if before.is_some_and(|b| v["at"].as_u64().unwrap_or(0) >= b) {
                    continue;
                }
                if let Some(s) = sub
                    && v["actor"].as_str() != Some(s)
                    && v["subject"].as_str() != Some(s)
                {
                    continue;
                }
                out.push(v);
                if out.len() >= limit {
                    return out;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months() {
        assert_eq!(year_month(0), (1970, 1));
        assert_eq!(year_month(1_795_564_800_000), (2026, 11));
        assert_eq!(year_month(1_798_761_599_000), (2026, 12));
        assert_eq!(year_month(1_798_761_600_000), (2027, 1));
        assert_eq!(year_month(951_782_400_000), (2000, 2)); // 2000-02-29
    }

    #[test]
    fn log_and_read_back() {
        let dir = std::env::temp_dir().join(format!("hid-audit-{}", now_ms()));
        let a = Audit::new(dir.to_str().unwrap());
        a.log(Entry { event: "signin.passcode", actor: Some("owner"), subject: None, ip: Some("10.0.0.2"), detail: Value::Null });
        a.log(Entry { event: "admin.create", actor: Some("owner"), subject: Some("u_abcdefgh23"), ip: None, detail: json!({ "username": "sam" }) });
        a.log(Entry { event: "signin.passcode", actor: Some("u_abcdefgh23"), subject: None, ip: None, detail: Value::Null });
        a.log(Entry { event: "signin.failed", actor: None, subject: None, ip: Some("10.0.0.9"), detail: json!({ "username": "x" }) });
        let all = a.recent(None, None, 10);
        assert_eq!(all.len(), 4);
        assert_eq!(all[0]["event"], "signin.failed", "newest first");
        let sam = a.recent(Some("u_abcdefgh23"), None, 10);
        assert_eq!(sam.len(), 2);
        assert_eq!(a.recent(None, None, 2).len(), 2);
        let mode = std::fs::metadata(a.file_for(now_ms())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(mode.permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(dir);
    }
}
