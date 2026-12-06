//! vCard 2.1, 3.0 and 4.0 as lines: parsed without losing anything (a property this app doesn't
//! know stays as it was, so the phones' own `X-ABLabel`s, `X-ABUID`s and the like survive an edit
//! on the web) and written as 3.0, the version every phone's contacts app syncs.

/// One content line: `group.NAME;PARAM=v:value` (the value still escaped).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub group: Option<String>,
    /// upper case
    pub name: String,
    /// `(NAME upper case, value)`; `TYPE=HOME,VOICE` is two pairs
    pub params: Vec<(String, String)>,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    /// everything between BEGIN and END
    pub lines: Vec<Line>,
}

/// Lines with their folds undone (and quoted-printable soft breaks).
fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut qp_open = false;
    for raw in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        if qp_open {
            let last = out.last_mut().unwrap();
            last.push_str(raw);
            qp_open = raw.ends_with('=');
            if qp_open {
                last.pop();
            }
            continue;
        }
        if (raw.starts_with(' ') || raw.starts_with('\t')) && !out.is_empty() {
            out.last_mut().unwrap().push_str(&raw[1..]);
            continue;
        }
        if raw.is_empty() {
            continue;
        }
        let mut line = raw.to_string();
        if line.to_ascii_uppercase().contains("QUOTED-PRINTABLE") && line.ends_with('=') {
            line.pop();
            qp_open = true;
        }
        out.push(line);
    }
    out
}

