//! Questions in plain language, read with rules (no model: instant, no compute): who (named people),
//! where (place, region or country names in English, French or Arabic), when (years, months,
//! seasons, "last summer", "hier"...), and what kind (videos, favourites, screenshots, Live Photos).
//! What is left is what the photo should show, for the image model. "Sara à Rabat l'été dernier
//! plage" -> person Sara, place Rabat, summer of last year, and "plage".
use crate::scan::Ctx;
use anyhow::Result;
use serde::Serialize;
use std::sync::Mutex;

#[derive(Serialize, Clone, Debug, Default)]
pub struct Chip {
    pub kind: &'static str, // person | place | when | kind
    /// English text, for clients that don't format the values below themselves (the web and the
    /// phone do, in the person's language)
    pub label: String,
    /// the words of the question it came from (removing the chip removes them)
    pub source: String,
    /// what a `when` or `kind` chip is, to be worded by the client: when: today | yesterday | this_week |
    /// last_week | this_month | last_month | year | years | month | season; kind: video | favorite |
    /// screenshot | live
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    /// the last year of `years` (2019 to 2021)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year_to: Option<i32>,
    /// 1..12
    #[serde(skip_serializing_if = "Option::is_none")]
    pub month: Option<u32>,
    /// summer | winter | spring | autumn
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<&'static str>,
}

impl Chip {
    fn new(kind: &'static str, label: String, source: String) -> Self {
        Chip { kind, label, source, ..Default::default() }
    }
    fn code(mut self, code: &'static str) -> Self {
        self.code = Some(code);
        self
    }
    fn year(mut self, y: i32) -> Self {
        self.year = Some(y);
        self
    }
    fn month(mut self, m: u32) -> Self {
        self.month = Some(m);
        self
    }
    fn season(mut self, s: &'static str) -> Self {
        self.season = Some(s);
        self
    }
}

fn season_key(label: &str) -> &'static str {
    match label {
        "Summer" => "summer",
        "Winter" => "winter",
        "Spring" => "spring",
        _ => "autumn",
    }
}

#[derive(Default, Debug)]
pub struct Parsed {
    pub people: Vec<i64>,
    pub places: Vec<String>, // SQL conditions on the place row p
    pub ranges: Vec<(i64, i64)>, // local wall-clock seconds, [from, to)
    pub months: Vec<u32>,    // 1..12, any year
    pub kinds: Vec<&'static str>,
    pub rest: String,
    pub chips: Vec<Chip>,
}

impl Parsed {
    pub fn has_filters(&self) -> bool {
        !self.people.is_empty() || !self.places.is_empty() || !self.ranges.is_empty() || !self.months.is_empty() || !self.kinds.is_empty()
    }

    /// The SQL condition (on asset a) the filters add up to.
    pub fn sql(&self) -> String {
        let mut w = vec!["a.status='present'".to_string(), "a.hidden_part=0".to_string()];
        if !self.people.is_empty() {
            for p in &self.people {
                w.push(format!("a.id IN (SELECT asset_id FROM face WHERE person_id={p})"));
            }
        }
        if !self.places.is_empty() {
            w.push(format!("a.place_id IN (SELECT p.id FROM place p WHERE {})", self.places.join(" OR ")));
        }
        if !self.ranges.is_empty() {
            w.push(format!("({})", self.ranges.iter().map(|(f, t)| format!("(a.taken_at >= {f} AND a.taken_at < {t})")).collect::<Vec<_>>().join(" OR ")));
        }
        if !self.months.is_empty() {
            let list = self.months.iter().map(|m| format!("'{m:02}'")).collect::<Vec<_>>().join(",");
            w.push(format!("strftime('%m', a.taken_at, 'unixepoch') IN ({list}) AND a.taken_src != 'mtime'"));
        }
        for k in &self.kinds {
            w.push(match *k {
                "video" => "a.kind='video'".into(),
                "live" => "a.kind='live'".into(),
                "favorite" => "a.favorite=1".into(),
                "screenshot" => "EXISTS (SELECT 1 FROM file f WHERE f.asset_id=a.id AND f.role='main' AND f.folder LIKE 'Screenshots%')".into(),
                _ => "1".into(),
            });
        }
        w.join(" AND ")
    }
}

