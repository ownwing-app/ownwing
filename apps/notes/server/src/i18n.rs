//! OwnWing's languages for a Rust server's own pages: the same flat JSON catalogs
//! (`<catalog>/<code>.json`, written by `tools/scripts/i18n/i18n build`) and ICU messages as
//! `@ownwing/sdk/i18n`, with the English in the code. The ownwing-i18n skill is the guide.
//!
//! ```
//! use ownwing::i18n::{Messages, accept_language};
//! let mut m = Messages::default();
//! m.add("fr", r#"{"pomodoro.count": "{n, plural, one {# tour} other {# tours}}"}"#).unwrap();
//! // the OwnWing `locale` claim when they chose a language, else the browser's languages, else English
//! let code = m.negotiate(Some("fr-CA"), &accept_language("de;q=0.5"));
//! let tr = m.translator(code);
//! assert_eq!(tr.t("pomodoro.count", "{n, plural, one {# round} other {# rounds}}", &[("n", 2.into())]), "2 tours");
//! assert_eq!(tr.dir, "ltr");
//! ```
//!
//! Numbers are written as plain digits: format them first (as text) when grouping matters. Plural
//! forms follow CLDR for whole numbers (tested against Node's `Intl.PluralRules`); a fraction
//! takes "other".
use std::collections::HashMap;
use std::path::Path;

// <locales> written by tools/scripts/i18n/i18n build from tools/i18n/locales.json: code, BCP 47, native name, direction, fallback, aliases
const TABLE: [(&str, &str, &str, &str, &str, &str); 54] = [
    ("en", "en", "English", "ltr", "", "en-us"),
    ("ar", "ar", "العربية", "rtl", "en", ""),
    ("ast", "ast", "Asturianu", "ltr", "en", ""),
    ("be", "be", "Беларуская", "ltr", "en", ""),
    ("bg", "bg", "Български", "ltr", "en", ""),
    ("ca", "ca", "Català", "ltr", "en", ""),
    ("cs", "cs", "Čeština", "ltr", "en", ""),
    ("da", "da", "Dansk", "ltr", "en", ""),
    ("de", "de", "Deutsch (Du)", "ltr", "en", ""),
    ("de_DE", "de-DE", "Deutsch (Sie)", "ltr", "de", ""),
    ("el", "el", "Ελληνικά", "ltr", "en", ""),
    ("en_GB", "en-GB", "English (UK)", "ltr", "en", "en-au en-nz en-ie en-za en-in"),
    ("es", "es", "Español", "ltr", "en", ""),
    ("es_MX", "es-MX", "Español (México)", "ltr", "es", "es-419 es-us es-ar es-co es-cl es-pe es-ve"),
    ("et_EE", "et-EE", "Eesti", "ltr", "en", "et"),
    ("eu", "eu", "Euskara", "ltr", "en", ""),
    ("fa", "fa", "فارسی", "rtl", "en", ""),
    ("fi", "fi", "Suomi", "ltr", "en", ""),
    ("fr", "fr", "Français", "ltr", "en", ""),
    ("ga", "ga", "Gaeilge", "ltr", "en", ""),
    ("gl", "gl", "Galego", "ltr", "en", ""),
    ("hr", "hr", "Hrvatski", "ltr", "en", ""),
    ("hu", "hu", "Magyar", "ltr", "en", ""),
    ("id", "id", "Bahasa Indonesia", "ltr", "en", "in"),
    ("is", "is", "Íslenska", "ltr", "en", ""),
    ("it", "it", "Italiano", "ltr", "en", ""),
    ("ja", "ja", "日本語", "ltr", "en", ""),
    ("ka", "ka", "ქართული", "ltr", "en", ""),
    ("ko", "ko", "한국어", "ltr", "en", ""),
    ("lo", "lo", "ລາວ", "ltr", "en", ""),
    ("lt_LT", "lt-LT", "Lietuvių", "ltr", "en", "lt"),
    ("mk", "mk", "Македонски", "ltr", "en", ""),
    ("mn", "mn", "Монгол", "ltr", "en", ""),
    ("nb", "nb", "Norsk bokmål", "ltr", "en", "no nn"),
    ("nl", "nl", "Nederlands", "ltr", "en", ""),
    ("pl", "pl", "Polski", "ltr", "en", ""),
    ("pt_BR", "pt-BR", "Português (Brasil)", "ltr", "en", "pt"),
    ("pt_PT", "pt-PT", "Português (Portugal)", "ltr", "pt_BR", "pt-ao pt-mz"),
    ("ro", "ro", "Română", "ltr", "en", ""),
    ("ru", "ru", "Русский", "ltr", "en", ""),
    ("sk", "sk", "Slovenčina", "ltr", "en", ""),
    ("sl", "sl", "Slovenščina", "ltr", "en", ""),
    ("sr", "sr", "Српски", "ltr", "en", ""),
    ("sv", "sv", "Svenska", "ltr", "en", ""),
    ("sw", "sw", "Kiswahili", "ltr", "en", ""),
    ("th", "th", "ไทย", "ltr", "en", ""),
    ("tr", "tr", "Türkçe", "ltr", "en", ""),
    ("ug", "ug", "ئۇيغۇرچە", "rtl", "en", ""),
    ("uk", "uk", "Українська", "ltr", "en", ""),
    ("uz", "uz", "Oʻzbekcha", "ltr", "en", ""),
    ("vi", "vi", "Tiếng Việt", "ltr", "en", ""),
    ("zh_CN", "zh-Hans-CN", "简体中文", "ltr", "en", "zh-cn zh-sg zh-hans zh"),
    ("zh_HK", "zh-Hant-HK", "繁體中文（香港）", "ltr", "zh_TW", "zh-hk zh-mo"),
    ("zh_TW", "zh-Hant-TW", "繁體中文（台灣）", "ltr", "en", "zh-tw zh-hant"),
];
// </locales>

