//! iCalendar (RFC 5545) as a tree that keeps everything it doesn't understand, so a file the
//! iPhone wrote comes back out with its own properties after the web changed its title.
use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Prop {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub value: String,
}

impl Prop {
    pub fn new(name: &str, value: &str) -> Self {
        Prop { name: name.into(), params: vec![], value: value.into() }
    }
    pub fn param(&self, k: &str) -> Option<&str> {
        self.params.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str())
    }
    pub fn with_param(mut self, k: &str, v: &str) -> Self {
        self.params.retain(|(n, _)| !n.eq_ignore_ascii_case(k));
        self.params.push((k.into(), v.into()));
        self
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Comp {
    pub name: String,
    pub props: Vec<Prop>,
    pub comps: Vec<Comp>,
}

impl Comp {
    pub fn new(name: &str) -> Self {
        Comp { name: name.into(), ..Default::default() }
    }
    pub fn prop(&self, n: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.name.eq_ignore_ascii_case(n))
    }
    pub fn props_named<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a Prop> + 'a {
        self.props.iter().filter(move |p| p.name.eq_ignore_ascii_case(n))
    }
    /// The unescaped text of a property.
    pub fn text(&self, n: &str) -> Option<String> {
        self.prop(n).map(|p| unescape(&p.value))
    }
    /// Replaces every property of this name with one (or removes them with `None`).
    pub fn set(&mut self, p: Option<Prop>, name: &str) {
        let at = self.props.iter().position(|x| x.name.eq_ignore_ascii_case(name));
        self.props.retain(|x| !x.name.eq_ignore_ascii_case(name));
        if let Some(p) = p {
            match at {
                Some(i) if i <= self.props.len() => self.props.insert(i, p),
                _ => self.props.push(p),
            }
        }
    }
    pub fn set_text(&mut self, name: &str, v: &str) {
        if v.is_empty() {
            self.set(None, name);
        } else {
            self.set(Some(Prop::new(name, &escape(v))), name);
        }
    }
    pub fn remove(&mut self, name: &str) {
        self.set(None, name);
    }
}

pub fn unescape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') | Some('N') => o.push('\n'),
                Some(x) => o.push(x),
                None => {}
            }
        } else {
            o.push(c);
        }
    }
    o
}

pub fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace('\n', "\\n")
}

/// Parses one or more top-level components (normally one VCALENDAR).
pub fn parse(text: &str) -> Result<Vec<Comp>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // unfold: a line starting with a space or tab continues the previous one
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let l = raw.strip_suffix('\r').unwrap_or(raw);
        if (l.starts_with(' ') || l.starts_with('\t')) && !lines.is_empty() {
            lines.last_mut().unwrap().push_str(&l[1..]);
        } else if !l.is_empty() {
            lines.push(l.to_string());
        }
    }
    let mut stack: Vec<Comp> = Vec::new();
    let mut out = Vec::new();
    for l in lines {
        let p = parse_line(&l).ok_or_else(|| format!("a line without a value: {}", l.chars().take(40).collect::<String>()))?;
        if p.name.eq_ignore_ascii_case("BEGIN") {
            stack.push(Comp::new(&p.value.to_ascii_uppercase()));
        } else if p.name.eq_ignore_ascii_case("END") {
            let c = stack.pop().ok_or("END without BEGIN")?;
            if !c.name.eq_ignore_ascii_case(&p.value) {
                return Err(format!("END:{} closes {}", p.value, c.name));
            }
            match stack.last_mut() {
                Some(parent) => parent.comps.push(c),
                None => out.push(c),
            }
        } else {
            stack.last_mut().ok_or("a property outside any component")?.props.push(p);
        }
    }
    if !stack.is_empty() {
        return Err("a component isn't closed".into());
    }
    Ok(out)
}

fn parse_line(l: &str) -> Option<Prop> {
    // name *(;param=value) : value, where param values may be quoted (and hold ; or :)
    let mut i = 0;
    let b = l.as_bytes();
    while i < b.len() && b[i] != b';' && b[i] != b':' {
        i += 1;
    }
    let name = l[..i].to_ascii_uppercase();
    let mut params = Vec::new();
    while i < b.len() && b[i] == b';' {
        i += 1;
        let ks = i;
        while i < b.len() && b[i] != b'=' && b[i] != b':' && b[i] != b';' {
            i += 1;
        }
        let k = l[ks..i].to_ascii_uppercase();
        let mut v = String::new();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            loop {
                if i < b.len() && b[i] == b'"' {
                    let s = i + 1;
                    i = s;
                    while i < b.len() && b[i] != b'"' {
                        i += 1;
                    }
                    v.push_str(&l[s..i.min(l.len())]);
                    i += 1;
                } else {
                    let s = i;
                    while i < b.len() && b[i] != b';' && b[i] != b':' && b[i] != b',' {
                        i += 1;
                    }
                    v.push_str(&l[s..i.min(l.len())]);
                }
                if i < b.len() && b[i] == b',' {
                    v.push(',');
                    i += 1;
                    continue;
                }
                break;
            }
        }
        params.push((k, v));
    }
    if i >= b.len() || b[i] != b':' {
        return None;
    }
    Some(Prop { name, params, value: l[i + 1..].to_string() })
}

