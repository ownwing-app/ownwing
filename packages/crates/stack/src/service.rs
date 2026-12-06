//! The keys to the stack's internal routes. Every service that answers `/internal/…` (OwnWing ID's
//! app-password check, Photos' people for Contacts, Contacts' birthdays for Calendar) has a key of
//! its own: `<OWNWING_DATA>/secrets/service/<service>` (made by `./ownwing`, 32 random bytes in hex),
//! mounted read-only at `/run/service/<service>` into that service and into the services that call
//! it, and nowhere else. A caller sends it in [`HEADER`]; the service compares it in constant time.
//! No key (a development server, a file missing): the service refuses every internal call, and a
//! caller sends none.
use std::path::Path;

use http::HeaderMap;

/// The header a caller sends the key in.
pub const HEADER: &str = "x-ownwing-internal-key";
/// Where compose.yaml mounts the keys (one file per service that answers internal routes).
pub const DIR: &str = "/run/service";
/// Anything shorter isn't a key `./ownwing` made.
const MIN_LEN: usize = 32;

#[derive(Clone, Default)]
pub struct ServiceKey(Option<String>);

impl std::fmt::Debug for ServiceKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "ServiceKey(set)" } else { "ServiceKey(none)" })
    }
}

impl ServiceKey {
    /// The key to `service`'s internal routes, from `/run/service/<service>`.
    pub fn load(service: &str) -> Self {
        Self::read(&Path::new(DIR).join(service))
    }

    /// A key from a file (trailing whitespace dropped); unreadable or too short: none.
    pub fn read(path: &Path) -> Self {
        std::fs::read_to_string(path).map(|s| Self::new(&s)).unwrap_or_default()
    }

    /// A key from its text: at least 32 visible ASCII characters, else none.
    pub fn new(secret: &str) -> Self {
        let s = secret.trim();
        ServiceKey((s.len() >= MIN_LEN && s.bytes().all(|b| b.is_ascii_graphic())).then(|| s.to_string()))
    }

    /// No key: every internal call refused, none sent.
    pub fn none() -> Self {
        ServiceKey(None)
    }

    pub fn is_set(&self) -> bool {
        self.0.is_some()
    }

    /// Whether a request carries this key (compared in constant time). Never with no key.
    pub fn accepts(&self, headers: &HeaderMap) -> bool {
        let Some(key) = &self.0 else { return false };
        let Some(sent) = headers.get(HEADER) else { return false };
        same(sent.as_bytes(), key.as_bytes())
    }

    /// What a caller sends: `(HEADER, key)`, or nothing without a key.
    pub fn header(&self) -> Option<(&'static str, &str)> {
        self.0.as_deref().map(|k| (HEADER, k))
    }
}

/// Equal bytes, in a time that depends only on the length (which isn't secret).
fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    std::hint::black_box(a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y))) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use http::HeaderValue;

    const K: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn with(v: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(HEADER, HeaderValue::from_str(v).unwrap());
        h
    }

    #[test]
    fn accepts_only_its_own_key() {
        let key = ServiceKey::new(&format!("{K}\n"));
        assert!(key.is_set());
        assert!(key.accepts(&with(K)));
        assert!(!key.accepts(&with(&K.replace('f', "e"))), "another key");
        assert!(!key.accepts(&with(&K[1..])), "a shorter one");
        assert!(!key.accepts(&HeaderMap::new()), "none sent");
        assert_eq!(key.header(), Some((HEADER, K)));
    }

    #[test]
    fn no_key_refuses_everything_and_sends_nothing() {
        for key in [ServiceKey::none(), ServiceKey::new(""), ServiceKey::new("short"), ServiceKey::new(&format!("{K} {K}")), ServiceKey::read(Path::new("/nonexistent/key"))] {
            assert!(!key.is_set());
            assert!(!key.accepts(&with(K)));
            assert!(!key.accepts(&with("")));
            assert_eq!(key.header(), None);
        }
    }

    #[test]
    fn reads_a_file_and_never_prints_the_key() {
        let f = std::env::temp_dir().join(format!("ownwing-stack-key-{}", std::process::id()));
        std::fs::write(&f, format!("{K}\n")).unwrap();
        let key = ServiceKey::read(&f);
        std::fs::remove_file(&f).ok();
        assert!(key.accepts(&with(K)));
        assert_eq!(format!("{key:?}"), "ServiceKey(set)");
    }
}