/// One language OwnWing knows (tools/i18n/locales.json); an app speaks the ones it has a catalog for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Locale {
    /// Nextcloud's code: `zh_CN`, the catalog's file name
    pub code: &'static str,
    /// for `<html lang>` and the wire: `zh-Hans-CN`
    pub bcp47: &'static str,
    /// its own name: `简体中文`
    pub name: &'static str,
    /// "ltr" or "rtl"
    pub dir: &'static str,
}

/// Every language, English first.
pub fn locales() -> impl Iterator<Item = Locale> {
    TABLE.iter().map(|&(code, bcp47, name, dir, _, _)| Locale { code, bcp47, name, dir })
}

/// A language by its code; English for anything unknown.
pub fn locale(code: &str) -> Locale {
    locales().find(|l| l.code == code).unwrap_or_else(|| locales().next().expect("English"))
}

/// The supported language a BCP 47 tag (or a code) picks: `de-AT` → `de`, `zh-Hant` → `zh_TW`,
/// `pt` → `pt_BR`, `de-DE` → `de_DE` (formal German, as Nextcloud does).
pub fn match_locale(tag: &str) -> Option<&'static str> {
    let lower = tag.trim().replace('_', "-").to_ascii_lowercase();
    let mut t = lower.as_str();
    for cut in ["-u-", "-t-", "-x-"] {
        if let Some(i) = t.find(cut) {
            t = &t[..i];
        }
    }
    if t.starts_with("x-") {
        return None;
    }
    loop {
        if t.is_empty() {
            return None;
        }
        for &(code, bcp47, _, _, _, aliases) in TABLE.iter() {
            let hit = code.replace('_', "-").eq_ignore_ascii_case(t) || bcp47.eq_ignore_ascii_case(t) || aliases.split(' ').any(|a| a == t);
            if hit {
                return Some(code);
            }
        }
        t = &t[..t.rfind('-')?];
    }
}

/// An Accept-Language header's tags, most wanted first.
pub fn accept_language(header: &str) -> Vec<String> {
    let mut tags: Vec<(String, f32, usize)> = header
        .split(',')
        .enumerate()
        .filter_map(|(i, part)| {
            let mut it = part.trim().split(';');
            let tag = it.next()?.trim();
            let q = it.map(str::trim).find_map(|p| p.strip_prefix("q=")).and_then(|q| q.parse().ok()).unwrap_or(1.0);
            (!tag.is_empty() && tag != "*" && q > 0.0).then(|| (tag.to_string(), q, i))
        })
        .collect();
    tags.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.2.cmp(&b.2)));
    tags.into_iter().map(|t| t.0).collect()
}

/// A value for a placeholder.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Text(String),
    Num(f64),
}
impl From<&str> for Arg {
    fn from(s: &str) -> Self {
        Arg::Text(s.into())
    }
}
impl From<String> for Arg {
    fn from(s: String) -> Self {
        Arg::Text(s)
    }
}
macro_rules! num_arg {
    ($($t:ty),*) => { $(impl From<$t> for Arg { fn from(n: $t) -> Self { Arg::Num(n as f64) } })* };
}
num_arg!(i32, i64, u32, u64, usize, f64);

/// Every language's catalog of one app.
#[derive(Default, Debug)]
pub struct Messages {
    by_code: HashMap<String, HashMap<String, String>>,
}