/// Writes components back out, CRLF line ends, folded at 75 octets.
pub fn write(comps: &[Comp]) -> String {
    let mut o = String::new();
    for c in comps {
        write_comp(c, &mut o);
    }
    o
}

fn write_comp(c: &Comp, o: &mut String) {
    fold(&format!("BEGIN:{}", c.name), o);
    for p in &c.props {
        let mut l = p.name.clone();
        for (k, v) in &p.params {
            l.push(';');
            l.push_str(k);
            l.push('=');
            if v.contains([';', ':', ',']) && !v.contains('"') {
                l.push('"');
                l.push_str(v);
                l.push('"');
            } else {
                l.push_str(v);
            }
        }
        l.push(':');
        l.push_str(&p.value);
        fold(&l, o);
    }
    for k in &c.comps {
        write_comp(k, o);
    }
    fold(&format!("END:{}", c.name), o);
}

fn fold(l: &str, o: &mut String) {
    let mut n = 0;
    for ch in l.chars() {
        let w = ch.len_utf8();
        if n + w > 75 {
            o.push_str("\r\n ");
            n = 1;
        }
        o.push(ch);
        n += w;
    }
    o.push_str("\r\n");
}

// ---------- times ----------

/// A DTSTART, DTEND, DUE or RECURRENCE-ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Date(NaiveDate),
    /// a moment, and the zone it was written in (None: UTC or floating)
    At(DateTime<Utc>, Option<Tz>),
}

impl When {
    pub fn utc(&self) -> DateTime<Utc> {
        match self {
            When::Date(d) => Utc.from_utc_datetime(&d.and_hms_opt(0, 0, 0).unwrap()),
            When::At(t, _) => *t,
        }
    }
    pub fn is_date(&self) -> bool {
        matches!(self, When::Date(_))
    }
    pub fn tz(&self) -> Option<Tz> {
        match self {
            When::At(_, tz) => *tz,
            _ => None,
        }
    }
    /// For the API: `YYYY-MM-DD` or RFC 3339 UTC.
    pub fn api(&self) -> String {
        match self {
            When::Date(d) => d.format("%Y-%m-%d").to_string(),
            When::At(t, _) => t.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        }
    }
    /// The property (`DTSTART;TZID=…:…`, `DTSTART;VALUE=DATE:…`).
    pub fn prop(&self, name: &str) -> Prop {
        match self {
            When::Date(d) => Prop::new(name, &d.format("%Y%m%d").to_string()).with_param("VALUE", "DATE"),
            When::At(t, Some(tz)) => Prop::new(name, &t.with_timezone(tz).format("%Y%m%dT%H%M%S").to_string()).with_param("TZID", tz.name()),
            When::At(t, None) => Prop::new(name, &t.format("%Y%m%dT%H%M%SZ").to_string()),
        }
    }
}

/// A zone named by a TZID: IANA names, and the `/mozilla.org/…/Europe/Paris` style prefixes.
pub fn zone(tzid: &str) -> Option<Tz> {
    let t = tzid.trim_matches('"');
    if let Ok(z) = t.parse::<Tz>() {
        return Some(z);
    }
    // a prefixed IANA name: try the last two or three parts
    let parts: Vec<&str> = t.split('/').filter(|s| !s.is_empty()).collect();
    for n in [3, 2] {
        if parts.len() >= n
            && let Ok(z) = parts[parts.len() - n..].join("/").parse::<Tz>()
        {
            return Some(z);
        }
    }
    windows_zone(t)
}

/// The Windows zone names Outlook writes, for the common ones.
fn windows_zone(n: &str) -> Option<Tz> {
    let iana = match n {
        "Eastern Standard Time" => "America/New_York",
        "Central Standard Time" => "America/Chicago",
        "Mountain Standard Time" => "America/Denver",
        "Pacific Standard Time" => "America/Los_Angeles",
        "GMT Standard Time" => "Europe/London",
        "Romance Standard Time" => "Europe/Paris",
        "W. Europe Standard Time" => "Europe/Berlin",
        "Central European Standard Time" => "Europe/Warsaw",
        "Morocco Standard Time" => "Africa/Casablanca",
        "Tokyo Standard Time" => "Asia/Tokyo",
        "AUS Eastern Standard Time" => "Australia/Sydney",
        "UTC" => "UTC",
        _ => return None,
    };
    iana.parse().ok()
}