/// Byte spans of the words of a question: split on spaces and on apostrophes, hyphens and
/// punctuation ("l'été" is two words, "l" and "été").
fn tokens(text: &str) -> Vec<(usize, usize)> {
    let sep = |c: char| c.is_whitespace() || matches!(c, '\'' | '’' | '-' | ',' | '.' | '?' | '!' | '،' | '؟');
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices() {
        if sep(c) {
            if let Some(s) = start.take() {
                out.push((s, i));
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        out.push((s, text.len()));
    }
    out
}

/// Lower case, accents removed, apostrophes as spaces: how words are compared.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(|c| c.to_lowercase()) {
        out.push(match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'û' | 'ü' | 'ù' | 'ú' => 'u',
            'ç' => 'c',
            '\'' | '’' | '-' | ',' | '.' | '?' | '!' | '،' | '؟' => ' ',
            c => c,
        });
    }
    out
}

struct Names {
    generation: u64,
    people: Vec<(String, i64, String)>, // folded name, id, display name
    places: Vec<(String, String, String)>, // folded alias, SQL condition, label
}
static NAMES: Mutex<Option<Names>> = Mutex::new(None);

fn names(ctx: &Ctx) -> Result<(Vec<(String, i64, String)>, Vec<(String, String, String)>)> {
    let generation = ctx.generation.load(std::sync::atomic::Ordering::Relaxed);
    if let Some(n) = NAMES.lock().unwrap().as_ref().filter(|n| n.generation == generation) {
        return Ok((n.people.clone(), n.places.clone()));
    }
    let (people, places) = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT id, name FROM person WHERE name IS NOT NULL AND hidden=0")?;
        let people: Vec<(String, i64, String)> = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(|x| x.ok())
            .map(|(id, n)| (fold(&n), id, n))
            .collect();
        // only the places the library has photos in; every language of each name is an alias
        let mut q = c.prepare("SELECT DISTINCT p.name, p.name_fr, p.name_ar, p.admin1, p.country, p.lat, p.lon FROM place p WHERE p.id IN (SELECT DISTINCT place_id FROM asset WHERE place_id IS NOT NULL)")?;
        let rows: Vec<(String, Option<String>, Option<String>, Option<String>, Option<String>, f64, f64)> =
            q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get::<_, Option<f64>>(5)?.unwrap_or(0.0), r.get::<_, Option<f64>>(6)?.unwrap_or(0.0))))?
            .filter_map(|x| x.ok()).collect();
        let mut places: Vec<(String, String, String)> = Vec::new();
        let esc = |s: &str| s.replace('\'', "''");
        for (name, fr, ar, admin1, country, lat, lon) in rows {
            // a town's name covers about 15 km around it: its neighbourhoods are places of their own
            // (a photo in Outremont answers "Montréal")
            let dlat = 0.135;
            let dlon = 0.135 / lat.to_radians().cos().max(0.2);
            let near = format!("(p.lat BETWEEN {} AND {} AND p.lon BETWEEN {} AND {})", lat - dlat, lat + dlat, lon - dlon, lon + dlon);
            for alias in [Some(name.clone()), fr, ar].into_iter().flatten() {
                places.push((fold(&alias), near.clone(), name.clone()));
            }
            for (field, value) in [("admin1", admin1), ("country", country)] {
                if let Some(v) = value {
                    let label = v.split(" / ").next().unwrap_or(&v).to_string();
                    for alias in v.split(" / ") {
                        places.push((fold(alias), format!("p.{field}='{}'", esc(&v)), label.clone()));
                    }
                }
            }
        }
        places.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
        places.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
        Ok((people, places))
    })?;
    *NAMES.lock().unwrap() = Some(Names { generation, people: people.clone(), places: places.clone() });
    Ok((people, places))
}

const MONTHS: &[(&str, u32)] = &[
    ("january", 1), ("february", 2), ("march", 3), ("april", 4), ("may", 5), ("june", 6), ("july", 7), ("august", 8), ("september", 9), ("october", 10), ("november", 11), ("december", 12),
    ("janvier", 1), ("fevrier", 2), ("mars", 3), ("avril", 4), ("mai", 5), ("juin", 6), ("juillet", 7), ("aout", 8), ("septembre", 9), ("octobre", 10), ("novembre", 11), ("decembre", 12),
    ("يناير", 1), ("فبراير", 2), ("مارس", 3), ("أبريل", 4), ("ابريل", 4), ("ماي", 5), ("مايو", 5), ("يونيو", 6), ("يوليوز", 7), ("يوليو", 7), ("غشت", 8), ("أغسطس", 8), ("شتنبر", 9), ("سبتمبر", 9),
    ("أكتوبر", 10), ("اكتوبر", 10), ("نونبر", 11), ("نوفمبر", 11), ("دجنبر", 12), ("ديسمبر", 12),
];
const MONTH_NAMES: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

