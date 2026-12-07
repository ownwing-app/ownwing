//! Rich text for the `richtext` block (packages/contracts/ui/README.md § 4.10): helpers a server uses to turn
//! HTML or Markdown into the block's own limited format, and the limits the validator holds a literal
//! document to. The result is data (no HTML survives): an allow-list of elements, scripts, styles,
//! event handlers and remote images dropped, links limited to http, https and mailto, CSS reduced to
//! a text colour and alignment. The TypeScript twin is `packages/sdk/typescript/src/ui/richtext.ts` (and
//! `richtext-limits.ts`); `packages/contracts/ui/richtext-vectors.json` holds both to the same output.
//!
//! No regular expressions: every pattern of the twin is written out as a scan over code points, in
//! linear time, and nothing here indexes without a check, so no input panics.
use super::Problem;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

/// Options of the conversions.
#[derive(Default)]
pub struct RichTextOptions<'a> {
    /// A remote image's address in, the path on the extension that serves it out (None: drop the image).
    /// Without it, remote images are dropped.
    pub proxy_image: Option<&'a dyn Fn(&str) -> Option<String>>,
    /// Most nodes in the result (default and ceiling 2000); the rest of the input is dropped.
    pub max_nodes: Option<usize>,
}

// --- limits ---------------------------------------------------------------------------------------------

const NODES: usize = 2000;
const DEPTH: usize = 8;
const BYTES: usize = 200 * 1024;
const IMAGES: usize = 50;
const DATA_IMAGE: usize = 262_144;
const DATA_TOTAL: usize = 1_048_576;

/// The most input looked at, in characters; the rest is dropped.
const MAX_INPUT: usize = 2 * 1024 * 1024;
const MAX_OPEN: usize = 256;
const MAX_TEXT: usize = 100_000;
const MAX_INLINE: usize = 1000;
const MAX_LINK_INNER: usize = 200;
const MAX_ITEMS: usize = 500;
const MAX_ROWS: usize = 200;
const MAX_CELLS: usize = 20;
const MAX_CONTAINERS: usize = DEPTH - 1;
const MAX_EMPHASIS_DEPTH: usize = 6;
const MAX_LINK_SCAN: usize = 2100;

// --- characters -----------------------------------------------------------------------------------------

/// JavaScript's `\s` and `trim()` set.
fn js_ws(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}
fn js_trim(s: &str) -> &str {
    s.trim_matches(js_ws)
}
/// Characters a JavaScript `.` does not match.
fn terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}
fn blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Code points that never reach a text: controls but tab and newline, DEL and C1, the bidirectional
/// overrides and isolates, the byte order mark.
fn stripped(cp: u32) -> bool {
    (cp < 0x20 && cp != 9 && cp != 10) || (0x7f..=0x9f).contains(&cp) || (0x202a..=0x202e).contains(&cp) || (0x2066..=0x2069).contains(&cp) || cp == 0xfeff || cp == 0x200e || cp == 0x200f
}
fn clean(s: &str) -> String {
    s.chars().filter(|&c| !stripped(c as u32)).collect()
}
fn cut(s: &str, n: usize) -> String {
    match s.char_indices().nth(n) {
        Some((b, _)) => s.get(..b).unwrap_or(s).to_string(),
        None => s.to_string(),
    }
}
/// Runs of space, tab and newline become one space.
fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_run = false;
    for c in s.chars() {
        if matches!(c, ' ' | '\t' | '\n') {
            if !in_run {
                out.push(' ');
            }
            in_run = true;
        } else {
            in_run = false;
            out.push(c);
        }
    }
    out
}

fn at(s: &[char], i: usize) -> Option<char> {
    s.get(i).copied()
}
fn sub(s: &[char], a: usize, b: usize) -> &[char] {
    s.get(a..b).unwrap_or(&[])
}
fn tail(s: &[char], a: usize) -> &[char] {
    s.get(a..).unwrap_or(&[])
}
fn find_char(s: &[char], c: char, from: usize) -> Option<usize> {
    s.get(from..)?.iter().position(|&x| x == c).map(|p| p + from)
}
fn starts_at(s: &[char], i: usize, pat: &str) -> bool {
    let mut k = i;
    for p in pat.chars() {
        if at(s, k) != Some(p) {
            return false;
        }
        k += 1;
    }
    true
}
fn find_seq(s: &[char], pat: &str, from: usize) -> Option<usize> {
    let first = pat.chars().next()?;
    let mut i = from;
    while let Some(p) = find_char(s, first, i) {
        if starts_at(s, p, pat) {
            return Some(p);
        }
        i = p + 1;
    }
    None
}
/// The first index at or after `from` where `m` backticks in a row begin.
fn find_ticks(s: &[char], m: usize, from: usize) -> Option<usize> {
    let mut p = from;
    while p < s.len() {
        if at(s, p) == Some('`') {
            let run = run_len(s, p, '`');
            if run >= m {
                return Some(p);
            }
            p += run;
        } else {
            p += 1;
        }
    }
    None
}
fn run_len(s: &[char], i: usize, c: char) -> usize {
    tail(s, i).iter().take_while(|&&x| x == c).count()
}
fn is_ascii_alnum(c: char) -> bool {
    c.is_ascii_alphanumeric()
}
fn is_punct(c: char) -> bool {
    matches!(c, '!'..='/' | ':'..='@' | '['..='`' | '{'..='~')
}

// --- entities -------------------------------------------------------------------------------------------

fn named(name: &str) -> Option<&'static str> {
    Some(match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => "\u{A0}",
        "copy" => "\u{A9}",
        "reg" => "\u{AE}",
        "trade" => "\u{2122}",
        "hellip" => "\u{2026}",
        "mdash" => "\u{2014}",
        "ndash" => "\u{2013}",
        "lsquo" => "\u{2018}",
        "rsquo" => "\u{2019}",
        "ldquo" => "\u{201C}",
        "rdquo" => "\u{201D}",
        "bull" => "\u{2022}",
        "euro" => "\u{20AC}",
        _ => return None,
    })
}

fn decode_chars(s: &[char]) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c != '&' {
            out.push(c);
            i += 1;
            continue;
        }
        // `&` then `#` digits (1 to 7), `#x` hex digits (1 to 6) or 2 to 8 letters, then `;`
        let mut done = false;
        if at(s, i + 1) == Some('#') {
            let hex = matches!(at(s, i + 2), Some('x' | 'X'));
            let from = if hex { i + 3 } else { i + 2 };
            let digits = tail(s, from).iter().take_while(|c| if hex { c.is_ascii_hexdigit() } else { c.is_ascii_digit() }).count();
            let max = if hex { 6 } else { 7 };
            if (1..=max).contains(&digits) && at(s, from + digits) == Some(';') {
                let text: String = sub(s, from, from + digits).iter().collect();
                let cp = u32::from_str_radix(&text, if hex { 16 } else { 10 }).unwrap_or(u32::MAX);
                if cp <= 0x10ffff && !(0xd800..=0xdfff).contains(&cp) && !stripped(cp) && cp != 0 {
                    if let Some(ch) = char::from_u32(cp) {
                        out.push(ch);
                    }
                }
                i = from + digits + 1;
                done = true;
            }
        } else {
            let letters = tail(s, i + 1).iter().take_while(|c| c.is_ascii_alphabetic()).count();
            if (2..=8).contains(&letters) && at(s, i + 1 + letters) == Some(';') {
                let name: String = sub(s, i + 1, i + 1 + letters).iter().collect();
                if let Some(r) = named(&name) {
                    out.push_str(r);
                } else {
                    out.extend(sub(s, i, i + letters + 2));
                }
                i += letters + 2;
                done = true;
            }
        }
        if !done {
            out.push('&');
            i += 1;
        }
    }
    out
}

/// `&amp;` and friends (a short list), `&#65;` and `&#x41;`; anything else stays as written.
pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    decode_chars(&chars)
}

// --- the checks every link, image and colour goes through -----------------------------------------------

/// The address of a link, or None when it isn't an `http:`, `https:` or `mailto:` one (whitespace and
/// control characters, which browsers ignore inside a scheme, are removed first).
pub fn safe_href(raw: &str) -> Option<String> {
    let h: Vec<char> = raw.chars().filter(|&c| {
        let cp = c as u32;
        cp > 0x20 && !(0x7f..=0x9f).contains(&cp) && !stripped(cp)
    }).collect();
    let (scheme, plen) = if ci_starts(&h, 0, "https:") {
        ("https", 6)
    } else if ci_starts(&h, 0, "http:") {
        ("http", 5)
    } else if ci_starts(&h, 0, "mailto:") {
        ("mailto", 7)
    } else {
        return None;
    };
    if h.len() > 2000 {
        return None;
    }
    let rest = tail(&h, plen);
    if scheme == "mailto" {
        return if rest.is_empty() { None } else { Some(format!("mailto:{}", rest.iter().collect::<String>())) };
    }
    if !(at(rest, 0) == Some('/') && at(rest, 1) == Some('/')) {
        return None;
    }
    let after = tail(rest, 2);
    let end = after.iter().position(|&c| matches!(c, '/' | '?' | '#')).unwrap_or(after.len());
    let authority = sub(after, 0, end);
    if authority.is_empty() || authority.contains(&'@') || authority.contains(&'\\') {
        return None;
    }
    Some(format!("{scheme}:{}", rest.iter().collect::<String>()))
}

