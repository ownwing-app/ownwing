//! CSV in and out: Google Contacts' and Outlook's files (read), Google's columns (written).
//! Each row becomes the JSON `model::apply` takes.
use serde_json::{Value, json};

/// Rows of fields; quotes, doubled quotes and line breaks inside quotes as every export writes them.
pub fn parse(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut inq = false;
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if inq && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => inq = !inq,
            ',' if !inq => row.push(std::mem::take(&mut cur)),
            '\r' if !inq => {}
            '\n' if !inq => {
                row.push(std::mem::take(&mut cur));
                if row.iter().any(|f| !f.is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() || !row.is_empty() {
        row.push(cur);
        if row.iter().any(|f| !f.is_empty()) {
            rows.push(row);
        }
    }
    rows
}

fn quote(f: &str) -> String {
    if f.contains([',', '"', '\n', '\r']) { format!("\"{}\"", f.replace('"', "\"\"")) } else { f.to_string() }
}

pub fn write_row(fields: &[String]) -> String {
    fields.iter().map(|f| quote(f)).collect::<Vec<_>>().join(",")
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    Google,
    Outlook,
}

pub fn detect(header: &[String]) -> Option<Format> {
    let h: Vec<String> = header.iter().map(|x| x.trim().to_lowercase()).collect();
    let has = |k: &str| h.iter().any(|x| x == k);
    if has("e-mail address") || has("business phone") || has("mobile phone") || has("home street") {
        Some(Format::Outlook)
    } else if has("first name") || has("given name") || has("e-mail 1 - value") || has("phone 1 - value") || has("name") {
        Some(Format::Google)
    } else {
        None
    }
}

struct Row<'a> {
    h: &'a [String],
    r: &'a [String],
}

impl Row<'_> {
    fn get(&self, names: &[&str]) -> String {
        for n in names {
            if let Some(i) = self.h.iter().position(|x| x.trim().eq_ignore_ascii_case(n)) {
                let v = self.r.get(i).map(|s| s.trim().to_string()).unwrap_or_default();
                if !v.is_empty() {
                    return v;
                }
            }
        }
        String::new()
    }
}

fn label(l: &str) -> String {
    let t = l.trim().trim_start_matches("* ").to_lowercase();
    let out = match t.as_str() {
        "mobile" | "cell" | "cellphone" => "mobile",
        "home" | "home phone" => "home",
        "work" | "business" | "work phone" => "work",
        "main" => "main",
        "other" => "other",
        "pager" => "pager",
        "home fax" | "homefax" => "home-fax",
        "work fax" | "workfax" => "work-fax",
        "home page" | "homepage" | "profile" | "blog" => "homepage",
        "anniversary" => "anniversary",
        "spouse" | "partner" | "child" | "parent" | "mother" | "father" | "sibling" | "brother" | "sister" | "friend" | "assistant" | "manager" => return t,
        _ => return l.trim().to_string(),
    };
    out.to_string()
}