/// Reads a date or date-time value; `tz` from TZID (a floating time is taken as `floating`'s zone,
/// else UTC).
pub fn parse_when(value: &str, tzid: Option<&str>, value_type: Option<&str>, floating: Option<Tz>) -> Option<When> {
    let v = value.trim();
    if value_type.is_some_and(|t| t.eq_ignore_ascii_case("DATE")) || (v.len() == 8 && !v.contains('T')) {
        return NaiveDate::parse_from_str(&v[..8.min(v.len())], "%Y%m%d").ok().map(When::Date);
    }
    if let Some(u) = v.strip_suffix('Z') {
        let n = NaiveDateTime::parse_from_str(u, "%Y%m%dT%H%M%S").ok()?;
        return Some(When::At(Utc.from_utc_datetime(&n), None));
    }
    let n = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?;
    let tz = tzid.and_then(zone).or(floating);
    match tz {
        Some(z) => {
            let local = z.from_local_datetime(&n).earliest().or_else(|| z.from_local_datetime(&(n + chrono::Duration::hours(1))).earliest())?;
            Some(When::At(local.with_timezone(&Utc), Some(z)))
        }
        None => Some(When::At(Utc.from_utc_datetime(&n), None)),
    }
}

pub fn when_of(p: &Prop) -> Option<When> {
    parse_when(&p.value, p.param("TZID"), p.param("VALUE"), None)
}

/// All the dates of an EXDATE or RDATE property (comma-separated).
pub fn whens_of(p: &Prop) -> Vec<When> {
    p.value.split(',').filter_map(|v| parse_when(v, p.param("TZID"), p.param("VALUE"), None)).collect()
}

/// An API time: `YYYY-MM-DD` (a date) or RFC 3339.
pub fn parse_api(s: &str, tz: Option<Tz>) -> Option<When> {
    let s = s.trim();
    if s.len() == 10 {
        return NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().map(When::Date);
    }
    DateTime::parse_from_rfc3339(s).ok().map(|t| When::At(t.with_timezone(&Utc), tz))
}

/// An RFC 5545 DURATION (`-PT15M`, `P1D`, `P1W`) in seconds.
pub fn duration_secs(s: &str) -> Option<i64> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let s = s.strip_prefix('P')?;
    let mut total = 0i64;
    let mut num = String::new();
    let mut in_time = false;
    for c in s.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => num.push(c),
            _ => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                total += n * match (c, in_time) {
                    ('W', _) => 604_800,
                    ('D', _) => 86_400,
                    ('H', true) => 3600,
                    ('M', true) => 60,
                    ('S', true) => 1,
                    _ => return None,
                };
            }
        }
    }
    Some(if neg { -total } else { total })
}

pub fn duration_text(secs: i64) -> String {
    let (sign, s) = if secs < 0 { ("-", -secs) } else { ("", secs) };
    if s == 0 {
        return "PT0S".into();
    }
    if s % 86_400 == 0 {
        return format!("{sign}P{}D", s / 86_400);
    }
    let mut o = format!("{sign}PT");
    if s >= 3600 {
        o.push_str(&format!("{}H", s / 3600));
    }
    if s % 3600 >= 60 {
        o.push_str(&format!("{}M", (s % 3600) / 60));
    }
    if s % 60 > 0 {
        o.push_str(&format!("{}S", s % 60));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_unknown_properties_and_folds() {
        let src = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Apple Inc.//iOS//EN\r\nBEGIN:VEVENT\r\nUID:x\r\nX-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC\r\nATTENDEE;CN=\"Sam, Jr\";PARTSTAT=ACCEPTED:urn:x\r\nDESCRIPTION:a long line that goes on and on and on and on and on and on and on and\r\n  on until it folds\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let c = parse(src).unwrap();
        let ev = &c[0].comps[0];
        assert_eq!(ev.text("DESCRIPTION").unwrap(), "a long line that goes on and on and on and on and on and on and on and on until it folds");
        assert_eq!(ev.prop("ATTENDEE").unwrap().param("CN"), Some("Sam, Jr"));
        let out = write(&c);
        assert!(out.contains("X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC\r\n"));
        assert!(out.contains("ATTENDEE;CN=\"Sam, Jr\";PARTSTAT=ACCEPTED:urn:x"));
        assert!(out.lines().all(|l| l.len() <= 75));
        assert_eq!(parse(&out).unwrap(), c);
    }

    #[test]
    fn times() {
        let w = parse_when("20261204T100000", Some("America/Toronto"), None, None).unwrap();
        assert_eq!(w.api(), "2026-12-04T15:00:00Z");
        assert_eq!(w.prop("DTSTART").value, "20261204T100000");
        assert_eq!(parse_when("20261204", None, Some("DATE"), None).unwrap().api(), "2026-12-04");
        assert_eq!(zone("/mozilla.org/20050126_1/Europe/Paris"), Some(chrono_tz::Europe::Paris));
        assert_eq!(zone("Eastern Standard Time"), Some(chrono_tz::America::New_York));
        assert_eq!(duration_secs("-PT15M"), Some(-900));
        assert_eq!(duration_secs("-P1DT2H"), Some(-93_600));
        assert_eq!(duration_text(-900), "-PT15M");
        assert_eq!(duration_text(-86_400), "-P1D");
    }

    #[test]
    fn broken_files_are_refused() {
        assert!(parse("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nEND:VCALENDAR\r\n").is_err());
        assert!(parse("BEGIN:VCALENDAR\r\n").is_err());
        assert!(parse("SUMMARY:x\r\n").is_err());
    }
}