/// Does `s` hold `pat` (lower case ASCII) at `i`, in any ASCII case?
fn ci_starts(s: &[char], i: usize, pat: &str) -> bool {
    let mut k = i;
    for p in pat.chars() {
        match at(s, k) {
            Some(c) if c.to_ascii_lowercase() == p => k += 1,
            _ => return false,
        }
    }
    true
}

/// A path on the extension, or None: it starts with one `/`, has no space and no backslash.
fn safe_path(s: &str) -> Option<String> {
    let c: Vec<char> = s.chars().collect();
    if at(&c, 0) != Some('/') || c.len() > 2000 {
        return None;
    }
    let bad = |x: char| js_ws(x) || x == '\\';
    if let Some(&first) = c.get(1) {
        if first == '/' || bad(first) {
            return None;
        }
        if tail(&c, 2).iter().any(|&x| bad(x)) {
            return None;
        }
    }
    if c.iter().any(|&x| stripped(x as u32)) {
        return None;
    }
    Some(s.to_string())
}

/// An image's `src` the format allows: an extension path, or a small `data:` png, jpeg, gif or webp.
fn safe_src(raw: &str, opts: &RichTextOptions) -> Option<String> {
    let s = js_trim(raw);
    if s.starts_with('/') {
        return safe_path(s);
    }
    let c: Vec<char> = s.chars().collect();
    if ci_starts(&c, 0, "data:image/") {
        for kind in ["png", "jpeg", "gif", "webp"] {
            let head = format!("data:image/{kind};base64,");
            if ci_starts(&c, 0, &head) {
                let payload = tail(&c, head.len());
                if !payload.is_empty() && payload.iter().all(|&x| x.is_ascii_alphanumeric() || matches!(x, '+' | '/' | '=')) {
                    return if c.len() <= DATA_IMAGE { Some(format!("{head}{}", payload.iter().collect::<String>())) } else { None };
                }
            }
        }
    }
    if (ci_starts(&c, 0, "http://") || ci_starts(&c, 0, "https://")) && opts.proxy_image.is_some() {
        let p = opts.proxy_image.and_then(|f| f(s))?;
        return if p.is_empty() { None } else { safe_path(&p) };
    }
    None
}

/// `#RGB` or `#RRGGBB` as `#RRGGBB`; None for anything else, and for the near-black and near-white that
/// would vanish in one appearance (the default ink is used instead).
pub fn safe_color(raw: &str) -> Option<String> {
    let mut v = js_trim(raw);
    if v.len() >= 10 {
        if let Some(cut_at) = v.len().checked_sub(10) {
            if v.is_char_boundary(cut_at) && v.get(cut_at..).is_some_and(|t| t.eq_ignore_ascii_case("!important")) {
                v = v.get(..cut_at).unwrap_or(v).trim_end_matches(js_ws);
            }
        }
    }
    let digits = v.strip_prefix('#')?;
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let full: String = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_string(),
        _ => return None,
    };
    let n = u32::from_str_radix(&full, 16).ok()?;
    let (r, g, b) = ((n >> 16) & 255, (n >> 8) & 255, n & 255);
    let lin = |c: u32| {
        let x = f64::from(c) / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    let l = 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
    if !(0.05..=0.85).contains(&l) {
        return None;
    }
    Some(format!("#{}", full.to_ascii_uppercase()))
}

fn style_value<'a>(style: Option<&'a str>, prop: &str) -> Option<&'a str> {
    let style = style.filter(|s| !s.is_empty())?;
    let mut found = None;
    for decl in style.split(';') {
        if let Some(i) = decl.find(':') {
            if i > 0 && decl.get(..i).is_some_and(|name| js_trim(name).to_ascii_lowercase() == prop) {
                found = decl.get(i + 1..);
            }
        }
    }
    found
}

fn align_of(v: Option<&str>) -> Option<&'static str> {
    match js_trim(v.unwrap_or("")).to_ascii_lowercase().as_str() {
        "left" | "start" => Some("start"),
        "right" | "end" => Some("end"),
        "center" => Some("center"),
        "justify" => Some("justify"),
        _ => None,
    }
}

// --- the images a result may hold -----------------------------------------------------------------------

struct ImageBudget {
    images: usize,
    data: usize,
}
impl ImageBudget {
    fn new() -> Self {
        Self { images: 0, data: 0 }
    }
    fn take(&mut self, src: &str) -> bool {
        let is_data = src.starts_with("data:");
        let len = src.chars().count();
        if self.images >= IMAGES || (is_data && self.data + len > DATA_TOTAL) {
            return false;
        }
        self.images += 1;
        if is_data {
            self.data += len;
        }
        true
    }
}

// --- inline content, as built (merged, trimmed and written out at the end) ---------------------------

#[derive(Clone, Default)]
struct Run {
    text: String,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    code: bool,
    color: Option<String>,
}
enum In {
    Run(Run),
    Link { href: String, inner: Vec<In> },
    Br,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
}
impl Run {
    fn mark(&mut self, m: Mark) {
        match m {
            Mark::Bold => self.bold = true,
            Mark::Italic => self.italic = true,
            Mark::Underline => self.underline = true,
            Mark::Strike => self.strike = true,
            Mark::Code => self.code = true,
        }
    }
    fn same_marks(&self, o: &Run) -> bool {
        self.bold == o.bold && self.italic == o.italic && self.underline == o.underline && self.strike == o.strike && self.code == o.code && self.color == o.color
    }
}

fn merge(list: Vec<In>) -> Vec<In> {
    let mut out: Vec<In> = Vec::new();
    for x in list {
        match x {
            In::Run(r) => {
                if r.text.is_empty() {
                    continue;
                }
                if let Some(In::Run(prev)) = out.last_mut() {
                    if prev.same_marks(&r) {
                        prev.text.push_str(&r.text);
                        continue;
                    }
                }
                out.push(In::Run(r));
            }
            In::Link { href, inner } => {
                let inner = merge(inner);
                if !inner.is_empty() {
                    out.push(In::Link { href, inner });
                }
            }
            In::Br => out.push(In::Br),
        }
    }
    out
}

fn trim_start(l: &mut Vec<In>) {
    let mut k = 0;
    while let Some(f) = l.get_mut(k) {
        match f {
            In::Br => k += 1,
            In::Run(r) => {
                let keep = r.text.trim_start_matches(' ').len();
                let drop = r.text.len() - keep;
                r.text.drain(..drop);
                if r.text.is_empty() {
                    k += 1;
                } else {
                    break;
                }
            }
            In::Link { inner, .. } => {
                trim_start(inner);
                if inner.is_empty() {
                    k += 1;
                } else {
                    break;
                }
            }
        }
    }
    l.drain(..k);
}
fn trim_end(l: &mut Vec<In>) {
    while let Some(f) = l.last_mut() {
        match f {
            In::Br => {
                l.pop();
            }
            In::Run(r) => {
                let keep = r.text.trim_end_matches(' ').len();
                r.text.truncate(keep);
                if r.text.is_empty() {
                    l.pop();
                } else {
                    return;
                }
            }
            In::Link { inner, .. } => {
                trim_end(inner);
                if inner.is_empty() {
                    l.pop();
                } else {
                    return;
                }
            }
        }
    }
}

fn out_run(r: Run) -> Value {
    if !(r.bold || r.italic || r.underline || r.strike || r.code || r.color.is_some()) {
        return Value::String(r.text);
    }
    let mut m = Map::new();
    m.insert("type".into(), json!("text"));
    m.insert("text".into(), Value::String(r.text));
    for (on, key) in [(r.bold, "bold"), (r.italic, "italic"), (r.underline, "underline"), (r.strike, "strike"), (r.code, "code")] {
        if on {
            m.insert(key.into(), Value::Bool(true));
        }
    }
    if let Some(c) = r.color {
        m.insert("color".into(), Value::String(c));
    }
    Value::Object(m)
}
fn out_inline(l: Vec<In>) -> Vec<Value> {
    l.into_iter()
        .take(MAX_INLINE)
        .map(|x| match x {
            In::Run(r) => out_run(r),
            In::Br => json!({"type": "br"}),
            In::Link { href, inner } => {
                let inline: Vec<Value> = inner
                    .into_iter()
                    .take(MAX_LINK_INNER)
                    .map(|y| match y {
                        In::Run(r) => out_run(r),
                        In::Br => json!({"type": "br"}),
                        In::Link { .. } => Value::String(String::new()),
                    })
                    .filter(|y| y.as_str() != Some(""))
                    .collect();
                json!({"type": "link", "href": href, "inline": inline})
            }
        })
        .collect()
}
/// The inline nodes of a paragraph, heading or cell: merged, trimmed, written out; empty when nothing is left.
fn finish(list: Vec<In>) -> Vec<Value> {
    let mut l = merge(list);
    trim_start(&mut l);
    trim_end(&mut l);
    out_inline(l)
}
/// What a block of these inline nodes counts toward the node limit: itself, each node, and each node inside a link.
fn nodes_of(l: &[Value]) -> usize {
    l.iter().fold(1, |n, x| {
        let inner = match x.get("type").and_then(Value::as_str) {
            Some("link") => x.get("inline").and_then(Value::as_array).map_or(0, Vec::len),
            _ => 0,
        };
        n + 1 + inner
    })
}

