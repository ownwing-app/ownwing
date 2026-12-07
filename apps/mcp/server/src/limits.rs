//! The limits (tools/agent/design/mcp.md § 6): text per result, one call's arguments, calls per minute.
use serde_json::{Map, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Cuts every text of a result (`content[].text`, `contents[].text`) so all of them together stay
/// within `max` bytes, on a character boundary, and says so at the end of the last one kept. A
/// structured result over the limit is dropped (its text is what an agent reads). Returns whether
/// anything was cut.
pub fn truncate(v: &mut Value, max: usize) -> bool {
    let mut left = max;
    let mut cut = false;
    for key in ["content", "contents"] {
        if let Some(Value::Array(items)) = v.get_mut(key) {
            for item in items {
                let obj = item.as_object_mut();
                if let Some(obj) = obj {
                    cut |= clip(obj, &mut left, max);
                    // an embedded resource's text
                    if let Some(Value::Object(r)) = obj.get_mut("resource") {
                        cut |= clip(r, &mut left, max);
                    }
                }
            }
        }
    }
    if v.get("structuredContent").is_some_and(|s| s.to_string().len() > max) {
        v.as_object_mut().map(|o| o.remove("structuredContent"));
        cut = true;
    }
    cut
}

fn clip(obj: &mut Map<String, Value>, left: &mut usize, max: usize) -> bool {
    let Some(Value::String(t)) = obj.get_mut("text") else { return false };
    if t.len() <= *left {
        *left -= t.len();
        return false;
    }
    let mut end = *left;
    while !t.is_char_boundary(end) {
        end -= 1;
    }
    t.truncate(end);
    t.push_str(&format!("\n\n[OwnWing cut this at {} KB; ask for a smaller range or a narrower search.]", max / 1024));
    *left = 0;
    true
}

/// How many bytes an arguments object takes on the wire.
pub fn size_of(args: &Option<Map<String, Value>>) -> usize {
    args.as_ref().map(|a| serde_json::to_vec(a).map(|b| b.len()).unwrap_or(0)).unwrap_or(0)
}

/// Calls per minute and agent, a sliding window.
pub struct Rate {
    per_minute: usize,
    seen: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl Rate {
    pub fn new(per_minute: usize) -> Self {
        Rate { per_minute, seen: Mutex::new(HashMap::new()) }
    }
    /// `Ok` and counts the call, or the seconds until a call would pass.
    pub fn take(&self, agent: &str) -> Result<(), u64> {
        let now = Instant::now();
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        let q = seen.entry(agent.to_string()).or_default();
        while q.front().is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(60)) {
            q.pop_front();
        }
        if self.per_minute > 0 && q.len() >= self.per_minute {
            let wait = q.front().map(|t| 60 - now.duration_since(*t).as_secs().min(59)).unwrap_or(1);
            return Err(wait);
        }
        q.push_back(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn truncates_text_across_blocks() {
        let mut v = json!({"content": [{"type":"text","text":"é".repeat(100)}, {"type":"text","text":"b".repeat(100)}]});
        assert!(truncate(&mut v, 51));
        let a = v["content"][0]["text"].as_str().unwrap();
        assert!(a.starts_with(&"é".repeat(25)) && !a.starts_with(&"é".repeat(26)) && a.contains("cut this"));
        let b = v["content"][1]["text"].as_str().unwrap();
        assert!(b.starts_with("\n\n[OwnWing cut"), "nothing of the second block is kept: {b}");
    }

    #[test]
    fn small_results_pass_untouched() {
        let mut v = json!({"content": [{"type":"text","text":"ok"}]});
        assert!(!truncate(&mut v, 100));
    }

    #[test]
    fn rate_limit_per_agent() {
        let r = Rate::new(2);
        assert!(r.take("a").is_ok() && r.take("a").is_ok());
        assert!(r.take("a").is_err());
        assert!(r.take("b").is_ok());
    }
}