/// One row as a contact patch; `None` when it names nobody.
fn contact(f: Format, row: &Row) -> Option<Value> {
    let mut phones = vec![];
    let mut emails = vec![];
    let mut urls = vec![];
    let mut addresses = vec![];
    let mut dates = vec![];
    let mut relations = vec![];
    let birthday: Value;
    let mut groups: Vec<String> = vec![];
    let (given, family, middle, prefix, suffix, nick) = match f {
        Format::Google => (row.get(&["First Name", "Given Name"]), row.get(&["Last Name", "Family Name"]), row.get(&["Middle Name", "Additional Name"]), row.get(&["Name Prefix"]), row.get(&["Name Suffix"]), row.get(&["Nickname"])),
        Format::Outlook => (row.get(&["First Name"]), row.get(&["Last Name"]), row.get(&["Middle Name"]), row.get(&["Title"]), row.get(&["Suffix"]), row.get(&["Nickname"])),
    };
    let (company, department, title) = match f {
        Format::Google => (row.get(&["Organization Name", "Organization 1 - Name"]), row.get(&["Organization Department", "Organization 1 - Department"]), row.get(&["Organization Title", "Organization 1 - Title"])),
        Format::Outlook => (row.get(&["Company"]), row.get(&["Department"]), row.get(&["Job Title"])),
    };
    let notes = row.get(&["Notes"]);
    match f {
        Format::Google => {
            for i in 1..=12 {
                let v = row.get(&[&format!("Phone {i} - Value")]);
                if !v.is_empty() {
                    // Google writes several numbers in one cell, separated by ` ::: `
                    for one in v.split(" ::: ") {
                        phones.push(json!({ "label": label(&row.get(&[&format!("Phone {i} - Label"), &format!("Phone {i} - Type")])), "value": one.trim() }));
                    }
                }
                let v = row.get(&[&format!("E-mail {i} - Value")]);
                if !v.is_empty() {
                    for one in v.split(" ::: ") {
                        emails.push(json!({ "label": label(&row.get(&[&format!("E-mail {i} - Label"), &format!("E-mail {i} - Type")])), "value": one.trim() }));
                    }
                }
                let v = row.get(&[&format!("Website {i} - Value")]);
                if !v.is_empty() {
                    urls.push(json!({ "label": label(&row.get(&[&format!("Website {i} - Label"), &format!("Website {i} - Type")])), "value": v }));
                }
                let a = |k: &str| row.get(&[&format!("Address {i} - {k}")]);
                let (street, city, region, zip, country) = (a("Street"), a("City"), a("Region"), a("Postal Code"), a("Country"));
                if ![&street, &city, &region, &zip, &country].iter().all(|x| x.is_empty()) {
                    addresses.push(json!({ "label": label(&row.get(&[&format!("Address {i} - Label"), &format!("Address {i} - Type")])), "street": street, "city": city, "region": region, "postalCode": zip, "country": country }));
                }
                let v = row.get(&[&format!("Relation {i} - Value")]);
                if !v.is_empty() {
                    relations.push(json!({ "label": label(&row.get(&[&format!("Relation {i} - Label"), &format!("Relation {i} - Type")])), "name": v }));
                }
                let v = row.get(&[&format!("Event {i} - Value")]);
                if !v.is_empty() {
                    dates.push(json!({ "label": label(&row.get(&[&format!("Event {i} - Label"), &format!("Event {i} - Type")])), "value": v }));
                }
            }
            birthday = row.get(&["Birthday"]).into();
            for g in row.get(&["Labels", "Group Membership"]).split(" ::: ") {
                let g = g.trim().trim_start_matches("* ");
                if !g.is_empty() && g != "myContacts" && g != "starred" {
                    groups.push(g.to_string());
                }
            }
        }
        Format::Outlook => {
            for (col, lab) in [("Mobile Phone", "mobile"), ("Home Phone", "home"), ("Home Phone 2", "home"), ("Business Phone", "work"), ("Business Phone 2", "work"), ("Primary Phone", "main"), ("Home Fax", "home-fax"), ("Business Fax", "work-fax"), ("Pager", "pager"), ("Other Phone", "other"), ("Car Phone", "other")] {
                let v = row.get(&[col]);
                if !v.is_empty() {
                    phones.push(json!({ "label": lab, "value": v }));
                }
            }
            for col in ["E-mail Address", "E-mail 2 Address", "E-mail 3 Address"] {
                let v = row.get(&[col]);
                if !v.is_empty() {
                    emails.push(json!({ "label": "", "value": v }));
                }
            }
            for (pre, lab) in [("Home", "home"), ("Business", "work"), ("Other", "other")] {
                let a = |k: &str| row.get(&[&format!("{pre} {k}")]);
                let (street, city, region, zip, country) = (a("Street"), a("City"), a("State"), a("Postal Code"), a("Country/Region"));
                if ![&street, &city, &region, &zip, &country].iter().all(|x| x.is_empty()) {
                    addresses.push(json!({ "label": lab, "street": street, "city": city, "region": region, "postalCode": zip, "country": country }));
                }
            }
            let v = row.get(&["Web Page"]);
            if !v.is_empty() {
                urls.push(json!({ "label": "homepage", "value": v }));
            }
            birthday = row.get(&["Birthday"]).into();
            let an = row.get(&["Anniversary"]);
            if !an.is_empty() {
                dates.push(json!({ "label": "anniversary", "value": an }));
            }
            for g in row.get(&["Categories"]).split(';') {
                if !g.trim().is_empty() {
                    groups.push(g.trim().to_string());
                }
            }
        }
    }
    let name_ok = ![&given, &family, &middle, &company, &nick].iter().all(|x| x.is_empty()) || !phones.is_empty() || !emails.is_empty();
    if !name_ok {
        return None;
    }
    // dates the files write as 1990-05-17, 5/17/1990 or --05-17 are read by the model; others are dropped there
    let fix = |v: &Value| {
        let t = v.as_str().unwrap_or("").trim();
        if let Some((m, rest)) = t.split_once('/') {
            if let Some((d, y)) = rest.split_once('/') {
                return json!(format!("{:0>4}{:0>2}{:0>2}", y, m, d));
            }
        }
        json!(t.to_string())
    };
    let birthday = if birthday.is_null() { Value::Null } else { crate::model::norm_date(fix(&birthday).as_str().unwrap_or(""), false).map(Value::from).unwrap_or(Value::Null) };
    let dates: Vec<Value> = dates.iter().filter_map(|d| crate::model::norm_date(fix(&d["value"]).as_str().unwrap_or(""), false).map(|v| json!({ "label": d["label"], "value": v }))).collect();
    let mut v = json!({
        "name": { "given": given, "family": family, "middle": middle, "prefix": prefix, "suffix": suffix, "nickname": nick },
        "company": company, "department": department, "title": title, "notes": notes,
        "phones": phones, "emails": emails, "urls": urls, "addresses": addresses, "dates": dates, "relations": relations, "groups": groups,
    });
    if !birthday.is_null() {
        v["birthday"] = birthday;
    }
    if given.is_empty() && family.is_empty() && !company.is_empty() {
        v["kind"] = json!("company");
    }
    Some(v)
}