// --- HTML -----------------------------------------------------------------------------------------------

enum Tok {
    Text(String),
    Start { name: String, attrs: HashMap<String, String> },
    End(String),
}

fn is_letter(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphabetic())
}
fn is_space(c: Option<char>) -> bool {
    matches!(c, Some(' ' | '\t' | '\n' | '\r' | '\u{0C}'))
}
fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == ':' || c == '-'
}
const RAW: [&str; 5] = ["script", "style", "textarea", "title", "xmp"];

fn lower_name(s: &[char]) -> String {
    s.iter().map(|c| c.to_ascii_lowercase()).collect()
}

/// Splits HTML into tags and text, tolerantly: comments, doctypes and processing instructions vanish,
/// script and style bodies are skipped, a tag cut off by the end of the input is dropped.
fn tokenize(h: &[char]) -> Vec<Tok> {
    let n = h.len();
    let mut out = Vec::new();
    let mut i = 0;
    let mut text = String::new();
    let mut lower: Option<Vec<char>> = None;
    fn flush(out: &mut Vec<Tok>, text: &mut String) {
        if !text.is_empty() {
            out.push(Tok::Text(decode_entities(text)));
        }
        text.clear();
    }
    while i < n {
        let Some(c) = at(h, i) else { break };
        if c != '<' {
            text.push(c);
            i += 1;
            continue;
        }
        let next = at(h, i + 1);
        if starts_at(h, i, "<!--") {
            flush(&mut out, &mut text);
            i = find_seq(h, "-->", i + 4).map_or(n, |e| e + 3);
        } else if next == Some('!') || next == Some('?') {
            flush(&mut out, &mut text);
            i = find_char(h, '>', i).map_or(n, |e| e + 1);
        } else if next == Some('/') && is_letter(at(h, i + 2)) {
            flush(&mut out, &mut text);
            let mut j = i + 2;
            while at(h, j).is_some_and(is_name_char) {
                j += 1;
            }
            out.push(Tok::End(lower_name(sub(h, i + 2, j))));
            i = find_char(h, '>', j).map_or(n, |e| e + 1);
        } else if is_letter(next) {
            flush(&mut out, &mut text);
            let mut j = i + 1;
            while at(h, j).is_some_and(is_name_char) {
                j += 1;
            }
            let name = lower_name(sub(h, i + 1, j));
            let mut attrs: HashMap<String, String> = HashMap::new();
            let mut closed = false;
            while j < n {
                while is_space(at(h, j)) || at(h, j) == Some('/') {
                    j += 1;
                }
                if j >= n {
                    break;
                }
                if at(h, j) == Some('>') {
                    closed = true;
                    j += 1;
                    break;
                }
                let s = j;
                while j < n && !is_space(at(h, j)) && !matches!(at(h, j), Some('=' | '>' | '/')) {
                    j += 1;
                }
                let an = lower_name(sub(h, s, j));
                while is_space(at(h, j)) {
                    j += 1;
                }
                let mut val = String::new();
                if at(h, j) == Some('=') {
                    j += 1;
                    while is_space(at(h, j)) {
                        j += 1;
                    }
                    match at(h, j) {
                        Some(q @ ('"' | '\'')) => {
                            let e = find_char(h, q, j + 1);
                            val = sub(h, j + 1, e.unwrap_or(n)).iter().collect();
                            j = e.map_or(n, |e| e + 1);
                        }
                        _ => {
                            let vs = j;
                            while j < n && !is_space(at(h, j)) && at(h, j) != Some('>') {
                                j += 1;
                            }
                            val = sub(h, vs, j).iter().collect();
                        }
                    }
                }
                if !an.is_empty() && !attrs.contains_key(&an) {
                    attrs.insert(an, decode_entities(&val));
                }
            }
            if !closed {
                break;
            }
            let raw = RAW.contains(&name.as_str());
            out.push(Tok::Start { name: name.clone(), attrs });
            i = j;
            if raw {
                let low = lower.get_or_insert_with(|| h.iter().map(|c| c.to_ascii_lowercase()).collect());
                let e = find_seq(low, &format!("</{name}"), i);
                let g = e.and_then(|e| find_char(h, '>', e));
                i = match g {
                    Some(g) => g + 1,
                    None => n,
                };
                out.push(Tok::End(name));
            }
        } else {
            text.push(c);
            i += 1;
        }
    }
    flush(&mut out, &mut text);
    out
}

/// Elements dropped together with everything inside.
const DROP: [&str; 17] = ["iframe", "object", "embed", "svg", "math", "template", "noscript", "head", "select", "button", "audio", "video", "canvas", "applet", "frame", "frameset", "noframes"];
const VOID: [&str; 14] = ["br", "hr", "img", "input", "meta", "link", "base", "area", "col", "param", "source", "track", "wbr", "embed"];
const BLOCKISH: [&str; 20] = ["div", "section", "article", "header", "footer", "main", "nav", "aside", "address", "figure", "figcaption", "details", "summary", "dl", "dt", "dd", "form", "fieldset", "legend", "center"];