const SEASONS: &[(&str, [u32; 3], &str)] = &[
    ("summer", [6, 7, 8], "Summer"), ("ete", [6, 7, 8], "Summer"), ("الصيف", [6, 7, 8], "Summer"), ("صيف", [6, 7, 8], "Summer"),
    ("winter", [12, 1, 2], "Winter"), ("hiver", [12, 1, 2], "Winter"), ("الشتاء", [12, 1, 2], "Winter"), ("شتاء", [12, 1, 2], "Winter"),
    ("spring", [3, 4, 5], "Spring"), ("printemps", [3, 4, 5], "Spring"), ("الربيع", [3, 4, 5], "Spring"), ("ربيع", [3, 4, 5], "Spring"),
    ("autumn", [9, 10, 11], "Autumn"), ("fall", [9, 10, 11], "Autumn"), ("automne", [9, 10, 11], "Autumn"), ("الخريف", [9, 10, 11], "Autumn"), ("خريف", [9, 10, 11], "Autumn"),
];

/// Words that only glue a question together: dropped from what the image model gets.
const GLUE: &[&str] = &[
    "photos", "photo", "pictures", "picture", "pics", "images", "image", "of", "in", "at", "from", "with", "and", "the", "a", "an", "my", "me", "show", "find", "during", "on", "taken",
    "de", "du", "des", "d", "a", "au", "aux", "en", "dans", "avec", "et", "le", "la", "les", "l", "mes", "mon", "ma", "montre", "moi", "trouve", "pendant", "prises", "prise", "un", "une",
    "صور", "صورة", "في", "من", "مع", "و", "خلال",
];

fn ymd(y: i32, m: u32, d: u32) -> i64 {
    time::Date::from_calendar_date(y, time::Month::try_from(m as u8).unwrap_or(time::Month::January), d as u8)
        .map(|d| d.midnight().assume_utc().unix_timestamp())
        .unwrap_or(0)
}

fn month_range(y: i32, m: u32) -> (i64, i64) {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    (ymd(y, m, 1), ymd(ny, nm, 1))
}

/// A season of a given year (winter: December of the year before through February).
fn season_range(y: i32, months: [u32; 3]) -> (i64, i64) {
    if months[0] == 12 {
        (ymd(y - 1, 12, 1), ymd(y, 3, 1))
    } else {
        (month_range(y, months[0]).0, month_range(y, months[2]).1)
    }
}