/// A whole file as contact patches (`None`: it isn't a contacts CSV).
pub fn import(text: &str, want: Option<Format>) -> Option<Vec<Value>> {
    let rows = parse(text);
    let header = rows.first()?;
    let f = want.or_else(|| detect(header))?;
    Some(rows[1..].iter().filter_map(|r| contact(f, &Row { h: header, r })).collect())
}

/// Google's columns; as many numbered groups as the contacts with the most need.
pub fn export(contacts: &[Value]) -> String {
    let max = |k: &str| contacts.iter().map(|c| c[k].as_array().map_or(0, Vec::len)).max().unwrap_or(0).max(1);
    let (np, ne, na, nu, nr, nd) = (max("phones"), max("emails"), max("addresses"), max("urls"), max("relations"), max("dates"));
    let mut head: Vec<String> = ["First Name", "Middle Name", "Last Name", "Name Prefix", "Name Suffix", "Nickname", "Organization Name", "Organization Title", "Organization Department", "Birthday", "Notes", "Labels"].iter().map(|s| s.to_string()).collect();
    for i in 1..=ne {
        head.push(format!("E-mail {i} - Label"));
        head.push(format!("E-mail {i} - Value"));
    }
    for i in 1..=np {
        head.push(format!("Phone {i} - Label"));
        head.push(format!("Phone {i} - Value"));
    }
    for i in 1..=na {
        for k in ["Label", "Street", "City", "Region", "Postal Code", "Country"] {
            head.push(format!("Address {i} - {k}"));
        }
    }
    for i in 1..=nu {
        head.push(format!("Website {i} - Label"));
        head.push(format!("Website {i} - Value"));
    }
    for i in 1..=nr {
        head.push(format!("Relation {i} - Label"));
        head.push(format!("Relation {i} - Value"));
    }
    for i in 1..=nd {
        head.push(format!("Event {i} - Label"));
        head.push(format!("Event {i} - Value"));
    }
    let mut out = write_row(&head) + "\r\n";
    let t = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    for c in contacts {
        let n = &c["name"];
        let mut r: Vec<String> = vec![t(n, "given"), t(n, "middle"), t(n, "family"), t(n, "prefix"), t(n, "suffix"), t(n, "nickname"), t(c, "company"), t(c, "title"), t(c, "department"), t(c, "birthday"), t(c, "notes")];
        r.push(c["groups"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(" ::: "));
        let list = |k: &str, n: usize, keys: &[&str], r: &mut Vec<String>| {
            for i in 0..n {
                let x = c[k].get(i).cloned().unwrap_or(Value::Null);
                for key in keys {
                    r.push(t(&x, key));
                }
            }
        };
        list("emails", ne, &["label", "value"], &mut r);
        list("phones", np, &["label", "value"], &mut r);
        list("addresses", na, &["label", "street", "city", "region", "postalCode", "country"], &mut r);
        list("urls", nu, &["label", "value"], &mut r);
        list("relations", nr, &["label", "name"], &mut r);
        list("dates", nd, &["label", "value"], &mut r);
        out.push_str(&write_row(&r));
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_line_breaks() {
        let rows = parse("a,\"b,c\",\"d\"\"e\"\r\n1,\"x\ny\",\r\n\r\n");
        assert_eq!(rows, vec![vec!["a", "b,c", "d\"e"], vec!["1", "x\ny", ""]]);
    }

    #[test]
    fn reads_google() {
        let t = "First Name,Last Name,Organization Name,Birthday,Labels,E-mail 1 - Label,E-mail 1 - Value,Phone 1 - Label,Phone 1 - Value\nSam,Rivera,Example Co,1990-05-17,Family ::: Work,Home,sam@example.com,Mobile,+1 555 0100 ::: 555 0101\n";
        let v = import(t, None).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0]["name"]["given"], "Sam");
        assert_eq!(v[0]["birthday"], "1990-05-17");
        assert_eq!(v[0]["groups"], json!(["Family", "Work"]));
        assert_eq!(v[0]["phones"].as_array().unwrap().len(), 2);
        assert_eq!(v[0]["phones"][0]["label"], "mobile");
        assert_eq!(v[0]["emails"][0], json!({ "label": "home", "value": "sam@example.com" }));
    }

    #[test]
    fn reads_outlook() {
        let t = "First Name,Last Name,E-mail Address,Mobile Phone,Business Phone,Company,Birthday,Home Street,Home City\nJordan,Lee,jordan@example.com,555 0123,555 0124,Acme,5/17/1985,1 Road,Town\n,,,,,,,,\n";
        assert_eq!(detect(&parse(t)[0]), Some(Format::Outlook));
        let v = import(t, None).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0]["phones"][0], json!({ "label": "mobile", "value": "555 0123" }));
        assert_eq!(v[0]["phones"][1]["label"], "work");
        assert_eq!(v[0]["birthday"], "1985-05-17");
        assert_eq!(v[0]["addresses"][0]["city"], "Town");
    }

    #[test]
    fn export_reads_back() {
        let c = json!({ "name": { "given": "Sam, Jr", "family": "Rivera", "middle": "", "prefix": "", "suffix": "", "nickname": "" }, "company": "Co", "title": "", "department": "", "birthday": "--05-17", "notes": "a\nb",
            "groups": ["A", "B"], "phones": [{ "label": "Cabin", "value": "1" }], "emails": [{ "label": "work", "value": "s@e.example.org" }], "addresses": [], "urls": [], "relations": [{ "label": "spouse", "name": "Alex" }], "dates": [{ "label": "anniversary", "value": "2015-06-20" }] });
        let back = import(&export(&[c]), None).unwrap();
        assert_eq!(back[0]["name"]["given"], "Sam, Jr");
        assert_eq!(back[0]["notes"], "a\nb");
        assert_eq!(back[0]["birthday"], "--05-17");
        assert_eq!(back[0]["groups"], json!(["A", "B"]));
        assert_eq!(back[0]["relations"][0]["name"], "Alex");
        assert_eq!(back[0]["phones"][0]["label"], "Cabin");
    }
}