fn mark_of(name: &str) -> Option<Mark> {
    Some(match name {
        "b" | "strong" => Mark::Bold,
        "i" | "em" | "cite" | "dfn" | "var" => Mark::Italic,
        "u" | "ins" => Mark::Underline,
        "s" | "strike" | "del" => Mark::Strike,
        "code" | "kbd" | "samp" | "tt" => Mark::Code,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Root,
    Quote,
    Para,
    List,
    Item,
    Table,
    Row,
    Cell,
}

struct Frame {
    id: u32,
    kind: Kind,
    blocks: Vec<Value>,
    pending: Vec<In>,
    links: Vec<u32>,
    level: Option<u8>,
    align: Option<&'static str>,
    pre: bool,
    ordered: bool,
    start: Option<u64>,
    items: Vec<Vec<Value>>,
    header: Option<Vec<Value>>,
    rows: Vec<Vec<Value>>,
    cells: Vec<Value>,
    all_th: bool,
}
impl Frame {
    fn new(id: u32, kind: Kind) -> Self {
        Self { id, kind, blocks: Vec::new(), pending: Vec::new(), links: Vec::new(), level: None, align: None, pre: false, ordered: false, start: None, items: Vec::new(), header: None, rows: Vec::new(), cells: Vec::new(), all_th: false }
    }
}

struct Open {
    name: String,
    mark: Option<Mark>,
    color: Option<String>,
    align: Option<&'static str>,
    href: Option<String>,
    id: u32,
    frame: Option<u32>,
}

struct HtmlConverter<'o, 'a> {
    frames: Vec<Frame>,
    open: Vec<Open>,
    nodes: usize,
    max: usize,
    done: bool,
    next_id: u32,
    next_frame: u32,
    skip: Option<(String, usize)>,
    budget: ImageBudget,
    opts: &'o RichTextOptions<'a>,
}

impl<'o, 'a> HtmlConverter<'o, 'a> {
    fn new(opts: &'o RichTextOptions<'a>, max: usize) -> Self {
        Self { frames: vec![Frame::new(0, Kind::Root)], open: Vec::new(), nodes: 0, max, done: false, next_id: 1, next_frame: 1, skip: None, budget: ImageBudget::new(), opts }
    }
    fn new_frame(&mut self, kind: Kind) -> Frame {
        let id = self.next_frame;
        self.next_frame += 1;
        Frame::new(id, kind)
    }
    fn top(&self) -> &Frame {
        // the root frame is never popped
        &self.frames[self.frames.len() - 1]
    }
    fn top_mut(&mut self) -> &mut Frame {
        let n = self.frames.len() - 1;
        &mut self.frames[n]
    }
    fn count(&mut self, n: usize) -> bool {
        if self.done {
            return false;
        }
        self.nodes += n;
        if self.nodes > self.max {
            self.done = true;
        }
        !self.done
    }
    fn can_contain(&self) -> bool {
        self.frames.iter().filter(|f| matches!(f.kind, Kind::Item | Kind::Quote)).count() < MAX_CONTAINERS
    }
    fn nearest_align(&self) -> Option<&'static str> {
        self.open.iter().rev().find_map(|o| o.align)
    }
    fn in_cell(&self) -> bool {
        self.top().kind == Kind::Cell
    }
    fn holds_blocks(&self) -> bool {
        matches!(self.top().kind, Kind::Root | Kind::Quote | Kind::Item)
    }
    fn align_for(&self, own: Option<&'static str>) -> Option<&'static str> {
        own.or_else(|| self.nearest_align()).filter(|&a| a != "start")
    }
    fn has_frame(&self, id: u32) -> bool {
        self.frames.iter().any(|f| f.id == id)
    }

    /// Inline content waiting in the top frame: a paragraph in a block frame, a line break in a cell.
    fn flush(&mut self) {
        match self.top().kind {
            Kind::Cell => {
                if matches!(self.top().pending.last(), Some(l) if !matches!(l, In::Br)) {
                    self.add(In::Br, 0);
                }
            }
            Kind::Root | Kind::Quote | Kind::Item => {
                let pending = std::mem::take(&mut self.top_mut().pending);
                self.top_mut().links.clear();
                let inline = finish(pending);
                if !inline.is_empty() && self.count(nodes_of(&inline)) {
                    let a = self.align_for(self.top().align);
                    let b = match a {
                        Some(a) => json!({"type": "paragraph", "inline": inline, "align": a}),
                        None => json!({"type": "paragraph", "inline": inline}),
                    };
                    self.top_mut().blocks.push(b);
                }
            }
            _ => {}
        }
    }

    /// Adds an inline node to the top frame; `link` is the id of the `<a>` it is inside (0: none), so
    /// neighbours share one link.
    fn add(&mut self, node: In, link: u32) {
        if self.done || matches!(self.top().kind, Kind::Table | Kind::Row | Kind::List) || self.top().pending.len() >= MAX_INLINE {
            return;
        }
        let href = if link != 0 { Some(self.href_of(link)) } else { None };
        let f = self.top_mut();
        if matches!(node, In::Br) && !f.pre {
            // never first, and at most two in a row
            match f.pending.last() {
                None => return,
                Some(In::Br) if matches!(f.pending.len().checked_sub(2).and_then(|k| f.pending.get(k)), Some(In::Br)) => return,
                _ => {}
            }
        }
        if link != 0 && f.links.last() == Some(&link) {
            if let Some(In::Link { inner, .. }) = f.pending.last_mut() {
                if inner.len() < MAX_LINK_INNER {
                    inner.push(node);
                }
                return;
            }
        }
        match (href, &node) {
            (Some(href), n) if !matches!(n, In::Link { .. }) => f.pending.push(In::Link { href, inner: vec![node] }),
            _ => f.pending.push(node),
        }
        f.links.push(link);
    }
    fn href_of(&self, id: u32) -> String {
        self.open.iter().find(|o| o.id == id).and_then(|o| o.href.clone()).unwrap_or_default()
    }

    fn text(&mut self, raw: &str) {
        if self.done || matches!(self.top().kind, Kind::Table | Kind::Row | Kind::List) {
            return;
        }
        let pre = self.top().pre;
        let mut s = clean(raw);
        if !pre {
            s = collapse(&s);
            let f = self.top();
            let last_text: Option<&str> = match f.pending.last() {
                Some(In::Link { inner, .. }) => match inner.last() {
                    Some(In::Run(r)) => Some(r.text.as_str()),
                    _ => None,
                },
                Some(In::Run(r)) => Some(r.text.as_str()),
                _ => None,
            };
            if f.pending.is_empty() || matches!(f.pending.last(), Some(In::Br)) || last_text.is_some_and(|t| t.ends_with(' ')) {
                if let Some(rest) = s.strip_prefix(' ') {
                    s = rest.to_string();
                }
            }
        } else if self.top().pending.is_empty() {
            if let Some(rest) = s.strip_prefix('\n') {
                s = rest.to_string();
            }
        }
        if s.is_empty() {
            return;
        }
        let mut run = Run { text: cut(&s, MAX_TEXT), ..Run::default() };
        let mut link = 0;
        for o in self.open.iter().rev() {
            if let Some(m) = o.mark {
                run.mark(m);
            }
            if run.color.is_none() {
                run.color.clone_from(&o.color);
            }
            if o.href.is_some() && link == 0 {
                link = o.id;
            }
        }
        if pre {
            run.code = true;
        }
        if pre {
            let text = run.text.clone();
            for (k, part) in text.split('\n').enumerate() {
                if k > 0 {
                    self.add(In::Br, link);
                }
                if !part.is_empty() {
                    self.add(In::Run(Run { text: part.to_string(), ..run.clone() }), link);
                }
            }
        } else {
            self.add(In::Run(run), link);
        }
    }

    // closing frames: the frame on top ends and goes into its parent
    fn close_top(&mut self) {
        if self.frames.len() < 2 {
            return;
        }
        let Some(f) = self.frames.pop() else { return };
        match f.kind {
            Kind::Para => {
                let inline = finish(f.pending);
                if !inline.is_empty() && self.count(nodes_of(&inline)) {
                    let a = self.align_for(f.align);
                    let mut b = match f.level {
                        Some(level) => json!({"type": "heading", "level": level, "inline": inline}),
                        None => json!({"type": "paragraph", "inline": inline}),
                    };
                    if let (Some(a), Some(m)) = (a, b.as_object_mut()) {
                        m.insert("align".into(), json!(a));
                    }
                    self.top_mut().blocks.push(b);
                }
            }
            Kind::Item => {
                self.frames.push(f);
                self.flush();
                let Some(f) = self.frames.pop() else { return };
                if !f.blocks.is_empty() && self.top().items.len() < MAX_ITEMS && self.count(1) {
                    self.top_mut().items.push(f.blocks);
                }
            }
            Kind::List => {
                if !f.items.is_empty() && self.count(1) {
                    let items: Vec<Value> = f.items.into_iter().map(|b| json!({"blocks": b})).collect();
                    let b = if f.ordered {
                        match f.start {
                            Some(st) if st != 1 => json!({"type": "numberedList", "items": items, "start": st}),
                            _ => json!({"type": "numberedList", "items": items}),
                        }
                    } else {
                        json!({"type": "bulletList", "items": items})
                    };
                    self.top_mut().blocks.push(b);
                }
            }
            Kind::Quote => {
                self.frames.push(f);
                self.flush();
                let Some(f) = self.frames.pop() else { return };
                if !f.blocks.is_empty() && self.count(1) {
                    self.top_mut().blocks.push(json!({"type": "quote", "blocks": f.blocks}));
                }
            }
            Kind::Table => {
                if !f.rows.is_empty() && self.count(1) {
                    let b = match f.header {
                        Some(h) => json!({"type": "table", "header": h, "rows": f.rows}),
                        None => json!({"type": "table", "rows": f.rows}),
                    };
                    self.top_mut().blocks.push(b);
                }
            }
            Kind::Row => {
                if !f.cells.is_empty() {
                    let parent = self.top_mut();
                    if parent.header.is_none() && parent.rows.is_empty() && f.all_th {
                        parent.header = Some(f.cells);
                    } else if parent.rows.len() < MAX_ROWS {
                        parent.rows.push(f.cells);
                    }
                }
            }
            Kind::Cell => {
                let inline = finish(f.pending);
                let mut cell = Map::new();
                let n = nodes_of(&inline);
                if !inline.is_empty() {
                    cell.insert("inline".into(), Value::Array(inline));
                }
                if let Some(a) = f.align.filter(|&a| a != "start") {
                    cell.insert("align".into(), json!(a));
                }
                if self.top().cells.len() < MAX_CELLS && self.count(n) {
                    self.top_mut().cells.push(Value::Object(cell));
                }
            }
            Kind::Root => {}
        }
    }
    /// Closes frames up to and including `id` (a frame already closed implicitly is left alone).
    fn close_through(&mut self, id: u32) {
        let Some(pos) = self.frames.iter().position(|f| f.id == id) else { return };
        if pos == 0 {
            return;
        }
        while self.frames.len() > pos {
            self.close_top();
        }
    }
    fn frame_of(&self, kind: Kind) -> Option<u32> {
        self.frames.iter().rev().find(|f| f.kind == kind).map(|f| f.id)
    }
    fn frame_id_at(&self, idx: usize) -> Option<u32> {
        self.frames.get(idx).map(|f| f.id)
    }
    fn close_para_if_top(&mut self) {
        if self.top().kind == Kind::Para {
            self.close_top();
        }
    }
    fn nearest_open(&self, names: &[&str]) -> Option<&Open> {
        self.open.iter().rev().find(|o| names.contains(&o.name.as_str()))
    }
    fn open_item(&mut self) -> u32 {
        let f = self.new_frame(Kind::Item);
        let id = f.id;
        self.frames.push(f);
        id
    }

    fn start(&mut self, name: &str, attrs: &HashMap<String, String>) {
        if self.done {
            return;
        }
        if let Some((sn, depth)) = self.skip.as_mut() {
            if sn == name {
                *depth += 1;
            }
            return;
        }
        if DROP.contains(&name) {
            if !VOID.contains(&name) {
                self.skip = Some((name.to_string(), 1));
            }
            return;
        }
        let style = attrs.get("style").map(String::as_str);
        let id = self.next_id;
        self.next_id += 1;
        let mut entry = Open { name: name.to_string(), mark: mark_of(name), color: None, align: None, href: None, id, frame: None };
        let col = if name == "font" && attrs.contains_key("color") {
            attrs.get("color").and_then(|c| safe_color(c))
        } else {
            safe_color(style_value(style, "color").unwrap_or(""))
        };
        entry.color = col;
        entry.align = align_of(attrs.get("align").map(String::as_str)).or_else(|| align_of(style_value(style, "text-align")));
        if name == "center" {
            entry.align = Some("center");
        }
        let cell = self.in_cell();
        match name {
            "a" => {
                entry.href = attrs.get("href").and_then(|h| safe_href(h));
            }
            "br" => {
                self.add(In::Br, 0);
                return;
            }
            "hr" => {
                self.close_para_if_top();
                self.flush();
                if self.holds_blocks() && self.count(1) {
                    self.top_mut().blocks.push(json!({"type": "divider"}));
                }
                return;
            }
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre" => {
                self.close_para_if_top();
                self.flush();
                if self.holds_blocks() {
                    let mut f = self.new_frame(Kind::Para);
                    f.align = entry.align;
                    f.pre = name == "pre";
                    if let Some(d) = name.strip_prefix('h').and_then(|d| d.parse::<u8>().ok()) {
                        f.level = Some(d.min(3));
                    }
                    entry.frame = Some(f.id);
                    self.frames.push(f);
                    entry.align = None;
                }
            }
            "ul" | "ol" => {
                self.close_para_if_top();
                self.flush();
                if !cell && self.can_contain() {
                    if self.top().kind == Kind::List {
                        self.open_item();
                    }
                    if self.holds_blocks() {
                        let mut f = self.new_frame(Kind::List);
                        f.ordered = name == "ol";
                        let st = js_trim(attrs.get("start").map_or("", String::as_str));
                        if name == "ol" && !st.is_empty() && st.len() <= 7 && st.bytes().all(|b| b.is_ascii_digit()) {
                            f.start = st.parse::<u64>().ok();
                        }
                        entry.frame = Some(f.id);
                        self.frames.push(f);
                    }
                }
            }
            "li" => {
                if cell {
                    self.flush();
                } else {
                    let list_frame = self.nearest_open(&["ul", "ol"]).and_then(|o| o.frame);
                    match list_frame.filter(|&id| self.has_frame(id)) {
                        None => {
                            self.close_para_if_top();
                            self.flush();
                        }
                        Some(lf) => {
                            // the previous item of this list, and whatever is open in it, ends
                            let idx = self.frames.iter().position(|f| f.id == lf).unwrap_or(0);
                            if self.frames.len() > idx + 1 {
                                if let Some(next) = self.frame_id_at(idx + 1) {
                                    self.close_through(next);
                                }
                            }
                            if self.can_contain() {
                                entry.frame = Some(self.open_item());
                            }
                        }
                    }
                }
            }
            "blockquote" => {
                self.close_para_if_top();
                self.flush();
                if !cell && self.holds_blocks() && self.can_contain() {
                    let f = self.new_frame(Kind::Quote);
                    entry.frame = Some(f.id);
                    self.frames.push(f);
                }
            }
            "table" => {
                if self.frame_of(Kind::Table).is_none() {
                    self.close_para_if_top();
                    self.flush();
                    if self.holds_blocks() && self.can_contain() {
                        let f = self.new_frame(Kind::Table);
                        entry.frame = Some(f.id);
                        self.frames.push(f);
                    }
                }
            }
            "tr" => {
                if let Some(t) = self.frame_of(Kind::Table) {
                    let idx = self.frames.iter().position(|f| f.id == t).unwrap_or(0);
                    if self.frames.len() > idx + 1 {
                        if let Some(next) = self.frame_id_at(idx + 1) {
                            self.close_through(next);
                        }
                    }
                    let mut f = self.new_frame(Kind::Row);
                    f.all_th = true;
                    entry.frame = Some(f.id);
                    self.frames.push(f);
                }
            }
            "td" | "th" => {
                if let Some(t) = self.frame_of(Kind::Table) {
                    let idx = self.frames.iter().position(|f| f.id == t).unwrap_or(0);
                    if self.frames.len() > idx + 2 {
                        if let Some(next) = self.frame_id_at(idx + 2) {
                            self.close_through(next);
                        }
                    }
                    if self.top().kind == Kind::Table {
                        let mut r = self.new_frame(Kind::Row);
                        r.all_th = true;
                        self.frames.push(r);
                    }
                    if self.top().kind == Kind::Row {
                        if name == "td" {
                            self.top_mut().all_th = false;
                        }
                        let mut f = self.new_frame(Kind::Cell);
                        f.align = entry.align;
                        entry.frame = Some(f.id);
                        self.frames.push(f);
                        entry.align = None;
                    }
                }
            }
            "img" => {
                self.image(attrs, cell);
                return;
            }
            _ => {
                if BLOCKISH.contains(&name) {
                    self.close_para_if_top();
                    self.flush();
                }
            }
        }
        if !VOID.contains(&name) && self.open.len() < MAX_OPEN {
            self.open.push(entry);
        }
    }

    fn image(&mut self, attrs: &HashMap<String, String>, cell: bool) {
        let alt = cut(js_trim(&collapse(&clean(attrs.get("alt").map_or("", String::as_str)))), 500);
        let mut src = attrs.get("src").and_then(|s| safe_src(s, self.opts));
        if let Some(s) = &src {
            if !self.budget.take(s) {
                src = None;
            }
        }
        let k = self.top().kind;
        match src {
            Some(src) if !cell && matches!(k, Kind::Root | Kind::Quote | Kind::Item | Kind::Para) => {
                let (pid, palign, ppre, plevel) = {
                    let p = self.top();
                    (p.id, p.align, p.pre, p.level)
                };
                if k == Kind::Para {
                    self.close_top();
                } else {
                    self.flush();
                }
                if self.count(1) {
                    let b = image_block(&src, &alt, attrs.get("width").map(String::as_str));
                    self.top_mut().blocks.push(b);
                }
                if k == Kind::Para {
                    let mut f = self.new_frame(Kind::Para);
                    f.align = palign;
                    f.pre = ppre;
                    f.level = plevel;
                    let nid = f.id;
                    self.frames.push(f);
                    if let Some(owner) = self.open.iter_mut().rev().find(|o| o.frame == Some(pid)) {
                        owner.frame = Some(nid);
                    }
                }
            }
            _ => {
                if !alt.is_empty() {
                    self.text(&alt);
                }
            }
        }
    }

    fn end(&mut self, name: &str) {
        if self.done {
            return;
        }
        if let Some((sn, depth)) = self.skip.as_mut() {
            if sn == name {
                *depth -= 1;
                if *depth == 0 {
                    self.skip = None;
                }
            }
            return;
        }
        let Some(at) = self.open.iter().rposition(|o| o.name == name) else { return };
        while self.open.len() > at {
            let Some(e) = self.open.pop() else { break };
            if let Some(f) = e.frame {
                self.close_through(f);
            } else if BLOCKISH.contains(&e.name.as_str()) || e.name == "li" {
                self.flush();
            }
        }
    }

    fn finish(mut self) -> Vec<Value> {
        while self.frames.len() > 1 {
            self.close_top();
        }
        self.flush();
        std::mem::take(&mut self.top_mut().blocks)
    }
}

fn image_block(src: &str, alt: &str, width: Option<&str>) -> Value {
    let mut m = Map::new();
    m.insert("type".into(), json!("image"));
    m.insert("src".into(), json!(src));
    if alt.is_empty() {
        m.insert("decorative".into(), json!(true));
    } else {
        m.insert("alt".into(), json!(alt));
    }
    let w = js_trim(width.unwrap_or(""));
    if (1..=4).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_digit()) {
        if let Ok(n) = w.parse::<u32>() {
            if (1..=4000).contains(&n) {
                m.insert("width".into(), json!(n));
            }
        }
    }
    Value::Object(m)
}

