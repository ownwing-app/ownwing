//! A vCard and the JSON contact of `packages/contracts/contacts/README.md`, both ways. Reading keeps no
//! state; writing changes only what the JSON says and leaves every other line of the card as it is.
use base64::Engine;
use serde_json::{Map, Value, json};
use sha2::Digest;

use crate::vcard::{self, Card, Line};

pub const FAV: &str = "X-OWNWING-FAVORITE";
const PH_ID: &str = "X-OWNWING-PHOTOS-PERSON";
const PH_NAME: &str = "X-OWNWING-PHOTOS-NAME";

/// Apple's `_$!<Mobile>!$_` and the other labels, in our keywords: (keyword, Apple's word).
const APPLE: &[(&str, &str)] = &[
    ("mobile", "Mobile"),
    ("iphone", "iPhone"),
    ("home", "Home"),
    ("work", "Work"),
    ("main", "Main"),
    ("other", "Other"),
    ("home-fax", "HomeFAX"),
    ("work-fax", "WorkFAX"),
    ("pager", "Pager"),
    ("homepage", "HomePage"),
    ("anniversary", "Anniversary"),
    ("spouse", "Spouse"),
    ("partner", "Partner"),
    ("child", "Child"),
    ("parent", "Parent"),
    ("mother", "Mother"),
    ("father", "Father"),
    ("sibling", "Sibling"),
    ("brother", "Brother"),
    ("sister", "Sister"),
    ("friend", "Friend"),
    ("assistant", "Assistant"),
    ("manager", "Manager"),
];

fn keyword(label: &str) -> Option<&'static str> {
    let l = label.trim();
    let inner = l.strip_prefix("_$!<").and_then(|x| x.strip_suffix(">!$_")).unwrap_or(l);
    let low = inner.to_ascii_lowercase().replace([' ', '_'], "-");
    APPLE.iter().find(|(k, a)| *k == low || a.eq_ignore_ascii_case(inner) || a.to_ascii_lowercase() == low.replace('-', "")).map(|(k, _)| *k)
}

fn apple(keyword: &str) -> Option<String> {
    APPLE.iter().find(|(k, _)| *k == keyword).map(|(_, a)| format!("_$!<{a}>!$_"))
}

/// The label of a phone, e-mail, address or URL line.
fn label_of(c: &Card, l: &Line) -> String {
    if let Some(g) = c.group_label(l) {
        return keyword(&g).map(str::to_string).unwrap_or(g);
    }
    let t = l.types();
    let has = |k: &str| t.iter().any(|x| x == k);
    match l.name.as_str() {
        "TEL" => {
            if has("iphone") {
                "iphone"
            } else if has("cell") || has("mobile") {
                "mobile"
            } else if has("fax") && has("home") {
                "home-fax"
            } else if has("fax") && has("work") {
                "work-fax"
            } else if has("pager") {
                "pager"
            } else if has("main") {
                "main"
            } else if has("home") {
                "home"
            } else if has("work") {
                "work"
            } else if has("other") {
                "other"
            } else {
                ""
            }
        }
        _ => {
            if has("home") {
                "home"
            } else if has("work") {
                "work"
            } else if has("other") {
                "other"
            } else {
                ""
            }
        }
    }
    .to_string()
}