impl Messages {
    /// Every `<code>.json` in the app's catalog folder (en.json is the English, already in the code).
    pub fn load(dir: &Path) -> std::io::Result<Self> {
        let mut m = Self::default();
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            let Some(code) = path.file_stem().and_then(|s| s.to_str()).filter(|c| *c != "en" && path.extension().is_some_and(|e| e == "json")) else { continue };
            if locales().any(|l| l.code == code) {
                m.add(code, &std::fs::read_to_string(&path)?).map_err(std::io::Error::other)?;
            }
        }
        Ok(m)
    }

    /// One language's catalog, as JSON (id → message).
    pub fn add(&mut self, code: &str, json: &str) -> Result<(), String> {
        let map: HashMap<String, String> = serde_json::from_str(json).map_err(|e| format!("{code}.json: {e}"))?;
        self.by_code.insert(code.to_string(), map);
        Ok(())
    }

    /// A language, else the one it falls back to (`de_DE` → `de`), else English: the first this app speaks.
    fn nearest(&self, code: &'static str) -> &'static str {
        let mut c = code;
        while c != "en" {
            if self.by_code.contains_key(c) {
                return c;
            }
            c = TABLE.iter().find(|l| l.0 == c).map_or("en", |l| if l.4.is_empty() { "en" } else { l.4 });
        }
        "en"
    }

    /// The language to answer in, among those this app has a catalog for. `chosen`: the person's own (the
    /// `locale` claim): that one, or English when the app doesn't speak it, never a third. None
    /// chosen (Automatic): the first of the browser's or phone's tags the app speaks, else English.
    pub fn negotiate(&self, chosen: Option<&str>, asked: &[String]) -> &'static str {
        if let Some(own) = chosen.and_then(match_locale) {
            return self.nearest(own);
        }
        for code in asked.iter().filter_map(|t| match_locale(t)) {
            let near = self.nearest(code);
            if near != "en" || code.starts_with("en") {
                return near;
            }
        }
        "en"
    }

    pub fn translator(&self, code: &str) -> Translator<'_> {
        let l = locale(code);
        Translator { code: l.code, lang: l.bcp47, dir: l.dir, catalog: self.by_code.get(l.code) }
    }
}

/// One language, ready to word a page.
pub struct Translator<'a> {
    pub code: &'static str,
    /// for `<html lang>`
    pub lang: &'static str,
    /// for `<html dir>`: "ltr" or "rtl"
    pub dir: &'static str,
    catalog: Option<&'a HashMap<String, String>>,
}

impl Translator<'_> {
    /// The message for `id` in this language, else the English given here, placeholders filled.
    pub fn t(&self, id: &str, english: &str, args: &[(&str, Arg)]) -> String {
        let isolate = self.dir == "rtl";
        if let Some(own) = self.catalog.and_then(|c| c.get(id)) {
            if let Ok(s) = format(own, args, self.code, isolate) {
                return s;
            }
        }
        format(english, args, self.code, isolate).unwrap_or_else(|_| english.to_string())
    }
}

// ───── ICU MessageFormat (the same subset and quoting as packages/sdk/typescript/src/i18n.ts)

#[derive(Debug)]
enum Node {
    Text(String),
    Arg(String),
    Plural { name: String, ordinal: bool, offset: f64, opts: Vec<(String, Vec<Node>)> },
    Select { name: String, opts: Vec<(String, Vec<Node>)> },
    Hash,
}

struct Parser<'a> {
    s: &'a [char],
    i: usize,
}