fn node_ceiling(opts: &RichTextOptions) -> usize {
    opts.max_nodes.unwrap_or(NODES).min(NODES)
}

/// HTML to rich text: an allow-list conversion that never fails and never lets markup through
/// (README § 4.10.4). The result is `{"blocks": [...]}`.
pub fn html_to_richtext(html: &str, opts: &RichTextOptions) -> Value {
    let mut chars: Vec<char> = html.chars().take(MAX_INPUT).collect();
    chars.shrink_to_fit();
    let mut c = HtmlConverter::new(opts, node_ceiling(opts));
    for t in tokenize(&chars) {
        if c.done {
            break;
        }
        match t {
            Tok::Text(text) => {
                if c.skip.is_none() {
                    c.text(&text);
                }
            }
            Tok::Start { name, attrs } => c.start(&name, &attrs),
            Tok::End(name) => c.end(&name),
        }
    }
    json!({"blocks": c.finish()})
}

// --- Markdown -------------------------------------------------------------------------------------------

enum MdItem {
    Inline(In),
    Image(Value),
}

/// For each `[` of `s`, the index of its matching `]` (escaped brackets skipped); `usize::MAX` for none.
fn bracket_matches(s: &[char]) -> Vec<usize> {
    let mut out = vec![usize::MAX; s.len()];
    let mut stack: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            '\\' => i += 1,
            '[' => stack.push(i),
            ']' => {
                if let Some(open) = stack.pop() {
                    out[open] = i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

struct MdLink<'s> {
    text: &'s [char],
    url: String,
    end: usize,
}

/// `[text](url "title")` starting at the `[` at `at`: the text, the address and where it ends; None when it isn't one.
fn md_link<'s>(s: &'s [char], start: usize, matches: &[usize]) -> Option<MdLink<'s>> {
    let i = matches.get(start).copied().filter(|&m| m != usize::MAX)?;
    if at(s, i + 1) != Some('(') {
        return None;
    }
    let text = sub(s, start + 1, i);
    // the address and title are short: looking further would let a long run of "[a](" cost a pass over the rest each time
    let limit = s.len().min(i + 2 + MAX_LINK_SCAN);
    let mut j = i + 2;
    while at(s, j) == Some(' ') {
        j += 1;
    }
    let url: String;
    if at(s, j) == Some('<') {
        let e = find_char(sub(s, 0, limit.max(j)), '>', j).filter(|&e| e < limit)?;
        url = sub(s, j + 1, e).iter().collect();
        j = e + 1;
    } else {
        let mut p = 0usize;
        let st = j;
        while j < limit && !at(s, j).is_some_and(js_ws) {
            match at(s, j) {
                Some('(') => p += 1,
                Some(')') => {
                    if p == 0 {
                        break;
                    }
                    p -= 1;
                }
                _ => {}
            }
            j += 1;
        }
        url = sub(s, st, j).iter().collect();
    }
    while at(s, j) == Some(' ') {
        j += 1;
    }
    if let Some(q @ ('"' | '\'')) = at(s, j) {
        let e = find_char(sub(s, 0, limit.max(j + 1)), q, j + 1).filter(|&e| e < limit)?;
        j = e + 1;
        while at(s, j) == Some(' ') {
            j += 1;
        }
    }
    if at(s, j) != Some(')') {
        return None;
    }
    Some(MdLink { text, url: decode_entities(&url), end: j + 1 })
}

