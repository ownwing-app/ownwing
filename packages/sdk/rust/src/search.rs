//! Search: show up in OwnWing ID's Home search (packages/contracts/workspace/README.md § Search;
//! docs/extensions.md). OwnWing ID asks `GET <path>?q=<text>&limit=<1..50>` as the person, with their own
//! session of your app; you answer `{app, items}`.
//!
//! The TypeScript twin is `@ownwing/sdk/search`: same clamping, same ranking order. Keep them identical:
//! change one, change the other and both test files.
//!
//! ```
//! use ownwing::search::{answer, rank, SearchHit, SearchQuery};
//! let q = SearchQuery::from_query("q=tax&limit=5");
//! let notes = vec![("Tax return", "n1"), ("Groceries", "n2")];
//! let hits = rank(notes, &q.q, |n| vec![n.0.to_string()]).into_iter().map(|(title, id)| SearchHit {
//!     id: id.into(), title: title.into(), subtitle: None, kind: "note".into(), url: format!("/n/{id}"), date: None, thumb: None,
//! });
//! let body = answer("notes", hits.collect(), q.limit); // serialize it with serde_json
//! assert_eq!(body.items.len(), 1);
//! ```
use serde::{Deserialize, Serialize};

pub const DEFAULT_LIMIT: usize = 20;
pub const MAX_LIMIT: usize = 50;
pub const MAX_QUERY: usize = 200;

/// One hit. `url` and `thumb` are paths on your app's own address; `date` is milliseconds since 1970.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    /// one short word: `note`, `link`, `pdf`…
    pub kind: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchAnswer {
    pub app: String,
    pub items: Vec<SearchHit>,
}

/// The query of a search request.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchQuery {
    pub q: String,
    pub limit: usize,
}

impl SearchQuery {
    /// From a raw query string (`q=…&limit=…`, with or without the leading `?`; a whole URL's query is found too):
    /// `q` trimmed and cut to 200 characters, `limit` clamped to 1..50 (default 20).
    pub fn from_query(query: &str) -> SearchQuery {
        let query = query.split_once('?').map_or(query, |(_, rest)| rest);
        let query = query.split('#').next().unwrap_or("");
        let (mut q, mut limit) = (String::new(), None);
        for pair in query.split('&') {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            match decode(k).as_str() {
                "q" if q.is_empty() => q = decode(v),
                "limit" if limit.is_none() => limit = Some(decode(v)),
                _ => {}
            }
        }
        Self::new(&q, limit.as_deref())
    }

    /// From an already parsed `q` and `limit`.
    pub fn new(q: &str, limit: Option<&str>) -> SearchQuery {
        let q: String = q.trim().chars().take(MAX_QUERY).collect();
        let raw = limit
            .map(str::trim)
            .filter(|l| {
                let digits = l.strip_prefix(['+', '-']).unwrap_or(l);
                !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
            })
            .map(|l| l.parse::<i64>().unwrap_or(if l.starts_with('-') { 1 } else { MAX_LIMIT as i64 }))
            .unwrap_or(DEFAULT_LIMIT as i64);
        SearchQuery { q: q.trim().to_string(), limit: raw.clamp(1, MAX_LIMIT as i64) as usize }
    }
}

/// Percent- and plus-decoding of a query component (invalid UTF-8 becomes U+FFFD).
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() => {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap_or(b'?'));
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn is_path(v: &str) -> bool {
    v.starts_with('/') && !v.starts_with("//")
}

/// The answer: malformed hits dropped (no id, title, kind or path `url`; a bad optional field is left out),
/// cut to `limit`, in order.
pub fn answer(app: &str, hits: Vec<SearchHit>, limit: usize) -> SearchAnswer {
    let max = limit.clamp(1, MAX_LIMIT);
    let items = hits
        .into_iter()
        .filter(|h| !h.id.is_empty() && !h.title.is_empty() && !h.kind.is_empty() && is_path(&h.url))
        .take(max)
        .map(|mut h| {
            h.subtitle = h.subtitle.filter(|s| !s.is_empty());
            h.thumb = h.thumb.filter(|t| is_path(t));
            h
        })
        .collect();
    SearchAnswer { app: app.to_string(), items }
}