/// A label's vCard form: the TYPE parameters to put on the line, and (for a custom or Apple-only
/// label) the text of its `X-ABLabel`.
fn label_to(name: &str, label: &str) -> (Vec<&'static str>, Option<String>) {
    let k = keyword(label);
    let lab = label.trim();
    if lab.is_empty() {
        return (vec![], None);
    }
    match (name, k) {
        ("TEL", Some("mobile")) => (vec!["CELL"], None),
        ("TEL", Some("iphone")) => (vec!["CELL", "IPHONE"], None),
        ("TEL", Some("home")) => (vec!["HOME", "VOICE"], None),
        ("TEL", Some("work")) => (vec!["WORK", "VOICE"], None),
        ("TEL", Some("main")) => (vec!["MAIN"], None),
        ("TEL", Some("home-fax")) => (vec!["HOME", "FAX"], None),
        ("TEL", Some("work-fax")) => (vec!["WORK", "FAX"], None),
        ("TEL", Some("pager")) => (vec!["PAGER"], None),
        ("TEL", Some("other")) => (vec!["OTHER"], None),
        ("EMAIL" | "ADR" | "URL", Some("home")) => (vec!["HOME"], None),
        ("EMAIL" | "ADR" | "URL", Some("work")) => (vec!["WORK"], None),
        ("EMAIL" | "ADR" | "URL", Some("other")) => (vec!["OTHER"], None),
        (_, Some(k)) => (vec![], apple(k)),
        (_, None) => (vec![], Some(lab.to_string())),
    }
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

// ---------- dates ----------

/// A birthday or date as the API shows it: `YYYY-MM-DD`, or `--MM-DD` without a year.
pub fn norm_date(raw: &str, omit_year: bool) -> Option<String> {
    let t = raw.trim();
    let t = t.split(['T', ' ']).next().unwrap_or(t);
    let digits: String = t.chars().filter(char::is_ascii_digit).collect();
    let (y, m, d) = if let Some(rest) = t.strip_prefix("--") {
        let r: String = rest.chars().filter(char::is_ascii_digit).collect();
        if r.len() != 4 {
            return None;
        }
        (None, r[..2].to_string(), r[2..].to_string())
    } else if digits.len() == 8 {
        (Some(digits[..4].to_string()), digits[4..6].to_string(), digits[6..].to_string())
    } else {
        return None;
    };
    let (mi, di): (u32, u32) = (m.parse().ok()?, d.parse().ok()?);
    if !(1..=12).contains(&mi) || !(1..=31).contains(&di) {
        return None;
    }
    match y {
        Some(y) if !omit_year && y.parse::<i32>().ok()? > 1604 => Some(format!("{y}-{m}-{d}")),
        _ => Some(format!("--{m}-{d}")),
    }
}

/// (month, day, year if known).
pub fn date_parts(d: &str) -> Option<(u32, u32, Option<i32>)> {
    let n = norm_date(d, false)?;
    if let Some(r) = n.strip_prefix("--") {
        let (m, dd) = r.split_once('-')?;
        return Some((m.parse().ok()?, dd.parse().ok()?, None));
    }
    let mut it = n.split('-');
    let y: i32 = it.next()?.parse().ok()?;
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?, Some(y)))
}

fn date_line(name: &str, d: &str) -> Option<Line> {
    let n = norm_date(d, false)?;
    Some(if let Some(r) = n.strip_prefix("--") { Line::new(name, format!("1604-{r}")).with("X-APPLE-OMIT-YEAR", "1604") } else { Line::new(name, n) })
}

// ---------- reading ----------

fn nonempty(v: &[String], i: usize) -> String {
    v.get(i).cloned().unwrap_or_default()
}

/// A contact's photo: its bytes and the type they really are. The type comes from the bytes alone
/// (`image_type`), never from what the card says: a card can claim anything, and the photo is served
/// on Contacts' own origin. Bytes that aren't a known image are `application/octet-stream`.
pub fn photo_of(c: &Card) -> Option<(String, Vec<u8>)> {
    let l = c.get("PHOTO")?;
    let v = l.value.trim();
    let b = if let Some(rest) = v.strip_prefix("data:") {
        let (_, data) = rest.split_once(',')?;
        base64::engine::general_purpose::STANDARD.decode(data.trim()).ok()?
    } else {
        let enc = l.param("ENCODING").unwrap_or("").to_ascii_lowercase();
        if enc != "b" && enc != "base64" {
            return None;
        }
        let clean: String = v.chars().filter(|c| !c.is_whitespace()).collect();
        base64::engine::general_purpose::STANDARD.decode(clean).ok()?
    };
    Some((image_type(&b).unwrap_or("application/octet-stream").to_string(), b))
}

/// The image type of these bytes, read from their magic numbers: JPEG, PNG, GIF, WebP, HEIC/HEIF.
/// Anything else is not an image here.
pub fn image_type(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        Some("image/png")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else if b.len() >= 12 && &b[4..8] == b"ftyp" {
        match &b[8..12] {
            b"heic" | b"heix" | b"heim" | b"heis" => Some("image/heic"),
            b"mif1" | b"msf1" | b"heif" => Some("image/heif"),
            _ => None,
        }
    } else {
        None
    }
}

fn digest8(s: &str) -> String {
    sha2::Sha256::digest(s.as_bytes()).iter().take(4).map(|b| format!("{b:02x}")).collect()
}