fn push_run(out: &mut Vec<MdItem>, marks: &Run, text: &str, code: bool) {
    if !text.is_empty() {
        let mut r = marks.clone();
        if code {
            r.code = true;
        }
        r.text = cut(&clean(text), MAX_TEXT);
        out.push(MdItem::Inline(In::Run(r)));
    }
}

fn md_inline(s: &[char], marks: &Run, opts: &RichTextOptions, bud: &mut ImageBudget, depth: usize, in_link: bool) -> Vec<MdItem> {
    let mut out: Vec<MdItem> = Vec::new();
    let mut no_close: HashSet<(char, usize)> = HashSet::new();
    let matches = bracket_matches(s);
    let mut buf = String::new();
    macro_rules! flush_buf {
        () => {{
            push_run(&mut out, marks, &decode_entities(&buf), false);
            buf.clear();
        }};
    }
    let mut i = 0;
    while i < s.len() {
        let Some(c) = at(s, i) else { break };
        if c == '\\' && at(s, i + 1).is_some_and(is_punct) {
            if let Some(p) = at(s, i + 1) {
                buf.push(p);
            }
            i += 2;
            continue;
        }
        if c == '\u{1}' {
            flush_buf!();
            out.push(MdItem::Inline(In::Br));
            i += 1;
            continue;
        }
        if c == '`' {
            let n = run_len(s, i, '`');
            let mut j = i + n;
            let mut found: Option<usize> = None;
            while j < s.len() {
                if at(s, j) == Some('`') {
                    let m = run_len(s, j, '`');
                    if m == n {
                        found = Some(j);
                        break;
                    }
                    j += m;
                } else {
                    j += 1;
                }
            }
            if let Some(found) = found {
                flush_buf!();
                let mut code: Vec<char> = sub(s, i + n, found).iter().map(|&x| if x == '\n' { ' ' } else { x }).collect();
                if code.len() > 2 && code.first() == Some(&' ') && code.last() == Some(&' ') && code.iter().any(|&x| !js_ws(x)) {
                    code = sub(&code, 1, code.len() - 1).to_vec();
                }
                push_run(&mut out, marks, &code.iter().collect::<String>(), true);
                i = found + n;
            } else {
                buf.extend(sub(s, i, i + n));
                i += n;
            }
            continue;
        }
        if depth <= MAX_EMPHASIS_DEPTH && !in_link && (c == '[' || (c == '!' && at(s, i + 1) == Some('['))) {
            let img = c == '!';
            if let Some(l) = md_link(s, if img { i + 1 } else { i }, &matches) {
                flush_buf!();
                if img {
                    let mut src = safe_src(&l.url, opts);
                    if let Some(x) = &src {
                        if !bud.take(x) {
                            src = None;
                        }
                    }
                    let alt = cut(js_trim(&collapse(&clean(&l.text.iter().collect::<String>()))), 500);
                    if let Some(src) = src {
                        out.push(MdItem::Image(if alt.is_empty() { json!({"type": "image", "src": src, "decorative": true}) } else { json!({"type": "image", "src": src, "alt": alt}) }));
                    } else if !alt.is_empty() {
                        push_run(&mut out, marks, &alt, false);
                    }
                } else {
                    let href = safe_href(&l.url);
                    let inner: Vec<In> = md_inline(l.text, marks, opts, bud, depth + 1, true).into_iter().filter_map(|x| if let MdItem::Inline(n) = x { Some(n) } else { None }).collect();
                    match href {
                        Some(href) if !inner.is_empty() => out.push(MdItem::Inline(In::Link { href, inner: inner.into_iter().take(MAX_LINK_INNER).collect() })),
                        _ => out.extend(inner.into_iter().map(MdItem::Inline)),
                    }
                }
                i = l.end;
                continue;
            }
        }
        if c == '<' && !in_link {
            // <https://...> or <mailto:...>: no whitespace, `<` or `>` inside, within the next 2100 characters
            let wend = s.len().min(i + MAX_LINK_SCAN);
            let win = sub(s, i, wend);
            let plen = if ci_starts(win, 1, "https://") {
                8
            } else if ci_starts(win, 1, "http://") {
                7
            } else if ci_starts(win, 1, "mailto:") {
                7
            } else {
                0
            };
            if plen > 0 {
                let mut k = 1 + plen;
                while win.get(k).is_some_and(|&x| !js_ws(x) && x != '<' && x != '>') {
                    k += 1;
                }
                if k > 1 + plen && win.get(k) == Some(&'>') {
                    let url: String = sub(win, 1, k).iter().collect();
                    if let Some(href) = safe_href(&url) {
                        flush_buf!();
                        let mut r = marks.clone();
                        r.text = cut(&clean(&url), MAX_TEXT);
                        out.push(MdItem::Inline(In::Link { href, inner: vec![In::Run(r)] }));
                        i += k + 1;
                        continue;
                    }
                }
            }
        }
        if (c == '*' || c == '_' || c == '~') && depth <= MAX_EMPHASIS_DEPTH {
            let n = run_len(s, i, c);
            let before = if i > 0 { at(s, i - 1).unwrap_or(' ') } else { ' ' };
            let after = at(s, i + n).unwrap_or(' ');
            // how many of the run open one: ~~ strikes; ** bolds; *** bolds and italicises; * italicises
            let len = if c == '~' { if n >= 2 { 2 } else { 0 } } else if n >= 3 { 3 } else { n };
            let can_open = len > 0 && !js_ws(after) && (c != '_' || !is_ascii_alnum(before));
            if can_open {
                let mut close: Option<usize> = None;
                if !no_close.contains(&(c, len)) {
                    let mut j = i + len;
                    while j < s.len() {
                        let Some(d) = at(s, j) else { break };
                        if d == '\\' {
                            j += 2;
                            continue;
                        }
                        if d == '`' {
                            let m = run_len(s, j, '`');
                            j = match find_ticks(s, m, j + m) {
                                Some(e) => e + m,
                                None => j + m,
                            };
                            continue;
                        }
                        if d == c && run_len(s, j, c) >= len && j > i + len && !at(s, j - 1).is_some_and(js_ws) {
                            let run = run_len(s, j, c);
                            if (len < 3 && run > len && c != '~') || (c == '_' && is_ascii_alnum(at(s, j + run).unwrap_or(' '))) {
                                j += run;
                                continue;
                            }
                            close = Some(j);
                            break;
                        }
                        j += 1;
                    }
                    if close.is_none() {
                        no_close.insert((c, len));
                    }
                }
                if let Some(close) = close {
                    flush_buf!();
                    let mut inner = marks.clone();
                    if c == '~' {
                        inner.strike = true;
                    } else {
                        if len >= 2 {
                            inner.bold = true;
                        }
                        if len != 2 {
                            inner.italic = true;
                        }
                    }
                    out.extend(md_inline(sub(s, i + len, close), &inner, opts, bud, depth + 1, in_link));
                    i = close + len;
                    continue;
                }
            }
            buf.extend(sub(s, i, i + n));
            i += n;
            continue;
        }
        buf.push(c);
        i += 1;
    }
    flush_buf!();
    out
}

// the block patterns of the twin, each written out as a scan