impl Parser<'_> {
    fn fail<T>(&self, why: &str) -> Result<T, String> {
        Err(format!("{why} at {}", self.i))
    }
    fn peek(&self, k: usize) -> Option<char> {
        self.s.get(self.i + k).copied()
    }
    fn ws(&mut self) {
        while self.peek(0).is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }
    fn word(&mut self) -> Result<String, String> {
        let start = self.i;
        while self.peek(0).is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-') {
            self.i += 1;
        }
        if start == self.i {
            return self.fail("a name expected");
        }
        Ok(self.s[start..self.i].iter().collect())
    }
    fn expect(&mut self, c: char) -> Result<(), String> {
        if self.peek(0) != Some(c) {
            return self.fail(&format!("\"{c}\" expected"));
        }
        self.i += 1;
        Ok(())
    }

    fn message(&mut self, in_plural: bool, nested: bool) -> Result<Vec<Node>, String> {
        let (mut out, mut text) = (Vec::new(), String::new());
        while let Some(c) = self.peek(0) {
            match c {
                '\'' => {
                    let n = self.peek(1);
                    if n == Some('\'') {
                        text.push('\'');
                        self.i += 2;
                    } else if matches!(n, Some('{' | '}' | '|')) || (in_plural && n == Some('#')) {
                        self.i += 1;
                        loop {
                            match self.peek(0) {
                                None => return self.fail("unclosed quote"),
                                Some('\'') if self.peek(1) == Some('\'') => {
                                    text.push('\'');
                                    self.i += 2;
                                }
                                Some('\'') => {
                                    self.i += 1;
                                    break;
                                }
                                Some(x) => {
                                    text.push(x);
                                    self.i += 1;
                                }
                            }
                        }
                    } else {
                        text.push('\'');
                        self.i += 1;
                    }
                }
                '{' => {
                    if !text.is_empty() {
                        out.push(Node::Text(std::mem::take(&mut text)));
                    }
                    self.i += 1;
                    out.push(self.argument(in_plural)?);
                }
                '}' if nested => break,
                '}' => return self.fail("unmatched }"),
                '#' if in_plural => {
                    if !text.is_empty() {
                        out.push(Node::Text(std::mem::take(&mut text)));
                    }
                    out.push(Node::Hash);
                    self.i += 1;
                }
                _ => {
                    text.push(c);
                    self.i += 1;
                }
            }
        }
        if !text.is_empty() {
            out.push(Node::Text(text));
        }
        Ok(out)
    }

    fn argument(&mut self, in_plural: bool) -> Result<Node, String> {
        self.ws();
        let name = self.word()?;
        self.ws();
        if self.peek(0) == Some('}') {
            self.i += 1;
            return Ok(Node::Arg(name));
        }
        self.expect(',')?;
        self.ws();
        let kind = self.word()?;
        self.ws();
        match kind.as_str() {
            "number" | "date" | "time" => {
                while self.peek(0).is_some_and(|c| c != '}') {
                    self.i += 1;
                }
                self.expect('}')?;
                Ok(Node::Arg(name))
            }
            "plural" | "selectordinal" | "select" => {
                self.expect(',')?;
                self.ws();
                let mut offset = 0.0;
                if kind != "select" && self.s[self.i..].starts_with(&['o', 'f', 'f', 's', 'e', 't', ':']) {
                    self.i += 7;
                    self.ws();
                    offset = self.word()?.parse().map_err(|_| "a number expected after offset:")?;
                    self.ws();
                }
                let mut opts: Vec<(String, Vec<Node>)> = Vec::new();
                while self.peek(0).is_some_and(|c| c != '}') {
                    let key = if self.peek(0) == Some('=') {
                        self.i += 1;
                        format!("={}", self.word()?)
                    } else {
                        self.word()?
                    };
                    self.ws();
                    self.expect('{')?;
                    if opts.iter().any(|(k, _)| *k == key) {
                        return self.fail(&format!("\"{key}\" twice"));
                    }
                    let sub = self.message(in_plural || kind != "select", true)?;
                    opts.push((key, sub));
                    self.expect('}')?;
                    self.ws();
                }
                self.expect('}')?;
                if !opts.iter().any(|(k, _)| k == "other") {
                    return self.fail(&format!("{kind} without \"other\""));
                }
                Ok(if kind == "select" { Node::Select { name, opts } } else { Node::Plural { name, ordinal: kind == "selectordinal", offset, opts } })
            }
            _ => self.fail(&format!("unknown type \"{kind}\"")),
        }
    }
}

fn parse(src: &str) -> Result<Vec<Node>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut p = Parser { s: &chars, i: 0 };
    let out = p.message(false, false)?;
    if p.i < chars.len() {
        return p.fail("unmatched }");
    }
    Ok(out)
}

/// Formats one ICU message for a language code; an error when the message is malformed.
pub fn format(message: &str, args: &[(&str, Arg)], code: &str, isolate: bool) -> Result<String, String> {
    let nodes = parse(message)?;
    let mut out = String::new();
    render(&nodes, args, code, isolate, None, &mut out);
    Ok(out)
}

fn num_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 { format!("{}", n as i64) } else { format!("{n}") }
}