/// Read a question. `now` is the local wall-clock time (seconds, as stored in taken_at).
pub fn parse(ctx: &Ctx, text: &str, now: i64) -> Result<Parsed> {
    let (people, places) = names(ctx)?;
    let mut p = Parsed::default();
    // tokens with their place in the question, so a chip's source is exactly what was typed
    let spans = tokens(text);
    let folded: Vec<String> = spans.iter().map(|(a, b)| fold(&text[*a..*b]).trim().to_string()).collect();
    let words: Vec<&str> = folded.iter().map(|s| s.as_str()).collect();
    let src = |i: usize, n: usize| {
        let last = (i + n).min(spans.len()).saturating_sub(1);
        text.get(spans[i].0..spans[last].1).unwrap_or("").to_string()
    };
    let mut used = vec![false; words.len()];
    let today = time::OffsetDateTime::from_unix_timestamp(now).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    let year = today.year();

    // phrases first, longest first: people (up to 3 words), places (up to 4), relative dates
    for n in (1..=4).rev() {
        for i in 0..words.len().saturating_sub(n - 1) {
            if used[i..i + n].iter().any(|u| *u) {
                continue;
            }
            let phrase = words[i..i + n].join(" ");
            if n <= 3 {
                if let Some((_, id, name)) = people.iter().find(|(f, _, _)| *f == phrase) {
                    p.people.push(*id);
                    p.chips.push(Chip::new("person", name.clone(), src(i, n)));
                    used[i..i + n].iter_mut().for_each(|u| *u = true);
                    continue;
                }
            }
            if phrase.chars().count() >= 3 {
                if let Some((_, cond, label)) = places.iter().find(|(f, _, _)| *f == phrase) {
                    p.places.push(cond.clone());
                    p.chips.push(Chip::new("place", label.clone(), src(i, n)));
                    used[i..i + n].iter_mut().for_each(|u| *u = true);
                    continue;
                }
            }
            // relative dates and seasons with "last" / "this"
            let rel: Option<((i64, i64), String, &'static str, Option<i32>)> = match phrase.as_str() {
                "today" | "aujourd hui" | "اليوم" => Some(((now - now.rem_euclid(86400), now - now.rem_euclid(86400) + 86400), "Today".into(), "today", None)),
                "yesterday" | "hier" | "أمس" | "البارحة" => {
                    let d = now - now.rem_euclid(86400) - 86400;
                    Some(((d, d + 86400), "Yesterday".into(), "yesterday", None))
                }
                "this week" | "cette semaine" | "هذا الأسبوع" => Some(((now - 7 * 86400, now + 86400), "This week".into(), "this_week", None)),
                "last week" | "la semaine derniere" | "semaine derniere" | "الأسبوع الماضي" => Some(((now - 14 * 86400, now - 7 * 86400), "Last week".into(), "last_week", None)),
                "this month" | "ce mois ci" | "ce mois" | "هذا الشهر" => Some((month_range(year, today.month() as u32), "This month".into(), "this_month", None)),
                "last month" | "le mois dernier" | "mois dernier" | "الشهر الماضي" => {
                    let (y, m) = if today.month() as u32 == 1 { (year - 1, 12) } else { (year, today.month() as u32 - 1) };
                    Some((month_range(y, m), "Last month".into(), "last_month", None))
                }
                "this year" | "cette annee" | "هذه السنة" | "هذا العام" => Some(((ymd(year, 1, 1), ymd(year + 1, 1, 1)), format!("{year}"), "year", Some(year))),
                "last year" | "l annee derniere" | "annee derniere" | "العام الماضي" | "السنة الماضية" => Some(((ymd(year - 1, 1, 1), ymd(year, 1, 1)), format!("{}", year - 1), "year", Some(year - 1))),
                _ => None,
            };
            if let Some((r, label, code, y)) = rel {
                p.ranges.push(r);
                let mut c = Chip::new("when", label, src(i, n)).code(code);
                c.year = y;
                p.chips.push(c);
                used[i..i + n].iter_mut().for_each(|u| *u = true);
                continue;
            }
            // "last summer", "l'ete dernier", "this winter", "cet hiver", "الصيف الماضي"
            if n >= 2 {
                for (w, months, label) in SEASONS {
                    let last = [format!("last {w}"), format!("l {w} dernier"), format!("le {w} dernier"), format!("{w} dernier"), format!("{w} الماضي")];
                    let this = [format!("this {w}"), format!("cet {w}"), format!("ce {w}"), format!("{w} هذا")];
                    let current = today.month() as u32;
                    if last.contains(&phrase) {
                        // the most recent one that has ended
                        let y = (year - 1..=year + 1).rev().find(|y| season_range(*y, *months).1 <= now).unwrap_or(year - 1);
                        p.ranges.push(season_range(y, *months));
                        p.chips.push(Chip::new("when", format!("{label} {y}"), src(i, n)).code("season").season(season_key(label)).year(y));
                        used[i..i + n].iter_mut().for_each(|u| *u = true);
                        break;
                    }
                    if this.contains(&phrase) {
                        let y = if months[0] == 12 && current == 12 { year + 1 } else { year };
                        p.ranges.push(season_range(y, *months));
                        p.chips.push(Chip::new("when", format!("{label} {y}"), src(i, n)).code("season").season(season_key(label)).year(y));
                        used[i..i + n].iter_mut().for_each(|u| *u = true);
                        break;
                    }
                }
            }
        }
    }
    // single words: years (and ranges), months (with a year next to them), seasons, kinds
    let mut i = 0;
    while i < words.len() {
        if used[i] {
            i += 1;
            continue;
        }
        let w = words[i];
        let year_of = |s: &str| s.parse::<i32>().ok().filter(|y| (1990..=2100).contains(y));
        if let Some((a, b)) = w.split_once(|c| c == '–' || c == '/').and_then(|(a, b)| Some((year_of(a)?, year_of(b)?))) {
            p.ranges.push((ymd(a.min(b), 1, 1), ymd(a.max(b) + 1, 1, 1)));
            let mut c = Chip::new("when", format!("{}–{}", a.min(b), a.max(b)), src(i, 1)).code("years").year(a.min(b));
            c.year_to = Some(a.max(b));
            p.chips.push(c);
            used[i] = true;
        } else if let Some((_, m)) = MONTHS.iter().find(|(name, _)| *name == w || (name.len() > 4 && w.len() >= 4 && w.len() < name.len() && name.starts_with(w) && w.is_ascii())) {
            // "juillet 2023" or "July" (any year)
            match words.get(i + 1).and_then(|n| year_of(n)) {
                Some(y) => {
                    p.ranges.push(month_range(y, *m));
                    p.chips.push(Chip::new("when", format!("{} {y}", MONTH_NAMES[*m as usize - 1]), src(i, 2)).code("month").month(*m).year(y));
                    used[i] = true;
                    used[i + 1] = true;
                }
                None => {
                    p.months.push(*m);
                    p.chips.push(Chip::new("when", MONTH_NAMES[*m as usize - 1].into(), src(i, 1)).code("month").month(*m));
                    used[i] = true;
                }
            }
        } else if let Some((_, months, label)) = SEASONS.iter().find(|(name, _, _)| *name == w) {
            match words.get(i + 1).and_then(|n| year_of(n)) {
                Some(y) => {
                    p.ranges.push(season_range(y, *months));
                    p.chips.push(Chip::new("when", format!("{label} {y}"), src(i, 2)).code("season").season(season_key(label)).year(y));
                    used[i] = true;
                    used[i + 1] = true;
                }
                None => {
                    p.months.extend(months);
                    p.chips.push(Chip::new("when", (*label).into(), src(i, 1)).code("season").season(season_key(label)));
                    used[i] = true;
                }
            }
        } else if let Some(y) = year_of(w) {
            p.ranges.push((ymd(y, 1, 1), ymd(y + 1, 1, 1)));
            p.chips.push(Chip::new("when", y.to_string(), src(i, 1)).code("year").year(y));
            used[i] = true;
        } else {
            let kind = match w {
                "videos" | "video" | "فيديو" | "فيديوهات" => Some(("video", "Videos")),
                "favorites" | "favourites" | "favoris" | "favorite" | "favori" | "المفضلة" => Some(("favorite", "Favorites")),
                "screenshots" | "screenshot" | "captures" => Some(("screenshot", "Screenshots")),
                "live" => Some(("live", "Live Photos")),
                _ => None,
            };
            if let Some((k, label)) = kind {
                p.kinds.push(k);
                p.chips.push(Chip::new("kind", label.into(), src(i, 1)).code(k));
                used[i] = true;
            }
        }
        i += 1;
    }
    // what is left, without the glue ("captures d'ecran": "ecran" goes with "captures")
    let content: Vec<&str> = spans
        .iter()
        .enumerate()
        .filter(|(i, _)| !used[*i] && !GLUE.contains(&words[*i]) && words[*i] != "ecran")
        .map(|(_, (a, b))| &text[*a..*b])
        .collect();
    // with no filter found, the question is searched as typed (glue words help the image model)
    p.rest = if p.has_filters() { content.join(" ") } else { text.trim().to_string() };
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folds() {
        assert_eq!(fold("L'été Dernier"), "l ete dernier");
        assert_eq!(fold("Août"), "aout");
    }
    #[test]
    fn spans() {
        let t = "Sara à Rabat l'été dernier";
        let v: Vec<&str> = tokens(t).iter().map(|(a, b)| &t[*a..*b]).collect();
        assert_eq!(v, ["Sara", "à", "Rabat", "l", "été", "dernier"]);
    }
    #[test]
    fn a_chip_keeps_its_english_label_and_adds_values_to_word() {
        let c = Chip::new("when", "Summer 2024".into(), "last summer".into()).code("season").season(season_key("Summer")).year(2024);
        assert_eq!(serde_json::to_value(&c).unwrap(), serde_json::json!({"kind": "when", "label": "Summer 2024", "source": "last summer", "code": "season", "year": 2024, "season": "summer"}));
        let p = Chip::new("person", "Alice".into(), "alice".into());
        assert_eq!(serde_json::to_value(&p).unwrap(), serde_json::json!({"kind": "person", "label": "Alice", "source": "alice"}));
    }
    #[test]
    fn ranges() {
        let (a, b) = season_range(2025, [6, 7, 8]);
        assert_eq!(b - a, 92 * 86400);
        let (a, b) = season_range(2025, [12, 1, 2]);
        assert_eq!(a, ymd(2024, 12, 1));
        assert_eq!(b, ymd(2025, 3, 1));
    }
}