/// The spaces before a marker: at most three (` {0,3}`).
fn indent3(l: &[char]) -> Option<usize> {
    let k = run_len(l, 0, ' ');
    if k <= 3 { Some(k) } else { None }
}
/// `^ {0,3}[-*_]([ \t]*same){2,}[ \t]*$`
fn is_hr(l: &[char]) -> bool {
    let Some(k) = indent3(l) else { return false };
    let Some(ch) = at(l, k).filter(|c| matches!(c, '-' | '*' | '_')) else { return false };
    let rest = tail(l, k + 1);
    rest.iter().all(|&c| c == ch || blank(c)) && rest.iter().filter(|&&c| c == ch).count() >= 2
}
/// `^ {0,3}(```+|~~~+)`: the run.
fn fence_of(l: &[char]) -> Option<(char, usize)> {
    let k = indent3(l)?;
    let ch = at(l, k).filter(|c| matches!(c, '`' | '~'))?;
    let n = run_len(l, k, ch);
    if n >= 3 { Some((ch, n)) } else { None }
}
fn is_quote(l: &[char]) -> bool {
    indent3(l).is_some_and(|k| at(l, k) == Some('>'))
}
/// `^ {0,3}> ?` removed.
fn unquote(l: &[char]) -> Vec<char> {
    let k = indent3(l).unwrap_or(0);
    let mut from = k + 1;
    if at(l, from) == Some(' ') {
        from += 1;
    }
    tail(l, from).to_vec()
}
/// `^ {0,3}(#{1,6})(?:[ \t]+(.*?))?(?:[ \t]+#+)?[ \t]*$`: the level and the text.
fn heading_of(l: &[char]) -> Option<(usize, Vec<char>)> {
    let k = indent3(l)?;
    let hashes = run_len(l, k, '#');
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = tail(l, k + hashes);
    if rest.is_empty() {
        return Some((hashes, Vec::new()));
    }
    if !blank(rest[0]) || rest.iter().any(|&c| terminator(c)) {
        return None;
    }
    let skip = rest.iter().take_while(|&&c| blank(c)).count();
    let t = tail(rest, skip);
    // the text is the shortest prefix whose remainder is an optional blanks-and-hashes closer plus blanks
    let mut e1 = t.len();
    while e1 > 0 && t.get(e1 - 1).is_some_and(|&c| blank(c)) {
        e1 -= 1;
    }
    let mut h0 = e1;
    while h0 > 0 && t.get(h0 - 1) == Some(&'#') {
        h0 -= 1;
    }
    let mut b0 = h0;
    while b0 > 0 && t.get(b0 - 1).is_some_and(|&c| blank(c)) {
        b0 -= 1;
    }
    let end = if h0 < e1 && b0 < h0 { b0 } else { e1 };
    Some((hashes, sub(t, 0, end).to_vec()))
}

struct Marker {
    indent: usize,
    num_len: usize,
    num: u64,
    rest_from: usize,
}
/// `^( {0,3})([-*+])[ \t]+(.*)$`
fn bullet(l: &[char]) -> Option<Marker> {
    let k = indent3(l)?;
    at(l, k).filter(|c| matches!(c, '-' | '*' | '+'))?;
    marker_tail(l, k, k + 1, 0, 0)
}
/// `^( {0,3})([0-9]{1,9})[.)][ \t]+(.*)$`
fn ordered(l: &[char]) -> Option<Marker> {
    let k = indent3(l)?;
    let digits = tail(l, k).iter().take_while(|c| c.is_ascii_digit()).count();
    if !(1..=9).contains(&digits) || !matches!(at(l, k + digits), Some('.' | ')')) {
        return None;
    }
    let num: u64 = sub(l, k, k + digits).iter().collect::<String>().parse().ok()?;
    marker_tail(l, k, k + digits + 1, digits, num)
}
fn marker_tail(l: &[char], indent: usize, after: usize, num_len: usize, num: u64) -> Option<Marker> {
    let blanks = tail(l, after).iter().take_while(|&&c| blank(c)).count();
    if blanks == 0 {
        return None;
    }
    let rest_from = after + blanks;
    if tail(l, rest_from).iter().any(|&c| terminator(c)) {
        return None;
    }
    Some(Marker { indent, num_len, num, rest_from })
}

fn starts_block(l: &[char]) -> bool {
    if heading_of(l).is_some() || fence_of(l).is_some() || is_hr(l) || is_quote(l) || bullet(l).is_some() {
        return true;
    }
    ordered(l).is_some_and(|m| m.num == 1 && m.num_len == 1)
}
fn is_blank_line(l: &[char]) -> bool {
    l.iter().all(|&c| js_ws(c))
}
fn indent_of(l: &[char]) -> usize {
    l.iter().take_while(|&&c| js_ws(c)).count()
}
fn trim_chars(l: &[char]) -> Vec<char> {
    let a = l.iter().position(|&c| !js_ws(c)).unwrap_or(l.len());
    let b = l.iter().rposition(|&c| !js_ws(c)).map_or(a, |p| p + 1);
    sub(l, a, b).to_vec()
}

struct Counter {
    nodes: usize,
    max: usize,
}
impl Counter {
    fn take(&mut self, n: usize) -> bool {
        if self.nodes + n > self.max {
            return false;
        }
        self.nodes += n;
        true
    }
}

fn md_paragraph(text: &[char], opts: &RichTextOptions, bud: &mut ImageBudget, blocks: &mut Vec<Value>, ctr: &mut Counter, level: Option<usize>) {
    // two spaces or a backslash before a newline: a hard break; other newlines: a space
    let mut a: Vec<char> = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if at(text, i) == Some(' ') {
            let run = run_len(text, i, ' ');
            if run >= 2 && at(text, i + run) == Some('\n') {
                a.push('\u{1}');
                i += run + 1;
            } else {
                a.extend(sub(text, i, i + run));
                i += run;
            }
        } else {
            a.extend(at(text, i));
            i += 1;
        }
    }
    let mut b: Vec<char> = Vec::with_capacity(a.len());
    let mut i = 0;
    while i < a.len() {
        if at(&a, i) == Some('\\') && at(&a, i + 1) == Some('\n') {
            b.push('\u{1}');
            i += 2;
        } else {
            b.push(if a[i] == '\n' { ' ' } else { a[i] });
            i += 1;
        }
    }
    let prepared = trim_chars(&b);
    let mut run: Vec<In> = Vec::new();
    let end = |run: &mut Vec<In>, ctr: &mut Counter, blocks: &mut Vec<Value>| {
        let inline = finish(std::mem::take(run));
        if !inline.is_empty() && ctr.take(nodes_of(&inline)) {
            blocks.push(match level {
                Some(level) => json!({"type": "heading", "level": level.min(3), "inline": inline}),
                None => json!({"type": "paragraph", "inline": inline}),
            });
        }
    };
    for it in md_inline(&prepared, &Run::default(), opts, bud, 0, false) {
        match it {
            MdItem::Inline(n) => run.push(n),
            MdItem::Image(img) => {
                end(&mut run, ctr, blocks);
                if ctr.take(1) {
                    blocks.push(img);
                }
            }
        }
    }
    end(&mut run, ctr, blocks);
}

fn md_blocks(lines: &[Vec<char>], opts: &RichTextOptions, bud: &mut ImageBudget, ctr: &mut Counter, depth: usize) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let can_nest = depth < DEPTH;
    // the first non-blank line at or after each index
    let mut next_nb = vec![lines.len(); lines.len() + 1];
    for k in (0..lines.len()).rev() {
        next_nb[k] = if lines.get(k).is_some_and(|l| is_blank_line(l)) { next_nb[k + 1] } else { k };
    }
    let mut i = 0;
    while i < lines.len() && ctr.nodes < ctr.max {
        let Some(line) = lines.get(i) else { break };
        if is_blank_line(line) {
            i += 1;
            continue;
        }
        if let Some((fch, flen)) = fence_of(line) {
            let mut body: Vec<&Vec<char>> = Vec::new();
            i += 1;
            while let Some(l) = lines.get(i) {
                let t = trim_chars(l);
                if t.len() >= flen && t.iter().all(|&ch| ch == fch) {
                    break;
                }
                body.push(l);
                i += 1;
            }
            i += 1;
            let mut inline: Vec<In> = Vec::new();
            for (k, l) in body.iter().enumerate() {
                if k > 0 {
                    inline.push(In::Br);
                }
                if !l.is_empty() {
                    inline.push(In::Run(Run { text: cut(&clean(&l.iter().collect::<String>()), MAX_TEXT), code: true, ..Run::default() }));
                }
            }
            let n = finish(inline);
            if !n.is_empty() && ctr.take(nodes_of(&n)) {
                out.push(json!({"type": "paragraph", "inline": n}));
            }
            continue;
        }
        if is_hr(line) {
            if ctr.take(1) {
                out.push(json!({"type": "divider"}));
            }
            i += 1;
            continue;
        }
        if let Some((level, text)) = heading_of(line) {
            md_paragraph(&text, opts, bud, &mut out, ctr, Some(level.min(3)));
            i += 1;
            continue;
        }
        if can_nest && is_quote(line) {
            let mut inner: Vec<Vec<char>> = Vec::new();
            while let Some(l) = lines.get(i).filter(|l| is_quote(l)) {
                inner.push(unquote(l));
                i += 1;
            }
            if ctr.take(1) {
                let blocks = md_blocks(&inner, opts, bud, ctr, depth + 1);
                if !blocks.is_empty() {
                    out.push(json!({"type": "quote", "blocks": blocks}));
                }
            }
            continue;
        }
        let bm = bullet(line);
        let om = if bm.is_some() { None } else { ordered(line) };
        if can_nest && (bm.is_some() || om.is_some()) {
            let is_ordered = om.is_some();
            let marker = |l: &[char]| if is_ordered { ordered(l) } else { bullet(l) };
            let start = om.as_ref().map(|m| m.num);
            let mut items: Vec<Vec<Value>> = Vec::new();
            while let Some(m) = lines.get(i).and_then(|l| marker(l)) {
                let content_indent = m.indent + if is_ordered { m.num_len + 1 } else { 1 } + 1;
                let mut body: Vec<Vec<char>> = vec![tail(lines.get(i).map_or(&[], Vec::as_slice), m.rest_from).to_vec()];
                i += 1;
                while let Some(l) = lines.get(i) {
                    if is_blank_line(l) {
                        let k = next_nb.get(i).copied().unwrap_or(lines.len());
                        if lines.get(k).is_some_and(|nl| indent_of(nl) >= content_indent) {
                            body.push(Vec::new());
                            i += 1;
                            continue;
                        }
                        break;
                    }
                    if indent_of(l) >= content_indent {
                        body.push(tail(l, content_indent).to_vec());
                    } else if !body.last().is_some_and(Vec::is_empty) && !starts_block(l) {
                        body.push(trim_chars(l));
                    } else {
                        break;
                    }
                    i += 1;
                }
                if items.len() < MAX_ITEMS && ctr.take(1) {
                    items.push(md_blocks(&body, opts, bud, ctr, depth + 1));
                }
                let k = next_nb.get(i).copied().unwrap_or(lines.len());
                if k > i && lines.get(k).is_some_and(|l| marker(l).is_some()) {
                    i = k;
                }
            }
            if !items.is_empty() && ctr.take(1) {
                let items: Vec<Value> = items.into_iter().map(|b| json!({"blocks": b})).collect();
                out.push(if is_ordered {
                    match start {
                        Some(st) if st != 1 => json!({"type": "numberedList", "items": items, "start": st}),
                        _ => json!({"type": "numberedList", "items": items}),
                    }
                } else {
                    json!({"type": "bulletList", "items": items})
                });
            }
            continue;
        }
        let first_from = run_len(line, 0, ' ').min(3);
        let mut para: Vec<char> = tail(line, first_from).to_vec();
        i += 1;
        while let Some(l) = lines.get(i) {
            let stop = is_blank_line(l) || if can_nest { starts_block(l) } else { heading_of(l).is_some() || fence_of(l).is_some() || is_hr(l) };
            if stop {
                break;
            }
            para.push('\n');
            para.extend(tail(l, run_len(l, 0, ' ')));
            i += 1;
        }
        md_paragraph(&para, opts, bud, &mut out, ctr, None);
    }
    out
}