fn qp_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'=' && i + 3 <= b.len() {
            if let (Some(h), Some(l)) = ((b[i + 1] as char).to_digit(16), (b[i + 2] as char).to_digit(16)) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_line(l: &str) -> Option<Line> {
    // the first `:` outside quotes ends the name and parameters
    let mut inq = false;
    let mut cut = None;
    for (i, c) in l.char_indices() {
        match c {
            '"' => inq = !inq,
            ':' if !inq => {
                cut = Some(i);
                break;
            }
            _ => {}
        }
    }
    let cut = cut?;
    let (head, value) = (&l[..cut], &l[cut + 1..]);
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut inq = false;
    for c in head.chars() {
        match c {
            '"' => {
                inq = !inq;
                cur.push(c);
            }
            ';' if !inq => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    parts.push(cur);
    let first = parts.remove(0);
    let (group, name) = match first.split_once('.') {
        Some((g, n)) => (Some(g.to_string()), n),
        None => (None, first.as_str()),
    };
    if name.is_empty() {
        return None;
    }
    let mut params = Vec::new();
    for p in parts {
        let (k, v) = match p.split_once('=') {
            Some((k, v)) => (k.trim().to_ascii_uppercase(), v.to_string()),
            None if !p.trim().is_empty() => ("TYPE".to_string(), p.trim().to_string()),
            None => continue,
        };
        for one in split_quoted(&v) {
            params.push((k.clone(), one));
        }
    }
    let mut value = value.to_string();
    if params.iter().any(|(k, v)| k == "ENCODING" && v.eq_ignore_ascii_case("QUOTED-PRINTABLE")) {
        value = qp_decode(&value);
        // decoded text has no escapes of its own that matter; keep what it says
    }
    Some(Line { group, name: name.to_ascii_uppercase(), params, value })
}

fn split_quoted(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut inq = false;
    for c in v.chars() {
        match c {
            '"' => inq = !inq,
            ',' if !inq => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// Every card in a file.
pub fn parse_all(text: &str) -> Vec<Card> {
    let text = text.trim_start_matches('\u{feff}');
    let mut cards = Vec::new();
    let mut cur: Option<Card> = None;
    for l in unfold(text) {
        let Some(line) = parse_line(&l) else { continue };
        match (line.name.as_str(), line.value.to_ascii_uppercase().as_str()) {
            ("BEGIN", "VCARD") => cur = Some(Card::default()),
            ("END", "VCARD") => {
                if let Some(c) = cur.take() {
                    cards.push(c);
                }
            }
            _ => {
                if let Some(c) = cur.as_mut() {
                    // VERSION is ours to write
                    if line.name != "VERSION" {
                        c.lines.push(line);
                    }
                }
            }
        }
    }
    cards
}

pub fn parse(text: &str) -> Result<Card, String> {
    parse_all(text).into_iter().next().ok_or_else(|| "not a vCard".to_string())
}

/// `a\nb\,c` → text.
pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(o) => out.push(o),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// A structured value (`N`, `ADR`, `ORG`): its `;`-parts, unescaped.
pub fn parts(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for c in raw.chars() {
        if esc {
            cur.push('\\');
            cur.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == ';' {
            out.push(unescape(&std::mem::take(&mut cur)));
        } else {
            cur.push(c);
        }
    }
    if esc {
        cur.push('\\');
    }
    out.push(unescape(&cur));
    out
}

/// A comma list (`CATEGORIES`), unescaped.
pub fn list(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for c in raw.chars() {
        if esc {
            cur.push('\\');
            cur.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == ',' {
            out.push(unescape(&std::mem::take(&mut cur)));
        } else {
            cur.push(c);
        }
    }
    out.push(unescape(&cur));
    out.into_iter().filter(|s| !s.is_empty()).collect()
}

impl Line {
    pub fn new(name: &str, value: String) -> Line {
        Line { group: None, name: name.into(), params: vec![], value }
    }
    pub fn with(mut self, k: &str, v: &str) -> Line {
        self.params.push((k.into(), v.into()));
        self
    }
    pub fn types(&self) -> Vec<String> {
        self.params.iter().filter(|(k, _)| k == "TYPE").map(|(_, v)| v.to_ascii_lowercase()).collect()
    }
    pub fn param(&self, k: &str) -> Option<&str> {
        self.params.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
    pub fn text(&self) -> String {
        unescape(&self.value)
    }
}

impl Card {
    pub fn get(&self, name: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.name == name)
    }
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Line> {
        self.lines.iter().filter(move |l| l.name == name)
    }
    pub fn text(&self, name: &str) -> String {
        self.get(name).map(|l| l.text()).unwrap_or_default()
    }
    /// The `X-ABLabel` that shares a line's group (`item1.X-ABLabel`).
    pub fn group_label(&self, l: &Line) -> Option<String> {
        let g = l.group.as_ref()?;
        self.lines.iter().find(|x| x.name == "X-ABLABEL" && x.group.as_ref() == Some(g)).map(|x| x.text())
    }
    /// Drops every line named one of `names`, and the `X-ABLabel`s of their groups.
    pub fn remove(&mut self, names: &[&str]) {
        let groups: Vec<String> = self.lines.iter().filter(|l| names.contains(&l.name.as_str())).filter_map(|l| l.group.clone()).collect();
        self.lines.retain(|l| !names.contains(&l.name.as_str()) && !(l.name == "X-ABLABEL" && l.group.as_ref().is_some_and(|g| groups.contains(g))));
    }
    /// A group name (`item7`) not used yet.
    pub fn next_group(&self) -> String {
        let max = self.lines.iter().filter_map(|l| l.group.as_deref()).filter_map(|g| g.strip_prefix("item")).filter_map(|n| n.parse::<u32>().ok()).max().unwrap_or(0);
        format!("item{}", max + 1)
    }
    pub fn uid(&self) -> Option<String> {
        self.get("UID").map(|l| l.text()).filter(|u| !u.trim().is_empty())
    }
}

fn fold(line: &str, out: &mut String) {
    let mut n = 0;
    for c in line.chars() {
        let w = c.len_utf8();
        if n + w > 75 {
            out.push_str("\r\n ");
            n = 1;
        }
        out.push(c);
        n += w;
    }
    out.push_str("\r\n");
}

fn param_text(v: &str) -> String {
    if v.contains([';', ':', ',']) { format!("\"{}\"", v.replace('"', "'")) } else { v.to_string() }
}

/// The card as a vCard 3.0 file.
pub fn write(c: &Card) -> String {
    let mut out = String::from("BEGIN:VCARD\r\nVERSION:3.0\r\n");
    for l in &c.lines {
        let mut s = String::new();
        if let Some(g) = &l.group {
            s.push_str(g);
            s.push('.');
        }
        s.push_str(&l.name);
        // TYPE=a,b as one parameter
        let mut types: Vec<&str> = Vec::new();
        for (k, v) in &l.params {
            if k == "TYPE" {
                types.push(v);
            } else {
                s.push(';');
                s.push_str(k);
                s.push('=');
                s.push_str(&param_text(v));
            }
        }
        if !types.is_empty() {
            s.push_str(";TYPE=");
            s.push_str(&types.iter().map(|t| param_text(t)).collect::<Vec<_>>().join(","));
        }
        s.push(':');
        s.push_str(&l.value);
        fold(&s, &mut out);
    }
    out.push_str("END:VCARD\r\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_what_phones_write() {
        let src = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Rivera;Sam;;;\r\nFN:Sam Rivera\r\nitem1.TEL;type=pref:+1 555\r\n 0100\r\nitem1.X-ABLabel:Cabin\r\nNOTE:a\\nb\\, c\r\nX-ABUID:ABC\\:ABPerson\r\nEND:VCARD\r\n";
        let c = parse(src).unwrap();
        assert_eq!(c.get("TEL").unwrap().value, "+1 5550100");
        assert_eq!(c.group_label(c.get("TEL").unwrap()).as_deref(), Some("Cabin"));
        assert_eq!(c.text("NOTE"), "a\nb, c");
        let again = parse(&write(&c)).unwrap();
        assert_eq!(c, again);
        assert!(write(&c).contains("X-ABUID:ABC\\:ABPerson"));
    }

    #[test]
    fn reads_old_cards() {
        let src = "BEGIN:VCARD\nVERSION:2.1\nN;CHARSET=UTF-8:Dupont;Zo\u{e9};;;\nTEL;CELL;VOICE:0102\nNOTE;ENCODING=QUOTED-PRINTABLE:caf=C3=A9=\n au lait\nEND:VCARD\n";
        let c = parse(src).unwrap();
        assert_eq!(c.get("TEL").unwrap().types(), ["cell", "voice"]);
        assert_eq!(c.text("NOTE"), "caf\u{e9} au lait");
    }

    #[test]
    fn folds_long_lines_on_characters() {
        let mut c = Card::default();
        c.lines.push(Line::new("NOTE", "\u{e9}".repeat(100)));
        let w = write(&c);
        assert!(w.lines().all(|l| l.len() <= 76));
        assert_eq!(parse(&w).unwrap().text("NOTE"), "\u{e9}".repeat(100));
    }

    #[test]
    fn splits_structured_values() {
        assert_eq!(parts("a\\;b;c;;d"), ["a;b", "c", "", "d"]);
        assert_eq!(list("Family,Work\\, team"), ["Family", "Work, team"]);
    }
}