/// Lower case, accents removed (`Café` and `cafe` match). Covers Latin letters with a combining accent
/// (what Unicode NFD splits); letters like `ø`, `ł`, `ß` stay as they are, as in the TypeScript twin.
pub fn fold(s: &str) -> String {
    const BASES: &[(char, &str)] = &[
        ('a', "àáâãäåāăąǎǟǡǻȁȃȧ"), ('c', "çćĉċč"), ('d', "ď"), ('e', "èéêëēĕėęěȅȇȩ"), ('g', "ĝğġģǧǵ"), ('h', "ĥȟ"),
        ('i', "ìíîïĩīĭįǐȉȋ"), ('j', "ĵǰ"), ('k', "ķǩ"), ('l', "ĺļľ"), ('n', "ñńņňǹ"), ('o', "òóôõöōŏőǒǫȍȏȫȭȯȱ"),
        ('r', "ŕŗřȑȓ"), ('s', "śŝşšș"), ('t', "ţťț"), ('u', "ùúûüũūŭůűųǔǖǘǚǜȕȗ"), ('w', "ŵ"), ('y', "ýÿŷȳ"), ('z', "źżž"),
    ];
    s.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| BASES.iter().find(|(_, set)| set.contains(c)).map_or(c, |(base, _)| *base))
        .collect()
}

/// Items matching `q`, best first. `fields` gives an item's texts; the first is the title: a title starting
/// with the query comes first, then one with a word starting with it, then one containing it, then a match
/// in any other field. Accent- and case-insensitive; stable (ties keep their order); an empty query matches nothing.
pub fn rank<T>(items: Vec<T>, q: &str, fields: impl Fn(&T) -> Vec<String>) -> Vec<T> {
    let needle = fold(q.trim());
    if needle.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(u8, T)> = Vec::new();
    for item in items {
        let texts: Vec<String> = fields(&item).iter().map(|t| fold(t)).collect();
        let title = texts.first().map(String::as_str).unwrap_or("");
        let tier = if title.starts_with(&needle) {
            Some(0)
        } else if title.contains(&needle) {
            let word_start = title.match_indices(&needle).any(|(at, _)| title[..at].chars().next_back().is_none_or(|p| !p.is_alphanumeric()));
            Some(if word_start { 1 } else { 2 })
        } else if texts.iter().skip(1).any(|t| t.contains(&needle)) {
            Some(3)
        } else {
            None
        };
        if let Some(t) = tier {
            scored.push((t, item));
        }
    }
    scored.sort_by_key(|(t, _)| *t); // a stable sort
    scored.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(id: &str) -> SearchHit {
        SearchHit { id: id.into(), title: "A".into(), subtitle: None, kind: "note".into(), url: format!("/n/{id}"), date: None, thumb: None }
    }

    #[test]
    fn query_trims_defaults_and_clamps() {
        assert_eq!(SearchQuery::from_query("q=%20cafe%20&limit=5"), SearchQuery { q: "cafe".into(), limit: 5 });
        assert_eq!(SearchQuery::from_query("/api/search?q=a+b"), SearchQuery { q: "a b".into(), limit: 20 });
        assert_eq!(SearchQuery::from_query("q=a&limit=999").limit, 50);
        assert_eq!(SearchQuery::from_query("q=a&limit=0").limit, 1);
        assert_eq!(SearchQuery::from_query("q=a&limit=-4").limit, 1);
        assert_eq!(SearchQuery::from_query("q=a&limit=abc").limit, 20);
        assert_eq!(SearchQuery::from_query(""), SearchQuery { q: String::new(), limit: 20 });
        assert_eq!(SearchQuery::from_query(&format!("q={}", "%C3%A9".repeat(300))).q, "é".repeat(200));
    }

    #[test]
    fn answer_drops_malformed_and_cuts() {
        let mut bad = hit("x");
        bad.url = "https://evil".into();
        let mut protocol_relative = hit("y");
        protocol_relative.url = "//evil".into();
        let mut empty = hit("");
        empty.id.clear();
        let a = answer("notes", vec![hit("1"), bad, protocol_relative, empty, hit("2"), hit("3")], 2);
        assert_eq!(a.items.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(), ["1", "2"]);
        let mut odd = hit("4");
        odd.thumb = Some("http://x".into());
        odd.subtitle = Some(String::new());
        let a = answer("notes", vec![odd], 20);
        assert_eq!(a.items[0].thumb, None);
        assert_eq!(a.items[0].subtitle, None);
        assert_eq!(serde_json::to_value(&a).unwrap(), serde_json::json!({"app":"notes","items":[{"id":"4","title":"A","kind":"note","url":"/n/4"}]}));
    }

    #[test]
    fn rank_orders_like_the_typescript_twin() {
        let items = vec![("Tax return", "documents"), ("Notes on cafe", ""), ("Café Paris", ""), ("Unrelated", "a café inside"), ("Scafell", ""), ("Cafeteria menu", "")];
        let titles = |q: &str| rank(items.clone(), q, |i| vec![i.0.into(), i.1.into()]).into_iter().map(|i| i.0).collect::<Vec<_>>();
        assert_eq!(titles("CAFE"), ["Café Paris", "Cafeteria menu", "Notes on cafe", "Scafell", "Unrelated"]);
        assert_eq!(titles("  "), Vec::<&str>::new());
    }
}