/// The contact as the API shows it, without what depends on who asks (`id`, `book`, `role`,
/// `readonly`, `etag`, `updated`, `displayName`): the server adds those.
pub fn to_json(c: &Card) -> Value {
    let n = c.get("N").map(|l| vcard::parts(&l.value)).unwrap_or_default();
    let (mut given, mut family) = (nonempty(&n, 1), nonempty(&n, 0));
    if given.is_empty() && family.is_empty() && c.get("FN").is_some() && c.get("ORG").is_none() {
        // a card with only a formatted name: split it on its last space
        let fnv = c.text("FN");
        match fnv.rsplit_once(' ') {
            Some((a, b)) => (given, family) = (a.to_string(), b.to_string()),
            None => given = fnv,
        }
    }
    let org = c.get("ORG").map(|l| vcard::parts(&l.value)).unwrap_or_default();
    let item = |l: &Line| json!({ "label": label_of(c, l), "value": l.text() });
    let phones: Vec<Value> = c.all("TEL").map(|l| json!({ "label": label_of(c, l), "value": l.text().trim_start_matches("tel:").to_string() })).collect();
    let emails: Vec<Value> = c.all("EMAIL").map(item).collect();
    let urls: Vec<Value> = c.all("URL").map(item).collect();
    let addresses: Vec<Value> = c
        .all("ADR")
        .map(|l| {
            let p = vcard::parts(&l.value);
            let street = [nonempty(&p, 0), nonempty(&p, 1), nonempty(&p, 2)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n");
            json!({ "label": label_of(c, l), "street": street, "city": nonempty(&p, 3), "region": nonempty(&p, 4), "postalCode": nonempty(&p, 5), "country": nonempty(&p, 6) })
        })
        .collect();
    let mut social: Vec<Value> = Vec::new();
    for l in c.all("X-SOCIALPROFILE") {
        let lab = l.types().first().cloned().unwrap_or_default();
        social.push(json!({ "label": lab, "value": l.text() }));
    }
    for l in c.all("IMPP") {
        let lab = l.param("X-SERVICE-TYPE").map(str::to_string).unwrap_or_default();
        social.push(json!({ "label": lab, "value": l.text() }));
    }
    let birthday = c.get("BDAY").and_then(|l| norm_date(&l.value, l.param("X-APPLE-OMIT-YEAR").is_some()));
    let mut dates: Vec<Value> = Vec::new();
    for l in c.all("X-ABDATE") {
        if let Some(d) = norm_date(&l.value, l.param("X-APPLE-OMIT-YEAR").is_some()) {
            let lab = c.group_label(l).map(|g| keyword(&g).map(str::to_string).unwrap_or(g)).unwrap_or_default();
            dates.push(json!({ "label": lab, "value": d }));
        }
    }
    if let Some(d) = c.get("ANNIVERSARY").and_then(|l| norm_date(&l.value, false)) {
        dates.push(json!({ "label": "anniversary", "value": d }));
    }
    let mut relations: Vec<Value> = Vec::new();
    for l in c.all("X-ABRELATEDNAMES") {
        let lab = c.group_label(l).map(|g| keyword(&g).map(str::to_string).unwrap_or(g)).unwrap_or_default();
        relations.push(json!({ "label": lab, "name": l.text() }));
    }
    for l in c.all("RELATED") {
        relations.push(json!({ "label": l.types().first().cloned().unwrap_or_default(), "name": l.text() }));
    }
    let groups: Vec<String> = c.all("CATEGORIES").flat_map(|l| vcard::list(&l.value)).collect();
    let favorite = c.get(FAV).is_some_and(|l| l.value.trim() == "1");
    let photo = c.get("PHOTO").map(|l| digest8(&l.value));
    let kind = if c.get("X-ABSHOWAS").is_some_and(|l| l.value.trim().eq_ignore_ascii_case("company")) || (c.get("N").is_none() && c.get("ORG").is_some()) { "company" } else { "person" };
    let photos_person = c.get(PH_ID).and_then(|l| l.value.trim().parse::<i64>().ok()).map(|id| json!({ "id": id, "name": c.text(PH_NAME) }));
    json!({
        "uid": c.uid().unwrap_or_default(),
        "kind": kind,
        "name": {
            "prefix": nonempty(&n, 3), "given": given, "middle": nonempty(&n, 2), "family": family, "suffix": nonempty(&n, 4),
            "nickname": c.text("NICKNAME"), "phoneticGiven": c.text("X-PHONETIC-FIRST-NAME"), "phoneticFamily": c.text("X-PHONETIC-LAST-NAME"),
        },
        "company": nonempty(&org, 0), "department": nonempty(&org, 1), "title": c.text("TITLE"),
        "phones": phones, "emails": emails, "addresses": addresses, "urls": urls, "social": social,
        "birthday": birthday, "dates": dates, "relations": relations,
        "notes": c.text("NOTE"), "groups": groups, "favorite": favorite,
        "hasPhoto": photo.is_some(), "photoTag": photo.unwrap_or_default(), "photosPerson": photos_person,
    })
}

/// How a contact is called: `given family` (or `family given`), else the company, else something to reach them by.
pub fn display_name(v: &Value, family_first: bool) -> String {
    let n = &v["name"];
    let (g, f) = (s(n, "given"), s(n, "family"));
    let mid = s(n, "middle");
    let name = if family_first && !f.is_empty() && !g.is_empty() {
        format!("{f} {g}")
    } else {
        [g.as_str(), mid.as_str(), f.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")
    };
    if !name.is_empty() {
        return name;
    }
    for x in [s(n, "nickname"), s(v, "company")] {
        if !x.is_empty() {
            return x;
        }
    }
    for k in ["emails", "phones"] {
        if let Some(x) = v[k].as_array().and_then(|a| a.first()).map(|x| s(x, "value")).filter(|x| !x.is_empty()) {
            return x;
        }
    }
    String::new()
}

/// What lists sort by: family name (or given) first.
pub fn sort_key(v: &Value, by_family: bool) -> String {
    let n = &v["name"];
    let (g, f) = (s(n, "given"), s(n, "family"));
    let first = if by_family { [f.clone(), g.clone()] } else { [g.clone(), f.clone()] };
    let k = format!("{} {}", first[0], first[1]).trim().to_string();
    if k.is_empty() { display_name(v, false).to_lowercase() } else { k.to_lowercase() }
}

/// Words and digits a search looks through (lower case).
pub fn blob(v: &Value) -> (String, String) {
    let mut b = vec![display_name(v, false), display_name(v, true), s(&v["name"], "nickname"), s(v, "company"), s(v, "department"), s(v, "title"), s(v, "notes")];
    let mut digits = String::new();
    for k in ["emails", "urls", "social"] {
        for x in v[k].as_array().into_iter().flatten() {
            b.push(s(x, "value"));
        }
    }
    for x in v["phones"].as_array().into_iter().flatten() {
        let val = s(x, "value");
        digits.push_str(&val.chars().filter(char::is_ascii_digit).collect::<String>());
        digits.push(' ');
        b.push(val);
    }
    for x in v["addresses"].as_array().into_iter().flatten() {
        for k in ["street", "city", "region", "country"] {
            b.push(s(x, k));
        }
    }
    for g in v["groups"].as_array().into_iter().flatten() {
        b.push(g.as_str().unwrap_or("").to_string());
    }
    (b.join(" ").to_lowercase(), digits)
}

// ---------- writing ----------

fn rows(v: &Value, k: &str) -> Vec<Value> {
    v[k].as_array().cloned().unwrap_or_default()
}

fn add_item(c: &mut Card, name: &str, value: String, label: &str) {
    let (types, custom) = label_to(name, label);
    let mut l = Line::new(name, value);
    for t in types {
        l = l.with("TYPE", t);
    }
    if let Some(text) = custom {
        let g = c.next_group();
        c.lines.push(Line { group: Some(g.clone()), ..l });
        c.lines.push(Line { group: Some(g), ..Line::new("X-ABLabel".to_ascii_uppercase().as_str(), vcard::escape(&text)) });
    } else {
        c.lines.push(l);
    }
}

/// Puts the fields of `patch` into the card (the ones it has; the rest stay).
pub fn apply(c: &mut Card, patch: &Value) {
    let has = |k: &str| patch.get(k).is_some();
    let name_touched = patch.get("name").is_some_and(Value::is_object) || has("kind");
    if name_touched {
        // read what is there, put the patch over it
        let cur = to_json(c);
        let mut n: Map<String, Value> = cur["name"].as_object().cloned().unwrap_or_default();
        if let Some(p) = patch["name"].as_object() {
            for (k, v) in p {
                if v.is_string() {
                    n.insert(k.clone(), v.clone());
                }
            }
        }
        let nv = Value::Object(n);
        let g = |k: &str| s(&nv, k);
        c.remove(&["N", "NICKNAME", "X-PHONETIC-FIRST-NAME", "X-PHONETIC-LAST-NAME", "X-ABSHOWAS"]);
        let mut at = 0;
        c.lines.insert(at, Line::new("N", [g("family"), g("given"), g("middle"), g("prefix"), g("suffix")].iter().map(|x| vcard::escape(x)).collect::<Vec<_>>().join(";")));
        at += 1;
        for (name, k) in [("NICKNAME", "nickname"), ("X-PHONETIC-FIRST-NAME", "phoneticGiven"), ("X-PHONETIC-LAST-NAME", "phoneticFamily")] {
            if !g(k).is_empty() {
                c.lines.insert(at, Line::new(name, vcard::escape(&g(k))));
                at += 1;
            }
        }
        if patch.get("kind").and_then(Value::as_str).map(|k| k == "company").unwrap_or_else(|| cur["kind"] == "company") {
            c.lines.push(Line::new("X-ABShowAs".to_ascii_uppercase().as_str(), "COMPANY".into()));
        }
    }
    if has("company") || has("department") {
        let cur = to_json(c);
        let company = patch.get("company").map(|_| s(patch, "company")).unwrap_or_else(|| s(&cur, "company"));
        let dept = patch.get("department").map(|_| s(patch, "department")).unwrap_or_else(|| s(&cur, "department"));
        c.remove(&["ORG"]);
        if !company.is_empty() || !dept.is_empty() {
            let v = if dept.is_empty() { vcard::escape(&company) } else { format!("{};{}", vcard::escape(&company), vcard::escape(&dept)) };
            c.lines.push(Line::new("ORG", v));
        }
    }
    if has("title") {
        c.remove(&["TITLE"]);
        if !s(patch, "title").is_empty() {
            c.lines.push(Line::new("TITLE", vcard::escape(&s(patch, "title"))));
        }
    }
    if has("notes") {
        c.remove(&["NOTE"]);
        if !s(patch, "notes").is_empty() {
            c.lines.push(Line::new("NOTE", vcard::escape(&s(patch, "notes"))));
        }
    }
    if has("phones") {
        c.remove(&["TEL"]);
        for x in rows(patch, "phones").iter().filter(|x| !s(x, "value").trim().is_empty()) {
            add_item(c, "TEL", vcard::escape(s(x, "value").trim()), &s(x, "label"));
        }
    }
    if has("emails") {
        c.remove(&["EMAIL"]);
        for x in rows(patch, "emails").iter().filter(|x| !s(x, "value").trim().is_empty()) {
            let (types, custom) = label_to("EMAIL", &s(x, "label"));
            let mut l = Line::new("EMAIL", vcard::escape(s(x, "value").trim())).with("TYPE", "INTERNET");
            for t in types {
                l = l.with("TYPE", t);
            }
            match custom {
                Some(text) => {
                    let g = c.next_group();
                    c.lines.push(Line { group: Some(g.clone()), ..l });
                    c.lines.push(Line { group: Some(g), ..Line::new("X-ABLABEL", vcard::escape(&text)) });
                }
                None => c.lines.push(l),
            }
        }
    }
    if has("urls") {
        c.remove(&["URL"]);
        for x in rows(patch, "urls").iter().filter(|x| !s(x, "value").trim().is_empty()) {
            add_item(c, "URL", vcard::escape(s(x, "value").trim()), &s(x, "label"));
        }
    }
    if has("addresses") {
        c.remove(&["ADR"]);
        for x in rows(patch, "addresses") {
            let f = |k: &str| vcard::escape(&s(&x, k));
            if ["street", "city", "region", "postalCode", "country"].iter().all(|k| s(&x, k).trim().is_empty()) {
                continue;
            }
            add_item(c, "ADR", format!(";;{};{};{};{};{}", f("street"), f("city"), f("region"), f("postalCode"), f("country")), &s(&x, "label"));
        }
    }
    if has("social") {
        c.remove(&["X-SOCIALPROFILE", "IMPP"]);
        for x in rows(patch, "social").iter().filter(|x| !s(x, "value").trim().is_empty()) {
            let v = s(x, "value");
            let mut l = if v.contains(':') && !v.starts_with("http") { Line::new("IMPP", vcard::escape(v.trim())) } else { Line::new("X-SOCIALPROFILE", vcard::escape(v.trim())) };
            if !s(x, "label").is_empty() {
                l = if l.name == "IMPP" { l.with("X-SERVICE-TYPE", &s(x, "label")) } else { l.with("TYPE", &s(x, "label")) };
            }
            c.lines.push(l);
        }
    }
    if has("birthday") {
        c.remove(&["BDAY"]);
        if let Some(l) = patch["birthday"].as_str().and_then(|d| date_line("BDAY", d)) {
            c.lines.push(l);
        }
    }
    if has("dates") {
        c.remove(&["X-ABDATE", "ANNIVERSARY"]);
        for x in rows(patch, "dates") {
            let Some(mut l) = date_line("X-ABDATE", &s(&x, "value")) else { continue };
            let lab = s(&x, "label");
            let (_, custom) = label_to("X-ABDATE", if lab.is_empty() { "other" } else { &lab });
            let g = c.next_group();
            l.group = Some(g.clone());
            c.lines.push(l);
            c.lines.push(Line { group: Some(g), ..Line::new("X-ABLABEL", vcard::escape(&custom.unwrap_or_default())) });
        }
    }
    if has("relations") {
        c.remove(&["X-ABRELATEDNAMES", "RELATED"]);
        for x in rows(patch, "relations").iter().filter(|x| !s(x, "name").trim().is_empty()) {
            let lab = s(x, "label");
            let (_, custom) = label_to("X-ABRELATEDNAMES", if lab.is_empty() { "other" } else { &lab });
            let g = c.next_group();
            c.lines.push(Line { group: Some(g.clone()), ..Line::new("X-ABRELATEDNAMES", vcard::escape(s(x, "name").trim())) });
            c.lines.push(Line { group: Some(g), ..Line::new("X-ABLABEL", vcard::escape(&custom.unwrap_or_default())) });
        }
    }
    if has("groups") {
        c.remove(&["CATEGORIES"]);
        let mut g: Vec<String> = patch["groups"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        g.dedup();
        if !g.is_empty() {
            c.lines.push(Line::new("CATEGORIES", g.iter().map(|x| vcard::escape(x)).collect::<Vec<_>>().join(",")));
        }
    }
    if has("favorite") {
        c.remove(&[FAV]);
        if patch["favorite"].as_bool() == Some(true) {
            c.lines.push(Line::new(FAV, "1".into()));
        }
    }
    if has("photosPerson") {
        c.remove(&[PH_ID, PH_NAME]);
        if let Some(id) = patch["photosPerson"]["id"].as_i64() {
            c.lines.push(Line::new(PH_ID, id.to_string()));
            c.lines.push(Line::new(PH_NAME, vcard::escape(&s(&patch["photosPerson"], "name"))));
        }
    }
    finish(c);
}

/// The lines every card needs: `FN` (the formatted name) and `UID`, REV.
pub fn finish(c: &mut Card) {
    let v = to_json(c);
    let n = display_name(&v, false);
    c.remove(&["FN"]);
    c.lines.insert(0, Line::new("FN", vcard::escape(&if n.is_empty() { "No name".to_string() } else { n })));
    if c.uid().is_none() {
        c.lines.push(Line::new("UID", crate::store::random_id()));
    }
    c.remove(&["REV"]);
    c.lines.push(Line::new("REV", rev_now()));
}

fn rev_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    // days since 1970 → civil date (Howard Hinnant's algorithm)
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

const ACTOR: &str = "X-OWNWING-CHANGED-BY";
const CREATOR: &str = "X-OWNWING-CREATED-BY";

/// Who made the last change when it was a coding agent ("Alice, through Claude Code"): kept in the
/// card as `X-OWNWING-CHANGED-BY`, gone again with the next change a person makes.
pub fn set_actor(c: &mut Card, actor: Option<&str>) {
    c.remove(&[ACTOR]);
    if let Some(a) = actor {
        c.lines.push(Line::new(ACTOR, vcard::escape(a)));
    }
}

/// Who made a card in the family's book (`X-OWNWING-CREATED-BY`, their OwnWing ID `sub`), so their
/// export can hold copies of what they added there.
pub fn set_creator(c: &mut Card, sub: &str) {
    c.remove(&[CREATOR]);
    c.lines.push(Line::new(CREATOR, vcard::escape(sub)));
}

pub fn creator_of(c: &Card) -> Option<String> {
    Some(c.text(CREATOR)).filter(|a| !a.is_empty())
}

pub fn actor_of(c: &Card) -> Option<String> {
    Some(c.text(ACTOR)).filter(|a| !a.is_empty())
}

/// Days since 1970-01-01 of a civil date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(if m <= 2 { y - 1 } else { y });
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from((m + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Today (UTC) as (year, month, day).
pub fn today() -> (i32, u32, u32) {
    let r = rev_now();
    (r[..4].parse().unwrap_or(1970), r[4..6].parse().unwrap_or(1), r[6..8].parse().unwrap_or(1))
}

/// Days from `today` to the next time `birthday` (a `norm_date`) falls, 0 when it is today; with the
/// age they turn when the year is known. 29 February counts on 1 March in a common year.
pub fn next_birthday(birthday: &str, today: (i32, u32, u32)) -> Option<(i64, Option<i32>)> {
    let (m, d, year) = date_parts(birthday)?;
    let now = days_from_civil(today.0, today.1, today.2);
    let on = |y: i32| if m == 2 && d == 29 && !(y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)) { days_from_civil(y, 3, 1) } else { days_from_civil(y, m, d) };
    let mut y = today.0;
    if on(y) < now {
        y += 1;
    }
    Some((on(y) - now, year.map(|b| y - b)))
}

pub fn set_photo(c: &mut Card, mime: &str, data: &[u8]) {
    c.remove(&["PHOTO"]);
    let t = match mime {
        "image/png" => "PNG",
        "image/gif" => "GIF",
        "image/webp" => "WEBP",
        "image/heic" => "HEIC",
        "image/heif" => "HEIF",
        _ => "JPEG",
    };
    c.lines.push(Line::new("PHOTO", base64::engine::general_purpose::STANDARD.encode(data)).with("ENCODING", "b").with("TYPE", t));
    finish(c);
}

pub fn remove_photo(c: &mut Card) {
    c.remove(&["PHOTO"]);
    finish(c);
}

/// A new card from the JSON of a POST.
pub fn new_card(patch: &Value) -> Card {
    let mut c = Card::default();
    apply(&mut c, patch);
    c
}

// ---------- merging ----------

fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// The fields of every contact in `others` put into `base`: empty fields filled, lists joined
/// without repeats, notes and groups kept.
pub fn merge(base: &Value, others: &[Value]) -> Value {
    let mut out = base.clone();
    for o in others {
        for k in ["company", "department", "title", "birthday"] {
            if out[k].as_str().is_none_or(str::is_empty) && !o[k].is_null() && o[k].as_str().is_some_and(|x| !x.is_empty()) {
                out[k] = o[k].clone();
            }
        }
        for k in ["prefix", "given", "middle", "family", "suffix", "nickname", "phoneticGiven", "phoneticFamily"] {
            if out["name"][k].as_str().is_none_or(str::is_empty) && o["name"][k].as_str().is_some_and(|x| !x.is_empty()) {
                out["name"][k] = o["name"][k].clone();
            }
        }
        for (k, key) in [("phones", "value"), ("emails", "value"), ("urls", "value"), ("social", "value"), ("dates", "value"), ("relations", "name"), ("addresses", "street")] {
            let norm = |x: &Value| {
                let v = s(x, key).to_lowercase();
                if k == "phones" { digits(&v) } else { v.trim().to_string() }
            };
            let mut list = rows(&out, k);
            for x in o[k].as_array().into_iter().flatten() {
                if !list.iter().any(|y| norm(y) == norm(x)) {
                    list.push(x.clone());
                }
            }
            out[k] = Value::Array(list);
        }
        let mut groups = rows(&out, "groups");
        for g in o["groups"].as_array().into_iter().flatten() {
            if !groups.contains(g) {
                groups.push(g.clone());
            }
        }
        out["groups"] = Value::Array(groups);
        if o["favorite"] == json!(true) {
            out["favorite"] = json!(true);
        }
        let (a, b) = (s(&out, "notes"), s(o, "notes"));
        if !b.is_empty() && !a.contains(&b) {
            out["notes"] = json!(if a.is_empty() { b } else { format!("{a}\n{b}") });
        }
        if out["photosPerson"].is_null() && !o["photosPerson"].is_null() {
            out["photosPerson"] = o["photosPerson"].clone();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_both_ways() {
        let mut c = new_card(&json!({
            "name": { "given": "Sam", "family": "Rivera" },
            "phones": [{ "label": "mobile", "value": "+1 555 0100" }, { "label": "Cabin", "value": "+1 555 0199" }, { "label": "home-fax", "value": "1" }],
            "emails": [{ "label": "work", "value": "sam@example.org" }],
            "birthday": "--05-17",
            "dates": [{ "label": "anniversary", "value": "2015-06-20" }],
            "relations": [{ "label": "spouse", "name": "Alex" }],
            "groups": ["Family", "Work, team"], "favorite": true,
        }));
        let text = vcard::write(&c);
        assert!(text.contains("TEL;TYPE=CELL:+1 555 0100"));
        assert!(text.contains("X-ABLABEL:Cabin"));
        assert!(text.contains("BDAY;X-APPLE-OMIT-YEAR=1604:1604-05-17"));
        assert!(text.contains("_$!<Anniversary>!$_"));
        c = vcard::parse(&text).unwrap();
        let v = to_json(&c);
        assert_eq!(v["phones"][0], json!({ "label": "mobile", "value": "+1 555 0100" }));
        assert_eq!(v["phones"][1]["label"], "Cabin");
        assert_eq!(v["phones"][2]["label"], "home-fax");
        assert_eq!(v["birthday"], "--05-17");
        assert_eq!(v["dates"][0], json!({ "label": "anniversary", "value": "2015-06-20" }));
        assert_eq!(v["relations"][0], json!({ "label": "spouse", "name": "Alex" }));
        assert_eq!(v["groups"], json!(["Family", "Work, team"]));
        assert_eq!(v["favorite"], true);
        assert_eq!(c.text("FN"), "Sam Rivera");
    }

    #[test]
    fn an_edit_keeps_what_it_does_not_know() {
        let src = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Rivera;Sam;;;\r\nFN:Sam Rivera\r\nUID:U1\r\nX-ABUID:ABC\r\nX-APPLE-FOO;X=1:bar\r\nTEL;type=CELL:111\r\nEND:VCARD\r\n";
        let mut c = vcard::parse(src).unwrap();
        apply(&mut c, &json!({ "title": "Designer", "phones": [{ "label": "mobile", "value": "222" }] }));
        let t = vcard::write(&c);
        assert!(t.contains("X-ABUID:ABC") && t.contains("X-APPLE-FOO;X=1:bar") && t.contains("TITLE:Designer") && t.contains("TEL;TYPE=CELL:222") && !t.contains("111"));
        assert_eq!(c.uid().as_deref(), Some("U1"));
    }

    #[test]
    fn dates() {
        assert_eq!(norm_date("19900517", false).as_deref(), Some("1990-05-17"));
        assert_eq!(norm_date("1604-05-17", false).as_deref(), Some("--05-17"));
        assert_eq!(norm_date("--0517", false).as_deref(), Some("--05-17"));
        assert_eq!(norm_date("1990-13-17", false), None);
        assert_eq!(date_parts("1990-05-17"), Some((5, 17, Some(1990))));
    }

    #[test]
    fn photos_round_trip() {
        let mut c = new_card(&json!({ "name": { "given": "Sam" } }));
        set_photo(&mut c, "image/png", &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3]);
        let c = vcard::parse(&vcard::write(&c)).unwrap();
        let (m, b) = photo_of(&c).unwrap();
        assert_eq!((m.as_str(), b.len()), ("image/png", 11));
        assert_eq!(to_json(&c)["hasPhoto"], true);
    }

    #[test]
    fn a_photo_is_typed_by_its_bytes_not_by_the_card() {
        let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
        let card = |photo: String| vcard::parse(&format!("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:X\r\n{photo}\r\nEND:VCARD\r\n")).unwrap();
        // a card claiming HTML or JavaScript gets neither
        let html = card(format!("PHOTO:data:text/html;base64,{}", b64(b"<script>alert(1)</script>")));
        assert_eq!(photo_of(&html).unwrap().0, "application/octet-stream");
        let js = card(format!("PHOTO;ENCODING=b;TYPE=PNG:{}", b64(b"alert(document.cookie)")));
        assert_eq!(photo_of(&js).unwrap().0, "application/octet-stream");
        // a real JPEG labelled as something else is still a JPEG
        let jpeg = card(format!("PHOTO:data:text/javascript;base64,{}", b64(&[0xff, 0xd8, 0xff, 0xe0, 0, 0x10])));
        assert_eq!(photo_of(&jpeg).unwrap().0, "image/jpeg");
        let mut heic = vec![0, 0, 0, 0x18];
        heic.extend_from_slice(b"ftypheic");
        assert_eq!(image_type(&heic), Some("image/heic"));
        heic[8..12].copy_from_slice(b"mif1");
        assert_eq!(image_type(&heic), Some("image/heif"));
        assert_eq!(image_type(b"GIF89a.."), Some("image/gif"));
        assert_eq!(image_type(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_type(b"<svg xmlns='http://www.w3.org/2000/svg'/>"), None);
    }

    #[test]
    fn merges_without_repeats() {
        let a = json!({ "name": { "given": "Sam", "family": "" }, "phones": [{ "label": "", "value": "+1 555-0100" }], "emails": [], "groups": ["A"], "notes": "x", "favorite": false, "company": "", "birthday": null });
        let b = json!({ "name": { "given": "Sam", "family": "Rivera" }, "phones": [{ "label": "mobile", "value": "15550100" }, { "label": "home", "value": "2" }], "emails": [], "groups": ["A", "B"], "notes": "y", "favorite": true, "company": "Co", "birthday": "--01-02" });
        let m = merge(&a, &[b]);
        assert_eq!(m["phones"].as_array().unwrap().len(), 2);
        assert_eq!((m["name"]["family"].as_str(), m["company"].as_str(), m["groups"].as_array().unwrap().len(), m["favorite"].as_bool()), (Some("Rivera"), Some("Co"), 2, Some(true)));
        assert_eq!(m["notes"], "x\ny");
    }
}