/// Markdown to rich text: headings (`#`), paragraphs, bold, italic, strike, code, links, images, quotes,
/// bullet and numbered lists, rules and fenced code. Raw HTML in it is shown as text, never read as
/// markup; tables and setext headings are not converted. The result is `{"blocks": [...]}`.
pub fn markdown_to_richtext(md: &str, opts: &RichTextOptions) -> Value {
    let input: Vec<char> = md.chars().take(MAX_INPUT).collect();
    let mut norm: Vec<char> = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        match input[i] {
            '\r' => {
                norm.push('\n');
                if at(&input, i + 1) == Some('\n') {
                    i += 1;
                }
            }
            '\t' => norm.extend([' ', ' ', ' ', ' ']),
            c => norm.push(c),
        }
        i += 1;
    }
    let lines: Vec<Vec<char>> = norm.split(|&c| c == '\n').map(|l| l.iter().copied().filter(|&c| !stripped(c as u32)).collect()).collect();
    let mut ctr = Counter { nodes: 0, max: node_ceiling(opts) };
    let blocks = md_blocks(&lines, opts, &mut ImageBudget::new(), &mut ctr, 1);
    json!({"blocks": blocks})
}

// --- the limits the schema can't say ---------------------------------------------------------------------

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}
fn is_data_image(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("data:image/") else { return false };
    ["png", "jpeg", "gif", "webp"].iter().any(|k| {
        rest.strip_prefix(k).and_then(|r| r.strip_prefix(";base64,")).is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=')))
    })
}

struct LimitState {
    out: Vec<Problem>,
    nodes: usize,
    images: usize,
    data: usize,
    too_deep: bool,
}

impl LimitState {
    /// Counts the inline nodes of a list and the ones in links, without recursion.
    fn inline(&mut self, list: Option<&Value>) {
        let mut stack: Vec<&Value> = Vec::new();
        stack.extend(list);
        while let Some(l) = stack.pop() {
            let Some(arr) = l.as_array() else { continue };
            self.nodes += arr.len();
            for n in arr {
                if n.get("type").and_then(Value::as_str) == Some("link") {
                    stack.extend(n.get("inline"));
                }
            }
        }
    }
    fn blocks(&mut self, list: Option<&Value>, p: &str, depth: usize) {
        let Some(list) = list.and_then(Value::as_array) else { return };
        if depth > DEPTH {
            if !self.too_deep {
                self.out.push(Problem { path: p.to_string(), message: format!("rich text blocks nested deeper than {DEPTH}") });
            }
            self.too_deep = true;
            return;
        }
        self.nodes += list.len();
        for (i, b) in list.iter().enumerate() {
            let Some(b) = b.as_object() else { continue };
            let q = format!("{p}/{i}");
            match b.get("type").and_then(Value::as_str) {
                Some("paragraph" | "heading") => self.inline(b.get("inline")),
                Some("quote") => self.blocks(b.get("blocks"), &format!("{q}/blocks"), depth + 1),
                Some("bulletList" | "numberedList") => {
                    if let Some(items) = b.get("items").and_then(Value::as_array) {
                        self.nodes += items.len();
                        for (j, it) in items.iter().enumerate() {
                            if let Some(it) = it.as_object() {
                                self.blocks(it.get("blocks"), &format!("{q}/items/{j}/blocks"), depth + 1);
                            }
                        }
                    }
                }
                Some("table") => {
                    let rows = b.get("rows").and_then(Value::as_array);
                    for r in b.get("header").into_iter().chain(rows.into_iter().flatten()) {
                        let Some(r) = r.as_array() else { continue };
                        self.nodes += r.len();
                        for c in r {
                            if let Some(c) = c.as_object() {
                                self.inline(c.get("inline"));
                            }
                        }
                    }
                }
                Some("image") => {
                    self.images += 1;
                    if let Some(src) = b.get("src").and_then(Value::as_str).filter(|s| s.starts_with("data:")) {
                        let len = src.encode_utf16().count();
                        if !is_data_image(src) {
                            self.out.push(Problem { path: format!("{q}/src"), message: "a data: image is png, jpeg, gif or webp in base64".into() });
                        }
                        if len > DATA_IMAGE {
                            self.out.push(Problem { path: format!("{q}/src"), message: format!("a data: image of more than {DATA_IMAGE} characters") });
                        }
                        self.data += len;
                    }
                    if !truthy(b.get("alt")) && b.get("decorative") != Some(&Value::Bool(true)) {
                        self.out.push(Problem { path: q.clone(), message: "an image needs alt (or decorative: true)".into() });
                    }
                }
                _ => {}
            }
        }
    }
}

/// What the schema can't say about a literal rich text document (nodes, depth, bytes, images).
/// `path` is where the document is.
pub(crate) fn limits(content: &Value, path: &str) -> Vec<Problem> {
    let Some(map) = content.as_object() else { return Vec::new() };
    let mut st = LimitState { out: Vec::new(), nodes: 0, images: 0, data: 0, too_deep: false };
    if serde_json::to_string(content).map_or(0, |s| s.len()) > BYTES {
        st.out.push(Problem { path: path.to_string(), message: format!("rich text larger than {BYTES} bytes") });
    }
    st.blocks(map.get("blocks"), &format!("{path}/blocks"), 1);
    if st.nodes > NODES {
        st.out.push(Problem { path: path.to_string(), message: format!("more than {NODES} rich text nodes") });
    }
    if st.images > IMAGES {
        st.out.push(Problem { path: path.to_string(), message: format!("more than {IMAGES} images in one rich text") });
    }
    if st.data > DATA_TOTAL {
        st.out.push(Problem { path: path.to_string(), message: format!("data: images beyond {DATA_TOTAL} characters in all") });
    }
    st.out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn messages(c: &Value) -> Vec<String> {
        limits(c, "/body/content").into_iter().map(|p| p.message).collect()
    }

    #[test]
    fn limits_say_what_the_schema_cant() {
        assert!(messages(&json!({"blocks": [{"type": "paragraph", "inline": ["x"]}]})).is_empty());
        assert_eq!(messages(&json!({"blocks": [{"type": "image", "src": "/a.png"}]})), ["an image needs alt (or decorative: true)"]);
        let mut b = json!({"type": "paragraph", "inline": ["x"]});
        for _ in 0..12 {
            b = json!({"type": "quote", "blocks": [b]});
        }
        assert_eq!(messages(&json!({"blocks": [b]})), ["rich text blocks nested deeper than 8"]);
        let images: Vec<Value> = (0..51).map(|i| json!({"type": "image", "src": format!("/a/{i}.png"), "decorative": true})).collect();
        assert_eq!(messages(&json!({"blocks": images})), ["more than 50 images in one rich text"]);
        let many: Vec<Value> = (0..2001).map(|_| json!({"type": "divider"})).collect();
        assert_eq!(messages(&json!({"blocks": many})), ["more than 2000 rich text nodes"]);
        let r = messages(&json!({"blocks": [{"type": "image", "src": "data:image/png;base64,@@@", "alt": "x"}]}));
        assert_eq!(r, ["a data: image is png, jpeg, gif or webp in base64"]);
        assert!(messages(&json!({"blocks": [{"type": "paragraph", "inline": ["a".repeat(210 * 1024)]}]})).iter().any(|m| m.starts_with("rich text larger than")));
    }
}