fn render(nodes: &[Node], args: &[(&str, Arg)], code: &str, isolate: bool, hash: Option<f64>, out: &mut String) {
    let get = |name: &str| args.iter().find(|(k, _)| *k == name).map(|(_, v)| v);
    for n in nodes {
        match n {
            Node::Text(t) => out.push_str(t),
            Node::Hash => out.push_str(&hash.map_or("#".into(), num_text)),
            Node::Arg(name) => match get(name) {
                None => out.push_str(&format!("{{{name}}}")),
                Some(Arg::Num(v)) => out.push_str(&num_text(*v)),
                Some(Arg::Text(t)) if isolate => out.push_str(&format!("\u{2068}{t}\u{2069}")),
                Some(Arg::Text(t)) => out.push_str(t),
            },
            Node::Select { name, opts } => {
                let v = match get(name) {
                    Some(Arg::Text(t)) => t.clone(),
                    Some(Arg::Num(v)) => num_text(*v),
                    None => String::new(),
                };
                let branch = opts.iter().find(|(k, _)| *k == v).or_else(|| opts.iter().find(|(k, _)| k == "other"));
                if let Some((_, b)) = branch {
                    render(b, args, code, isolate, hash, out);
                }
            }
            Node::Plural { name, ordinal, offset, opts } => {
                let v = match get(name) {
                    Some(Arg::Num(v)) => *v,
                    Some(Arg::Text(t)) => t.parse().unwrap_or(0.0),
                    None => 0.0,
                };
                let k = v - offset;
                let cat = if *ordinal { "other" } else { plural(code, k) };
                let exact = format!("={}", num_text(v));
                let branch = opts.iter().find(|(key, _)| *key == exact).or_else(|| opts.iter().find(|(key, _)| key == cat)).or_else(|| opts.iter().find(|(key, _)| key == "other"));
                if let Some((_, b)) = branch {
                    render(b, args, code, isolate, Some(k), out);
                }
            }
        }
    }
}

/// The CLDR cardinal category of a number in a language (whole numbers; a fraction is "other").
/// Ordinals take "other" here (`selectordinal` still needs its `other` branch anyway).
pub fn plural(code: &str, n: f64) -> &'static str {
    if n.fract() != 0.0 || n < 0.0 {
        return "other";
    }
    let n = n as u64;
    let (m10, m100) = (n % 10, n % 100);
    let million = n != 0 && n % 1_000_000 == 0;
    let lang = code.split('_').next().unwrap_or(code);
    match (lang, code) {
        (_, "pt_PT") => match n {
            1 => "one",
            _ if million => "many",
            _ => "other",
        },
        ("ja" | "ko" | "zh" | "th" | "vi" | "id" | "lo", _) => "other",
        ("fr" | "pt", _) => match n {
            0 | 1 => "one",
            _ if million => "many",
            _ => "other",
        },
        ("es" | "it" | "ca", _) => match n {
            1 => "one",
            _ if million => "many",
            _ => "other",
        },
        ("ar", _) => match (n, m100) {
            (0, _) => "zero",
            (1, _) => "one",
            (2, _) => "two",
            (_, 3..=10) => "few",
            (_, 11..=99) => "many",
            _ => "other",
        },
        ("ga", _) => match n {
            1 => "one",
            2 => "two",
            3..=6 => "few",
            7..=10 => "many",
            _ => "other",
        },
        ("ru" | "uk" | "be", _) => match (m10, m100) {
            (1, m) if m != 11 => "one",
            (2..=4, m) if !(12..=14).contains(&m) => "few",
            _ => "many",
        },
        ("pl", _) => match (n, m10, m100) {
            (1, _, _) => "one",
            (_, 2..=4, m) if !(12..=14).contains(&m) => "few",
            _ => "many",
        },
        ("cs" | "sk", _) => match n {
            1 => "one",
            2..=4 => "few",
            _ => "other",
        },
        ("hr" | "sr", _) => match (m10, m100) {
            (1, m) if m != 11 => "one",
            (2..=4, m) if !(12..=14).contains(&m) => "few",
            _ => "other",
        },
        ("sl", _) => match m100 {
            1 => "one",
            2 => "two",
            3 | 4 => "few",
            _ => "other",
        },
        ("lt", _) => match (m10, m100) {
            (_, 11..=19) => "other",
            (1, _) => "one",
            (2..=9, _) => "few",
            _ => "other",
        },
        ("ro", _) => match (n, m100) {
            (1, _) => "one",
            (0, _) | (_, 1..=19) => "few",
            _ => "other",
        },
        ("is" | "mk", _) => match (m10, m100) {
            (1, m) if m != 11 => "one",
            _ => "other",
        },
        ("fa", _) => match n {
            0 | 1 => "one",
            _ => "other",
        },
        _ => match n {
            1 => "one",
            _ => "other",
        },
    }
}

/// Whether a message is valid ICU (the pipeline checks this too).
pub fn is_valid(message: &str) -> bool {
    parse(message).is_ok()
}

/// Every language's catalog in a folder, or nothing when it isn't there (English everywhere).
pub fn load_or_empty(dir: &Path) -> Messages {
    Messages::load(dir).unwrap_or_default()
}
